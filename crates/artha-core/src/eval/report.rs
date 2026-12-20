//! Report types of docs/11 §6: calibration, truth and backtest reports.

use super::{EvalSummary, GroupStats, Interval};
use crate::ids::RunId;
use crate::inference::{CalibrationStatus, PatternKind};
use serde::{Deserialize, Serialize};

/// One bin of a reliability diagram.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReliabilityBin {
    /// Lower edge of stated probability.
    pub lo: f64,
    /// Upper edge of stated probability.
    pub hi: f64,
    /// Cases.
    pub n: u32,
    /// Mean stated probability.
    pub mean_stated: f64,
    /// Observed frequency.
    pub observed: f64,
    /// Interval of the observed frequency.
    pub ci: Interval,
}

/// Brier scores of one strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StrategyBrier {
    /// Strategy id.
    pub id: String,
    /// Cases.
    pub n: u32,
    /// Brier score.
    pub brier: f64,
    /// Base-rate Brier score.
    pub brier_baseline: f64,
    /// End-of-run playbook offset `δ_s` (docs/07 §7.2): the strategy's observed target rate minus the mean, over
    /// its cases, of an isotonic map of the outcome on `p_raw` fitted to all the report's cases. `n` is `n_s`.
    #[serde(default)]
    pub offset_delta: f64,
    /// Weight of that offset, `n_s / (n_s + 50)`.
    #[serde(default)]
    pub offset_weight: f64,
}

/// Count of probabilities with one calibration status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StatusCount {
    /// Status.
    pub status: CalibrationStatus,
    /// Count.
    pub count: u32,
}

/// Calibration of stated `P(target)` against shadow resolutions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CalibrationReport {
    /// Resolved cases.
    pub n: u32,
    /// Observed target rate.
    pub base_rate: f64,
    /// Brier score.
    pub brier: f64,
    /// Brier score of the base rate.
    pub brier_baseline: f64,
    /// `1 − brier / brier_baseline`.
    pub brier_skill: f64,
    /// Log loss.
    pub log_loss: f64,
    /// Log loss of the base rate.
    pub log_loss_baseline: f64,
    /// Expected calibration error.
    pub ece: f64,
    /// Reliability bins.
    pub bins: Vec<ReliabilityBin>,
    /// Per strategy.
    pub by_strategy: Vec<StrategyBrier>,
    /// Probabilities by calibration status.
    pub status_counts: Vec<StatusCount>,
    /// Cases from shadow plans of the reported sessions; with `from_burn_in`, the rest are real plans.
    #[serde(default)]
    pub from_shadow: u32,
    /// Cases from shadow plans made during burn-in sessions.
    #[serde(default)]
    pub from_burn_in: u32,
}

/// Confusion matrix; rows are the truth, columns the label, both in `labels` order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Confusion {
    /// Label order.
    pub labels: Vec<PatternKind>,
    /// Counts, rows = truth.
    pub counts: Vec<Vec<u32>>,
}

/// Day-type scores at one clock time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TimedScore {
    /// ET clock time, e.g. "10:00".
    pub at: String,
    /// Cases.
    pub n: u32,
    /// Log loss.
    pub log_loss: f64,
    /// Log loss of the uniform baseline.
    pub log_loss_uniform: f64,
    /// Log loss of the class-frequency baseline.
    pub log_loss_freq: f64,
    /// Top-1 accuracy.
    pub top1: f64,
    /// Top-1 accuracy of the climatology reference: always the most frequent true class of the scored cases
    /// (its log loss is `log_loss_freq`). A reference line only; the model never sees it.
    #[serde(default)]
    pub top1_climatology: f64,
}

/// Plans of one strategy on one true day type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlansByDayType {
    /// Strategy id.
    pub strategy: String,
    /// True day type.
    pub true_type: PatternKind,
    /// Plans proposed.
    pub plans: u32,
    /// Plans entered.
    pub entered: u32,
    /// Target rate.
    pub target_rate: Option<f64>,
    /// Mean R.
    pub mean_r: Option<f64>,
}

/// Inference scored against the generator's hidden labels (synthetic runs only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TruthReport {
    /// Sessions scored.
    pub sessions: u32,
    /// Accuracy of the arg-max regime.
    pub regime_accuracy: f64,
    /// Regime log loss.
    pub regime_log_loss: f64,
    /// Regime log loss of the uniform baseline.
    pub regime_log_loss_uniform: f64,
    /// Regime log loss of the climatology reference: the constant forecast equal to the scored sessions' own
    /// true-regime frequencies (a reference line only; the model never sees the truth).
    #[serde(default)]
    pub regime_log_loss_climatology: f64,
    /// Accuracy of the climatology reference (always the most frequent true regime).
    #[serde(default)]
    pub regime_accuracy_climatology: f64,
    /// Regime Brier score, `mean Σ_l (p_l − y_l)²` over the four labels (0 best, 2 worst).
    #[serde(default)]
    pub regime_brier: f64,
    /// Regime Brier score of the uniform forecast (0.75).
    #[serde(default)]
    pub regime_brier_uniform: f64,
    /// Regime Brier score of the climatology reference, `1 − Σ_l f_l²`.
    #[serde(default)]
    pub regime_brier_climatology: f64,
    /// Accuracy of "same as yesterday's fitted state".
    pub regime_persistence_accuracy: f64,
    /// Mean delay in sessions after a true regime change.
    pub regime_mean_delay: Option<f64>,
    /// End-of-day labeller confusion.
    pub labeller: Confusion,
    /// Labeller accuracy.
    pub labeller_accuracy: f64,
    /// Day-type posterior scores at 10:00, 11:00, 13:00, 15:00.
    pub day_type: Vec<TimedScore>,
    /// Episode top-1 accuracy.
    pub episode_top1: f64,
    /// Episode log loss.
    pub episode_log_loss: f64,
    /// Episode log loss of the class-frequency baseline.
    pub episode_log_loss_freq: f64,
    /// Correlation of forecast and true `sigma_day`.
    pub vol_corr: f64,
    /// Mean ratio of forecast to true `sigma_day`.
    pub vol_ratio: f64,
    /// Mean absolute percentage error of `sigma_day`.
    pub vol_mape: f64,
    /// Plans by strategy and true day type.
    pub plans_by_true_day_type: Vec<PlansByDayType>,
    /// When the true day type's probability first exceeded 0.5 (docs/11 §5).
    pub day_type_first_confident: FirstConfident,
}

/// Symbol-days whose true day type first exceeded probability 0.5 at one checkpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FirstConfidentAt {
    /// ET clock time of the checkpoint, e.g. "10:00".
    pub at: String,
    /// Symbol-days.
    pub count: u32,
}

/// Distribution of the earliest checkpoint at which the true day type's probability exceeded 0.5.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FirstConfident {
    /// Per checkpoint, in clock order (10:00, 11:00, 13:00, 15:00).
    pub by_checkpoint: Vec<FirstConfidentAt>,
    /// Symbol-days with snapshots where it never did.
    pub never: u32,
}

/// One seed's run in a backtest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SeedResult {
    /// Seed.
    pub seed: u64,
    /// Run.
    pub run_id: RunId,
    /// Summary.
    pub summary: EvalSummary,
    /// SHA-256 of the output-event stream.
    pub output_hash: String,
}

/// Median and 5th–95th percentile across seeds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Spread {
    /// Median.
    pub median: f64,
    /// 5th percentile.
    pub p05: f64,
    /// 95th percentile.
    pub p95: f64,
}

/// One point of the across-seed equity band: session-close equity as a fraction of starting cash.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EquityBandPoint {
    /// Reported session, 0 for the first one.
    pub day_index: u32,
    /// 5th percentile across the seeds that have this session.
    pub p05: f64,
    /// Median.
    pub p50: f64,
    /// 95th percentile.
    pub p95: f64,
}

/// Group statistics under one grouping key (strategy, bucket, regime, thesis, exit reason, session).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GroupSet {
    /// Grouping key.
    pub by: String,
    /// One entry per group value.
    pub stats: Vec<GroupStats>,
}

/// A multi-seed backtest report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BacktestReport {
    /// Report id.
    pub report_id: String,
    /// Label.
    pub label: Option<String>,
    /// Config hash of the runs.
    pub config_hash: String,
    /// True for synthetic data.
    pub synthetic: bool,
    /// `MARKET_MODEL_VERSION` of the generator.
    pub market_model_version: u32,
    /// "running" | "completed" | "failed".
    pub status: String,
    /// Per-seed results.
    pub seeds: Vec<SeedResult>,
    /// Net return across seeds.
    pub net_return: Spread,
    /// Expectancy across seeds (seeds with at least 30 trades); `None` when no seed has a value.
    #[serde(default)]
    pub expectancy_r: Option<Spread>,
    /// Sharpe across seeds (seeds where it is defined); `None` when no seed has a value.
    #[serde(default)]
    pub sharpe: Option<Spread>,
    /// Maximum drawdown across seeds.
    pub max_drawdown: Spread,
    /// Share of seeds with a positive net result.
    pub positive_share: f64,
    /// Pooled over all trades.
    pub pooled: EvalSummary,
    /// Grouped statistics.
    pub groups: Vec<GroupSet>,
    /// Calibration.
    pub calibration: CalibrationReport,
    /// Truth report.
    pub truth: TruthReport,
    /// Distinct configurations tried (N of the deflated Sharpe).
    pub trials: u32,
    /// Deflated Sharpe ratio.
    pub dsr: Option<f64>,
    /// The fixed synthetic-data sentence.
    pub notice: String,
    /// Session-close equity ÷ starting cash across seeds, one point per reported session.
    #[serde(default)]
    pub equity_band: Vec<EquityBandPoint>,
}
