use super::{
    agent::Decision,
    state::{ProtocolState, Validator, ValidatorWorld},
};
use crate::domain::traits::Domain;
use rand::Rng;

pub struct ValidatorDomain {
    pub protocol: ProtocolState,
    pub initial_validators: Vec<Validator>,
}

impl Domain for ValidatorDomain {
    type State = ValidatorWorld;

    fn init_state(&self) -> Self::State {
        ValidatorWorld {
            protocol: self.protocol.clone(),
            validators: self.initial_validators.clone(),
        }
    }

    fn tick(&mut self, state: &mut Self::State) -> anyhow::Result<()> {
        let mut rng = rand::rng();
        state.protocol.current_block += 1;

        /* -----------------------------
         * Phase 1: Observe & decide
         * ----------------------------- */
        let observed_total_stake: f64 = state
            .validators
            .iter()
            .filter(|v| v.active)
            .map(|v| v.effective_stake())
            .sum();

        if observed_total_stake == 0.0 {
            anyhow::bail!(
                "Protocol failure at block {}: no active validators",
                state.protocol.current_block
            );
        }

        let decisions: Vec<(usize, Decision)> = state
            .validators
            .iter()
            .enumerate()
            .map(|(i, v)| (i, v.decide(&state.protocol, observed_total_stake)))
            .collect();

        /* -----------------------------
         * Phase 2: Apply joins & exits
         * ----------------------------- */

        for (i, decision) in decisions {
            match decision {
                Decision::Join => {
                    if state.validators[i].cooldown_blocks_remaining == 0 {
                        state.validators[i].active = true;
                    }
                }
                Decision::Leave => {
                    state.validators[i].active = false;
                    state.validators[i].cooldown_blocks_remaining = state.protocol.leave_cooldown_blocks;
                }
                Decision::Stay => {}
            }
        }

        /* -----------------------------
         * Phase 3: Cooldowns tick
         * ----------------------------- */

        for v in state.validators.iter_mut() {
            if !v.active && v.cooldown_blocks_remaining > 0 {
                v.cooldown_blocks_remaining -= 1;
            }
        }

        /* -----------------------------------------------
         * Phase 3b: Passive yield for inactive validators
         * -----------------------------------------------
         * In reality, validators who exit don't just hold frozen tokens —
         * they can liquid-stake elsewhere, lend them, or earn some base return.
         * We model this as a small passive APR (~4% annual = ~0.0000001/block)
         * so their stake doesn't get permanently crushed by compounding insiders.
         * Without this, the reward calculation for rejoining uses a tiny stake
         * vs a huge active pool, making re-entry mathematically impossible.
         */
        const PASSIVE_YIELD_PER_BLOCK: f64 = 0.0000001;
        for v in state.validators.iter_mut() {
            if !v.active {
                v.stake *= 1.0 + PASSIVE_YIELD_PER_BLOCK;
            }
        }

        /* -----------------------------
         * Phase 4: Recompute stake base
         * ----------------------------- */

        let total_active_stake: f64 = state
            .validators
            .iter()
            .filter(|v| v.active)
            .map(|v| v.effective_stake())
            .sum();

        if total_active_stake == 0.0 {
            anyhow::bail!(
                "Protocol failure at block {}: all validators exited (no active stake remaining)",
                state.protocol.current_block
            );
        }

        /* -----------------------------
         * Phase 5: Slashing
         * ----------------------------- */

        let is_network_event = match state.protocol.slashing_mechanism {
            crate::domain::validator::state::SlashingMechanism::Independent => false,
            crate::domain::validator::state::SlashingMechanism::Correlated { network_event_probability, .. } => {
                rng.random::<f64>() < network_event_probability
            }
        };

        let mut network_slashed_indices = vec![];
        if is_network_event {
            if let crate::domain::validator::state::SlashingMechanism::Correlated { cluster_size, .. } = state.protocol.slashing_mechanism {
                let prob = cluster_size as f64 / state.validators.len() as f64;
                for i in 0..state.validators.len() {
                    if state.validators[i].active && rng.random::<f64>() < prob {
                        network_slashed_indices.push(i);
                    }
                }
            }
        }

        for (i, v) in state.validators.iter_mut().enumerate() {
            if v.active {
                // TODO: Slashing asymmetry note - currently, `risk_aversion` strictly reduces slashing probability
                // without any proportional penalty to rewards or baseline costs. This creates a dominant strategy
                // where `risk_aversion = 1.0` is always optimal. Future iterations should couple higher risk
                // with higher potential yield (e.g. MEV opportunities) or lower operating costs.
                let effective_slash_prob =
                    state.protocol.slashing_probability * (1.0 - v.risk_aversion);

                let mut slash_now = false;
                if network_slashed_indices.contains(&i) {
                    slash_now = true;
                } else if rng.random::<f64>() < effective_slash_prob {
                    slash_now = true;
                }

                if slash_now {
                    let slash_amount = v.stake * state.protocol.slashing_fraction;
                    let delegated_slash_amount = v.delegated_stake * state.protocol.slashing_fraction;
                    
                    v.stake -= slash_amount;
                    v.delegated_stake -= delegated_slash_amount;

                    if v.stake < state.protocol.min_stake_required {
                        v.active = false;
                        v.cooldown_blocks_remaining = state.protocol.slash_cooldown_blocks;
                    }
                }
            }
        }

        /* -----------------------------
         * Phase 6: Reward distribution
         * ----------------------------- */

        let final_total_stake: f64 = state
            .validators
            .iter()
            .filter(|v| v.active)
            .map(|v| v.effective_stake())
            .sum();

        if final_total_stake == 0.0 {
            anyhow::bail!(
                "Protocol failure at block {}: all validators slashed out (no active stake after slashing)",
                state.protocol.current_block
            );
        }

        for v in state.validators.iter_mut() {
            if v.active {
                let reward = match state.protocol.reward_mechanism {
                    crate::domain::validator::state::RewardMechanism::Proportional => {
                        state.protocol.reward_per_block * (v.effective_stake() / final_total_stake)
                    }
                    crate::domain::validator::state::RewardMechanism::FixedPerSlot { slots_per_block } => {
                        let selection_prob = v.effective_stake() / final_total_stake;
                        let reward_per_slot = state.protocol.reward_per_block / (slots_per_block as f64);
                        let mut slots_won = 0;
                        for _ in 0..slots_per_block {
                            if rng.random::<f64>() < selection_prob {
                                slots_won += 1;
                            }
                        }
                        (slots_won as f64) * reward_per_slot
                    }
                };

                let effective_stake = v.effective_stake();
                let self_ratio = if effective_stake > 0.0 { v.stake / effective_stake } else { 1.0 };
                let delegated_ratio = 1.0 - self_ratio;

                let self_reward = reward * self_ratio;
                let delegator_reward = reward * delegated_ratio;

                let commission = delegator_reward * v.commission_rate;
                let final_validator_reward = self_reward + commission;
                let final_delegator_reward = delegator_reward - commission;

                let restaked = final_validator_reward * v.restake_ratio;
                let income = final_validator_reward * (1.0 - v.restake_ratio);

                v.stake += restaked;
                v.balance += income;
                // Delegators effectively automatically restake their net yields
                v.delegated_stake += final_delegator_reward;
            }
        }

        /* -----------------------------
         * Phase 7: Delegator Redistribution
         * ----------------------------- */

        // Delegators migrate toward validators based on net yield score:
        // yield_score = (1 - commission_rate) * (effective_stake / total_stake)
        // This is proportional redistribution — not winner-takes-all.
        // Migration is very slow (0.0001/tick) to model delegator inertia.
        // Inactive validators receive no new delegation.
        
        let migration_rate = 0.0001;
        let total_delegated: f64 = state.validators.iter().map(|v| v.delegated_stake).sum();

        if total_delegated > 0.0 && final_total_stake > 0.0 {
            // Compute yield scores for all active validators
            let scores: Vec<f64> = state.validators.iter().map(|v| {
                if v.active {
                    let net_yield = (1.0 - v.commission_rate) * (v.effective_stake() / final_total_stake);
                    net_yield.max(0.0)
                } else {
                    0.0
                }
            }).collect();

            let total_score: f64 = scores.iter().sum();

            if total_score > 0.0 {
                // Target delegation share proportional to yield score
                let target_shares: Vec<f64> = scores.iter().map(|s| s / total_score).collect();

                // Compute current delegation shares
                let current_delegated: Vec<f64> = state.validators.iter().map(|v| v.delegated_stake).collect();

                // Move each validator's delegation toward the target share at migration_rate
                for i in 0..state.validators.len() {
                    let target_amount = target_shares[i] * total_delegated;
                    let delta = (target_amount - current_delegated[i]) * migration_rate;
                    state.validators[i].delegated_stake += delta;
                }
            }
        }

        Ok(())
    }
}
