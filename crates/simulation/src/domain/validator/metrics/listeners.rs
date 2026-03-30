use super::{
    distribution::StakeDistributionCollector, global::ValidatorGlobalMetrics,
    sampling::SamplingStrategy, survival::SurvivalMetricsCollector,
};
use crate::domain::validator::state::ValidatorWorld;
use crate::metrics::traits::TickListener;

/// A collection of all validator metrics listeners
pub struct ValidatorListeners {
    pub survival: SurvivalMetricsCollector,
    pub distribution: StakeDistributionCollector,
}

impl ValidatorListeners {
    pub fn new(
        liveness_threshold: usize,
        safety_threshold: usize,
        sampling_strategies: Vec<Box<dyn SamplingStrategy>>,
    ) -> Self {
        Self {
            survival: SurvivalMetricsCollector::new(liveness_threshold, safety_threshold),
            distribution: StakeDistributionCollector::new(sampling_strategies),
        }
    }
}

impl TickListener<ValidatorWorld, ValidatorGlobalMetrics> for ValidatorListeners {
    fn on_tick(&mut self, state: &ValidatorWorld, global: &ValidatorGlobalMetrics) {
        self.survival.on_tick(state, global);
        self.distribution.on_tick(state, global);
    }

    fn on_stop(&mut self, tick: u64) {
        self.survival.on_stop(tick);
        // Distribution doesn't need on_stop currently
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
