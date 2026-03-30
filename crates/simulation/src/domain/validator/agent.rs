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
        
        let reward = match protocol.reward_mechanism {
            crate::domain::validator::state::RewardMechanism::Proportional => {
                protocol.reward_per_block * (effective_stake / total_active_stake)
            }
            crate::domain::validator::state::RewardMechanism::FixedPerSlot { slots_per_block } => {
                let selection_prob = effective_stake / total_active_stake;
                let reward_per_slot = protocol.reward_per_block / (slots_per_block as f64);
                selection_prob * reward_per_slot * (slots_per_block as f64)
            }
        };

        let self_ratio = if effective_stake > 0.0 { self.stake / effective_stake } else { 1.0 };
        let delegated_ratio = 1.0 - self_ratio;
        
        let expected_validator_reward = reward * self_ratio + (reward * delegated_ratio * self.commission_rate);

        // risk_aversion is how much a validator *weighs* the expected slashing cost.
        // Higher risk_aversion = more conservative = more likely to leave under slashing risk.
        // (Previously this was inverted, making risk-averse validators *ignore* slashing risk.)
        let expected_slashing_cost = protocol.slashing_probability
            * protocol.slashing_fraction
            * self.stake
            * (1.0 + self.risk_aversion); // risk-averse validators over-weight this cost

        let risk_adjusted_profit = expected_validator_reward - self.operating_cost_per_block - expected_slashing_cost;

        // Hysteresis band: require profit to be clearly negative to leave, clearly positive to join.
        // This prevents constant oscillation on thin margins.
        let leave_threshold = -self.operating_cost_per_block * 0.1; // 10% below break-even
        let join_threshold = self.operating_cost_per_block * 0.2;   // 20% above break-even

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
