//! Comparing two backtest reports (docs/11 §4.4, WP-46): per-seed differences, their mean and a
//! 90 % bootstrap interval over seeds.

use serde::{Deserialize, Serialize};

/// One seed's value of a metric in each report and the difference `b − a`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SeedValue {
    /// Seed.
    pub seed: u64,
    /// Value in report A (`None`: the seed is not in A, or the metric is undefined there).
    pub a: Option<f64>,
    /// Value in report B.
    pub b: Option<f64>,
    /// `b − a` when both exist (paired comparisons only).
    pub diff: Option<f64>,
}

/// One metric compared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ComparedMetric {
    /// `net_return` (fraction), `expectancy_r` (R per trade), `max_drawdown` (fraction) or `trades` (count).
    pub metric: String,
    /// Per seed, in seed order.
    pub per_seed: Vec<SeedValue>,
    /// Mean of `b − a` over seeds with both values (paired), or `mean(b) − mean(a)` (unpaired).
    pub mean_diff: Option<f64>,
    /// 5th percentile of the bootstrap distribution of `mean_diff`.
    pub lo: Option<f64>,
    /// 95th percentile.
    pub hi: Option<f64>,
    /// Seeds behind `mean_diff` (paired: seeds with both values).
    pub n: u32,
}

/// Two reports compared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Comparison {
    /// Report A.
    pub report_a: String,
    /// Report B.
    pub report_b: String,
    /// True for a comparison paired by seed (same seeds, sessions and market).
    pub paired: bool,
    /// Bootstrap resamples behind each interval.
    pub resamples: u32,
    /// `net_return`, `expectancy_r`, `max_drawdown`, `trades`.
    pub metrics: Vec<ComparedMetric>,
    /// The synthetic-market notice.
    pub notice: String,
}
