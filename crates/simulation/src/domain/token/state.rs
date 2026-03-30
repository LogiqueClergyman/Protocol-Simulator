use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HolderArchetype {
    Whale,
    Retail,
    ProtocolTreasury,
    Team,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VestingSchedule {
    pub cliff_blocks: u64,
    pub linear_duration_blocks: u64,
    pub total_amount: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenHolder {
    pub id: u64,
    pub archetype: HolderArchetype,
    pub liquid_balance: f64,
    pub vesting_schedule: Option<VestingSchedule>,
    pub target_sell_ratio_per_block: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenState {
    pub current_block: u64,
    pub token_price: f64,
    pub total_supply: f64,
    pub circulating_supply: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenWorld {
    pub token: TokenState,
    pub holders: Vec<TokenHolder>,
}
