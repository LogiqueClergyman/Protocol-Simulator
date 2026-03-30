use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum RewardMechanism {
    Proportional,
    FixedPerSlot { slots_per_block: u32 },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum SlashingMechanism {
    Independent,
    Correlated { cluster_size: usize, network_event_probability: f64 },
}

#[derive(Clone)]
pub struct ProtocolState {
    pub reward_per_block: f64,
    pub min_stake_required: f64,
    pub slashing_probability: f64,
    pub current_block: u64,
    pub slashing_fraction: f64,
    pub leave_cooldown_blocks: u64,
    pub slash_cooldown_blocks: u64,
    pub reward_mechanism: RewardMechanism,
    pub slashing_mechanism: SlashingMechanism,
}

#[derive(Clone)]
pub struct Validator {
    pub id: u64,
    pub stake: f64,
    pub balance: f64,
    pub active: bool,
    pub operating_cost_per_block: f64,
    pub risk_aversion: f64,
    pub cooldown_blocks_remaining: u64,
    pub restake_ratio: f64,
    pub delegated_stake: f64,
    pub commission_rate: f64,
}

pub struct ValidatorWorld {
    pub protocol: ProtocolState,
    pub validators: Vec<Validator>,
}

impl Validator {
    pub fn effective_stake(&self) -> f64 {
        self.stake + self.delegated_stake
    }
}
