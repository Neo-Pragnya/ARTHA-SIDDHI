//! Inference types: regime, patterns, calibrated probabilities, volatility and outcome estimates (docs/03 §5).

use crate::ids::SymbolId;
use crate::plan::AbstainCode;
use crate::screener::Evidence;
use crate::time::Ts;
use serde::{Deserialize, Serialize};

/// Market regime state; also the order of `MarketRegime::probs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RegimeState {
    /// Rising, calm.
    Bull,
    /// Directionless.
    Chop,
    /// Falling.
    Bear,
    /// High volatility, stressed.
    Stress,
}

impl RegimeState {
    /// All states in probability-vector order.
    pub const ALL: [RegimeState; 4] = [
        RegimeState::Bull,
        RegimeState::Chop,
        RegimeState::Bear,
        RegimeState::Stress,
    ];
}

/// Filtered market regime probabilities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MarketRegime {
    /// Time of the inputs used.
    pub as_of: Ts,
    /// Filtered probabilities in `RegimeState` order; sums to 1.
    pub probs: [f64; 4],
    /// Argmax of `probs`.
    pub state: RegimeState,
    /// Version of the regime model.
    pub model_version: u32,
    /// False until the model has been fitted.
    pub warm: bool,
}

/// Intraday day types and multi-day episodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PatternKind {
    /// Day type: early spike that fades.
    SpikeFade,
    /// Day type: steady rise.
    TrendUp,
    /// Day type: early plunge that recovers.
    PlungeRecover,
    /// Day type: steady fall.
    TrendDown,
    /// Day type: range-bound.
    Range,
    /// Episode: multi-day rally.
    Rally,
    /// Episode: multi-day sell-off.
    Selloff,
    /// Episode: blow-off top.
    BlowOff,
    /// Episode: bottoming.
    Bottom,
    /// Episode: consolidation.
    Consolidation,
    /// Episode: none in particular.
    Neutral,
}

impl PatternKind {
    /// The five intraday day types.
    pub const INTRADAY: [PatternKind; 5] = [
        PatternKind::SpikeFade,
        PatternKind::TrendUp,
        PatternKind::PlungeRecover,
        PatternKind::TrendDown,
        PatternKind::Range,
    ];
    /// The six multi-day episodes.
    pub const MULTIDAY: [PatternKind; 6] = [
        PatternKind::Rally,
        PatternKind::Selloff,
        PatternKind::BlowOff,
        PatternKind::Bottom,
        PatternKind::Consolidation,
        PatternKind::Neutral,
    ];
}

/// How a probability was calibrated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStatus {
    /// Raw model output.
    Uncalibrated,
    /// Shrunk toward the base rate (few resolved cases).
    Shrunk,
    /// Mapped through a fitted calibration map.
    Calibrated,
}

/// A probability with its raw value, 90% interval and calibration status.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Prob {
    /// The probability to use.
    pub p: f64,
    /// Before calibration.
    pub raw: f64,
    /// Lower end of the 90% interval.
    pub lo: f64,
    /// Upper end of the 90% interval.
    pub hi: f64,
    /// Calibration status.
    pub status: CalibrationStatus,
    /// Resolved cases behind the calibration map.
    pub n: u32,
}

impl Prob {
    /// An uncalibrated probability with a degenerate interval `[p, p]`.
    pub fn uncalibrated(p: f64) -> Self {
        Self {
            p,
            raw: p,
            lo: p,
            hi: p,
            status: CalibrationStatus::Uncalibrated,
            n: 0,
        }
    }
}

/// A pattern with its probability and evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PatternHypothesis {
    /// Pattern.
    pub kind: PatternKind,
    /// Probability.
    pub prob: Prob,
    /// Evidence.
    pub evidence: Vec<Evidence>,
}

/// Volatility forecasting method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VolMethod {
    /// Exponentially weighted moving average.
    Ewma,
    /// Heterogeneous autoregressive model of realised variance.
    Har,
    /// Blend of both.
    Blend,
}

/// Volatility forecast for a symbol.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VolForecast {
    /// Forecast standard deviation of today's open-to-close log return.
    pub sigma_day: f64,
    /// Same, for the remainder of the regular session from `as_of`.
    pub sigma_rem: f64,
    /// For the next minute, seasonally adjusted.
    pub sigma_min: f64,
    /// EWMA component daily forecast (annualised).
    pub ewma: Option<f64>,
    /// HAR component daily forecast (annualised).
    pub har: Option<f64>,
    /// Method used.
    pub method: VolMethod,
}

/// Inference output for one symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct InferenceResult {
    /// Symbol.
    pub symbol: SymbolId,
    /// Time of the inputs used.
    pub as_of: Ts,
    /// Market regime.
    pub regime: MarketRegime,
    /// The five day types; probabilities sum to 1.
    pub intraday: Vec<PatternHypothesis>,
    /// The six episodes; probabilities sum to 1.
    pub multiday: Vec<PatternHypothesis>,
    /// Volatility forecast.
    pub vol: VolForecast,
    /// Why inference abstained, if it did.
    pub abstain: Option<AbstainCode>,
    /// Model version.
    pub model_version: u32,
}

/// The best-fitting drift template of one day type (docs/07 §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TemplateFit {
    /// Day type.
    pub kind: PatternKind,
    /// Template amplitude, in units of `sigma_day`.
    pub amplitude: f64,
    /// Session fraction of the template's peak or trough, if it has one.
    pub peak_tau: Option<f64>,
    /// Width of the template's peak, if any.
    pub width: Option<f64>,
    /// Retracement fraction, if any.
    pub retrace: Option<f64>,
    /// Log-likelihood ratio against the flat template.
    pub llr: f64,
}

/// Posterior over the five day types with the drift path it implies (docs/07 §4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DayTypePosterior {
    /// Time of the inputs used.
    pub as_of: Ts,
    /// Probabilities in `PatternKind::INTRADAY` order: SpikeFade, TrendUp, PlungeRecover, TrendDown, Range.
    pub probs: [Prob; 5],
    /// The best-fitting template of each day type.
    pub best: Vec<TemplateFit>,
    /// Posterior-mean drift per remaining 5-minute step, in units of `sigma_day`.
    pub drift_path: Vec<f64>,
    /// Drift per remaining 5-minute step of each day type (in `PatternKind::INTRADAY` order, units of `sigma_day`):
    /// the within-class template-weighted mean, so `drift_path = Σ_k probs[k].p·type_drift_paths[k]`. Input of the
    /// entry-conditional outcome simulation (docs/07 §6.2); kept in memory only, never on the wire. Empty for a
    /// class with zero probability.
    #[serde(skip)]
    #[cfg_attr(feature = "openapi", schema(ignore))]
    pub type_drift_paths: Vec<Vec<f64>>,
    /// Temperature applied to the likelihoods.
    pub temperature: f64,
}

/// Where the simulated paths of an outcome estimate start (docs/07 §6.2, `siddhi.outcome_entry_model`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum OutcomeEntryModel {
    /// Paths start at the entry price at plan time, every path entered (the Phase 1 model).
    #[default]
    Immediate,
    /// Paths start at the last close, enter only if they reach the entry before its expiry, with a day type per
    /// path; probabilities and R statistics are conditional on entry, and `p_entry` is reported.
    Conditional,
}

/// How an outcome estimate was computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum OutcomeMethod {
    /// Closed-form barrier probabilities.
    Analytic,
    /// Simulated paths.
    MonteCarlo,
}

/// Probabilities and expected result of a plan's barriers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OutcomeEstimate {
    /// Horizon in minutes.
    pub horizon_min: u32,
    /// First target reached before the stop, within the horizon.
    pub p_target: Prob,
    /// Stop reached first.
    pub p_stop: f64,
    /// Neither within the horizon (`p_target.raw + p_stop + p_timeout = 1` before calibration).
    pub p_timeout: f64,
    /// Expected result in R, before costs.
    pub exp_r_gross: f64,
    /// Expected result in R, after estimated costs.
    pub exp_r_net: f64,
    /// Using `p_target.lo` — the conservative figure used for ranking.
    pub exp_r_net_lo: f64,
    /// Second moment `E[R_net²]` in R² under the same conservative reweighting as `exp_r_net_lo`
    /// (mass `p − lo` moved from the target to the stop outcome, costs subtracted from every outcome).
    pub r2_net_lo: f64,
    /// Result quantiles in R at 5, 25, 50, 75, 95 %.
    pub r_quantiles: [f64; 5],
    /// Median adverse excursion in R.
    pub mae_r_q50: f64,
    /// 95th percentile adverse excursion in R.
    pub mae_r_q95: f64,
    /// Method.
    pub method: OutcomeMethod,
    /// Simulated paths (0 for analytic).
    pub n_paths: u32,
    /// Drift used by the estimate.
    pub drift_used: f64,
    /// Volatility used by the estimate.
    pub sigma_used: f64,
    /// Share of simulated paths that reached the entry before its expiry, under the `conditional` entry model
    /// (docs/07 §6.2); absent under `immediate`. `p_target`, `p_stop`, `p_timeout` and the R statistics are then
    /// conditional on entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p_entry: Option<f64>,
}
