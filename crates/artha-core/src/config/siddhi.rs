//! Inference configuration (docs/07 §9).

use crate::inference::{OutcomeEntryModel, OutcomeMethod};
use serde::{Deserialize, Serialize};

/// Model and calibration parameters (`config/siddhi.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct SiddhiConfig {
    /// Version (2 since WP-47's soft regime labels); also reported as `model_version`.
    pub version: u32,
    /// EWMA decay λ (0.94).
    pub ewma_lambda: f64,
    /// Weight of HAR in the blended forecast (0.7).
    pub har_weight: f64,
    /// Sessions between HAR refits (5).
    pub har_refit_every: u32,
    /// Prior weight of the intraday pace update (0.25).
    pub pace_tau0: f64,
    /// Sessions between regime refits (5).
    pub regime_refit_every: u32,
    /// Sessions in the regime fitting window (750).
    pub regime_window: u32,
    /// Sticky Dirichlet prior on self-transitions (20.0).
    pub regime_sticky_alpha: f64,
    /// Annualised volatility that labels a state Stress (0.30).
    pub regime_stress_vol: f64,
    /// Annualised drift band separating Bull/Chop/Bear (0.08).
    pub regime_drift_band: f64,
    /// Standard error of a fitted state's log annualised volatility used by the soft labels (0.10, log units).
    pub regime_label_vol_se: f64,
    /// Weight `ε` of the uniform distribution mixed into the regime probabilities (0.04; none below `ε/4`).
    pub regime_prob_floor: f64,
    /// Day-type template noise ν (0.85).
    pub day_noise: f64,
    /// Default day-type temperature T (1.5).
    pub day_temperature: f64,
    /// Sessions behind the day-type prior (60).
    pub day_prior_sessions: u32,
    /// Outcome estimate method (MonteCarlo).
    pub outcome_method: OutcomeMethod,
    /// Where simulated paths start: `immediate` (at the entry) or `conditional` (at the last close, entered only
    /// if they reach the entry; docs/07 §6.2). The default was chosen by the WP-47 adoption rule.
    pub outcome_entry_model: OutcomeEntryModel,
    /// Antithetic path pairs (2048).
    pub outcome_pairs: u32,
    /// Student-t degrees of freedom of path shocks (5.0).
    pub outcome_t_dof: f64,
    /// Drift shrinkage η (0.5).
    pub drift_shrink: f64,
    /// Drift cap in units of sigma (0.75).
    pub drift_cap: f64,
    /// Resolved cases before calibration starts (20).
    pub cal_min_cases: u32,
    /// Cases for full calibration n_cal (100).
    pub cal_full_cases: u32,
    /// Shrinkage constant toward the base rate (50.0).
    pub cal_shrink_k: f64,
    /// Minimum cases per isotonic block (20).
    pub cal_block_min: u32,
}

impl Default for SiddhiConfig {
    fn default() -> Self {
        Self {
            version: 2,
            ewma_lambda: 0.94,
            har_weight: 0.7,
            har_refit_every: 5,
            pace_tau0: 0.25,
            regime_refit_every: 5,
            regime_window: 750,
            regime_sticky_alpha: 20.0,
            regime_stress_vol: 0.30,
            regime_drift_band: 0.08,
            regime_label_vol_se: 0.10,
            regime_prob_floor: 0.04,
            day_noise: 0.85,
            day_temperature: 1.5,
            day_prior_sessions: 60,
            outcome_method: OutcomeMethod::MonteCarlo,
            outcome_entry_model: OutcomeEntryModel::Immediate,
            outcome_pairs: 2048,
            outcome_t_dof: 5.0,
            drift_shrink: 0.5,
            drift_cap: 0.75,
            cal_min_cases: 20,
            cal_full_cases: 100,
            cal_shrink_k: 50.0,
            cal_block_min: 20,
        }
    }
}
