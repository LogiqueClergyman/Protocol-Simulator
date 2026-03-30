use super::state::{TokenHolder, TokenState, TokenWorld};
use crate::domain::traits::Domain;
use serde_json::json;

pub struct TokenDomain {
    pub initial_state: TokenState,
    pub initial_holders: Vec<TokenHolder>,
}

impl Domain for TokenDomain {
    type State = TokenWorld;

    fn init_state(&self) -> Self::State {
        TokenWorld {
            token: self.initial_state.clone(),
            holders: self.initial_holders.clone(),
        }
    }

    fn tick(&mut self, state: &mut Self::State) -> anyhow::Result<()> {
        state.token.current_block += 1;

        let mut total_sell_pressure = 0.0;
        let mut total_vested_this_tick = 0.0;

        for holder in state.holders.iter_mut() {
            // Process vesting unlocks
            if let Some(ref schedule) = holder.vesting_schedule {
                if state.token.current_block > schedule.cliff_blocks {
                    let blocks_vesting = state.token.current_block - schedule.cliff_blocks;
                    let vest_rate = schedule.total_amount / (schedule.linear_duration_blocks as f64);
                    // Unlock 1 block's worth if we are within duration
                    if blocks_vesting <= schedule.linear_duration_blocks {
                        holder.liquid_balance += vest_rate;
                        total_vested_this_tick += vest_rate;
                    }
                }
            }

            // Calculate sell pressure based on archetype behavior and liquid balance
            if holder.liquid_balance > 0.0 {
                let sell_amount = holder.liquid_balance * holder.target_sell_ratio_per_block;
                holder.liquid_balance -= sell_amount;
                total_sell_pressure += sell_amount;
            }
        }

        state.token.circulating_supply += total_vested_this_tick;

        // Basic price impact: price goes down proportionally to sell pressure vs circulating supply
        if total_sell_pressure > 0.0 && state.token.circulating_supply > 0.0 {
            let impact = total_sell_pressure / state.token.circulating_supply;
            state.token.token_price *= 1.0 - (impact * 0.1); // Dampening factor
        }

        // Print meaningful JSON output per tick
        if state.token.current_block % 1000 == 0 || state.token.current_block == 1 {
            println!("{}", json!({
                "block": state.token.current_block,
                "token_price": state.token.token_price,
                "circulating_supply": state.token.circulating_supply,
                "sell_pressure": total_sell_pressure,
            }));
        }

        Ok(())
    }
}
