use crate::config::root::{ListenersConfig, MetricsConfig};
use crate::domain::validator::{
    domain::ValidatorDomain,
    state::{ProtocolState, Validator, RewardMechanism, SlashingMechanism},
};
use rand::SeedableRng;
use rand_distr::{Normal, Distribution};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ValidatorScenarioConfig {
    pub simulation: SimulationConfig,
    pub protocol: ProtocolConfig,
    pub validators: ValidatorConfig,
    pub metrics: MetricsConfig,
    pub listeners: ListenersConfig,
}

#[derive(Debug, Deserialize)]
pub struct SimulationConfig {
    pub max_ticks: u64,
    /// Optional RNG seed for reproducible runs. Omit for random each run.
    #[serde(default)]
    pub seed: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ProtocolConfig {
    pub reward_per_block: f64,
    pub min_stake_required: f64,
    pub slashing_probability: f64,
    pub slashing_fraction: f64,
    #[serde(default = "default_leave_cooldown")]
    pub leave_cooldown_blocks: u64,
    #[serde(default = "default_slash_cooldown")]
    pub slash_cooldown_blocks: u64,
    #[serde(default = "default_reward_mechanism")]
    pub reward_mechanism: RewardMechanism,
    #[serde(default = "default_slashing_mechanism")]
    pub slashing_mechanism: SlashingMechanism,
}

fn default_leave_cooldown() -> u64 { 50 }
fn default_slash_cooldown() -> u64 { 100 }
fn default_reward_mechanism() -> RewardMechanism { RewardMechanism::Proportional }
fn default_slashing_mechanism() -> SlashingMechanism { SlashingMechanism::Independent }

#[derive(Debug, Deserialize, Clone)]
pub struct ValidatorConfig {
    pub count: u64,
    pub initial_stake: f64,
    /// Std-dev of initial stake across validators (0 = all identical)
    #[serde(default)]
    pub initial_stake_spread: f64,
    #[serde(default)]
    pub initial_delegated_stake: f64,
    pub tiers: Vec<ValidatorTier>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ValidatorTier {
    /// Range start (inclusive)
    pub id_range_start: u64,
    /// Range end (inclusive)
    pub id_range_end: u64,

    // --- Mean values (same as before) ---
    pub operating_cost_per_block: f64,
    pub risk_aversion: f64,
    pub restake_ratio: f64,
    #[serde(default = "default_commission_rate")]
    pub commission_rate: f64,

    // --- Spread (std-dev) for each parameter ---
    // Setting spread > 0 draws each validator's value from Normal(mean, spread).
    // Values are clamped to valid ranges after sampling.
    /// Spread on operating cost. Models variance in infrastructure efficiency.
    #[serde(default)]
    pub operating_cost_spread: f64,
    /// Spread on risk aversion. Models variance in how conservative validators are.
    #[serde(default)]
    pub risk_aversion_spread: f64,
    /// Spread on restake ratio. Models variance in financial strategy (compound vs. take profit).
    #[serde(default)]
    pub restake_ratio_spread: f64,
    /// Spread on commission rate. Models competitive differentiation within a tier.
    #[serde(default)]
    pub commission_rate_spread: f64,

    /// Optional human-readable description
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

fn default_commission_rate() -> f64 { 0.05 }

/// Sample from Normal(mean, std_dev), clamped to [min, max].
/// If std_dev is 0, returns mean directly (no allocation).
fn sample_clamped(
    rng: &mut impl rand::Rng,
    mean: f64,
    std_dev: f64,
    min: f64,
    max: f64,
) -> f64 {
    if std_dev <= 0.0 {
        return mean.clamp(min, max);
    }
    // Normal::new never fails for finite mean and positive std_dev
    let dist = Normal::new(mean, std_dev).expect("invalid normal params");
    dist.sample(rng).clamp(min, max)
}

impl ValidatorScenarioConfig {
    pub fn into_domain(self) -> ValidatorDomain {
        let protocol = ProtocolState {
            reward_per_block: self.protocol.reward_per_block,
            min_stake_required: self.protocol.min_stake_required,
            slashing_probability: self.protocol.slashing_probability,
            slashing_fraction: self.protocol.slashing_fraction,
            current_block: 0,
            leave_cooldown_blocks: self.protocol.leave_cooldown_blocks,
            slash_cooldown_blocks: self.protocol.slash_cooldown_blocks,
            reward_mechanism: self.protocol.reward_mechanism,
            slashing_mechanism: self.protocol.slashing_mechanism,
        };

        // Seed the RNG for validator initialisation. If a seed is provided in config
        // the run is fully reproducible; otherwise it's random each time.
        let mut rng: rand::rngs::SmallRng = match self.simulation.seed {
            Some(seed) => rand::rngs::SmallRng::seed_from_u64(seed),
            None       => rand::rngs::SmallRng::from_os_rng(),
        };

        let validators = (0..self.validators.count)
            .map(|id| {
                let tier = self
                    .validators
                    .tiers
                    .iter()
                    .find(|t| id >= t.id_range_start && id <= t.id_range_end)
                    .expect(&format!("No tier found for validator ID {}", id));

                // Sample each parameter independently from a Normal distribution
                // centred on the tier mean, clamped to a valid range.
                let operating_cost = sample_clamped(
                    &mut rng,
                    tier.operating_cost_per_block,
                    tier.operating_cost_spread,
                    0.001, f64::MAX,  // cost must be positive
                );
                let risk_aversion = sample_clamped(
                    &mut rng,
                    tier.risk_aversion,
                    tier.risk_aversion_spread,
                    0.0, 1.0,
                );
                let restake_ratio = sample_clamped(
                    &mut rng,
                    tier.restake_ratio,
                    tier.restake_ratio_spread,
                    0.0, 1.0,
                );
                let commission_rate = sample_clamped(
                    &mut rng,
                    tier.commission_rate,
                    tier.commission_rate_spread,
                    0.0, 0.5,  // cap at 50% commission
                );
                let stake = sample_clamped(
                    &mut rng,
                    self.validators.initial_stake,
                    self.validators.initial_stake_spread,
                    protocol.min_stake_required, f64::MAX,
                );

                Validator {
                    id,
                    stake,
                    balance: 0.0,
                    active: true,
                    operating_cost_per_block: operating_cost,
                    risk_aversion,
                    cooldown_blocks_remaining: 0,
                    restake_ratio,
                    delegated_stake: self.validators.initial_delegated_stake,
                    commission_rate,
                }
            })
            .collect();

        ValidatorDomain {
            protocol,
            initial_validators: validators,
        }
    }
}
