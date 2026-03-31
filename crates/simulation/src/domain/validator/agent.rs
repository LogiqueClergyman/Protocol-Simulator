use super::state::{ProtocolState, Validator};

pub enum Decision {
    Join,
    Leave,
    Stay,
}

impl Validator {
    pub fn decide(&self, protocol: &ProtocolState, total_active_stake: f64) -> Decision {
        if self.cooldown_blocks_remaining > 0 {
            return Decision::Stay;
        }

        let effective_stake = self.effective_stake();

        // For an inactive validator computing whether to rejoin, we use
        // total_active_stake + their_stake as the denominator — this is what
        // the stake pool would look like IF they joined. Using current total
        // would give an unfairly pessimistic view because their stake is missing.
        let stake_pool = if self.active {
            total_active_stake
        } else {
            total_active_stake + effective_stake
        };

        // Guard against a degenerate empty pool (shouldn't happen, but be safe)
        if stake_pool <= 0.0 {
            return Decision::Stay;
        }

        let reward = match protocol.reward_mechanism {
            crate::domain::validator::state::RewardMechanism::Proportional => {
                protocol.reward_per_block * (effective_stake / stake_pool)
            }
            crate::domain::validator::state::RewardMechanism::FixedPerSlot { slots_per_block } => {
                let selection_prob = effective_stake / stake_pool;
                let reward_per_slot = protocol.reward_per_block / (slots_per_block as f64);
                selection_prob * reward_per_slot * (slots_per_block as f64)
            }
        };

        let self_ratio = if effective_stake > 0.0 { self.stake / effective_stake } else { 1.0 };
        let delegated_ratio = 1.0 - self_ratio;

        let expected_validator_reward = reward * self_ratio + (reward * delegated_ratio * self.commission_rate);

        // risk_aversion scales how much a validator worries about slashing.
        // Higher risk_aversion = more conservative = quicker to leave under risk.
        let expected_slashing_cost = protocol.slashing_probability
            * protocol.slashing_fraction
            * self.stake
            * (1.0 + self.risk_aversion);

        let risk_adjusted_profit = expected_validator_reward - self.operating_cost_per_block - expected_slashing_cost;

        // Hysteresis band prevents oscillation on thin margins.
        let leave_threshold = -self.operating_cost_per_block * 0.1;  // 10% below break-even
        let join_threshold  =  self.operating_cost_per_block * 0.2;  // 20% above break-even

        if self.active {
            if risk_adjusted_profit < leave_threshold {
                Decision::Leave
            } else {
                Decision::Stay
            }
        } else {
            if risk_adjusted_profit > join_threshold && self.stake >= protocol.min_stake_required {
                Decision::Join
            } else {
                Decision::Stay
            }
        }
    }
}
