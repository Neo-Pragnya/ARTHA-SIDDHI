//! Screener configuration (docs/06 §6): eligibility thresholds, score weights, tag levels, list sizes.

use serde::{Deserialize, Serialize};

/// Thresholds, weights and list sizes of the screener. Every value is a research starting point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenerConfig {
    /// Version (1); bumps whenever a default or a rule changes.
    pub version: u32,
    /// Minimum last price, dollars (5.00).
    pub min_price: f64,
    /// Maximum last price, dollars (1000).
    pub max_price: f64,
    /// Minimum 20-session average dollar volume, dollars (5,000,000).
    pub min_dollar_adv: f64,
    /// Minimum daily ATR ÷ close (0.012).
    pub min_atr_pct: f64,
    /// Maximum daily ATR ÷ close (0.15).
    pub max_atr_pct: f64,
    /// Maximum quoted spread, basis points of the mid (25).
    pub max_spread_bps: f64,
    /// Pump-pattern risk score at or above which a symbol is not eligible (60).
    pub pump_block: f64,
    /// Pump-pattern risk score at or above which the `PumpRisk` tag is set (40).
    pub pump_tag: f64,
    /// Eligible symbols kept per scan, best first (20); held symbols are kept in addition.
    pub max_candidates: u32,
    /// Rejected symbols kept per scan for display, best score first (30); held symbols in addition.
    pub max_rejected: u32,
    /// Minutes of session before which the early-session score rule applies (15, i.e. 09:45 ET).
    pub early_session_min: u16,
    /// `|gap_pct| / sigma_day` for the `GapUp` / `GapDown` tags (1.5).
    pub gap_tag_sigma: f64,
    /// `rvol_tod` for the `HighRvol` tag (2.0).
    pub high_rvol: f64,
    /// `efficiency_30m` for the `TrendDay` tag (0.5).
    pub trend_day_efficiency: f64,
    /// `|ret_open| / sigma_day` for the `TrendDay` tag (1.0).
    pub trend_day_sigma: f64,
    /// `dist_high20` at or above which the `NearHigh` tag is set (−0.02).
    pub near_high_dist: f64,
    /// Tickers excluded by configuration (rejection `Excluded`); empty by default.
    pub excluded: Vec<String>,
    /// Score component weights.
    pub weights: ScoreWeights,
}

/// Weights of the seven score components (docs/06 §6.2); they need not sum to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScoreWeights {
    /// Activity: `rvol_tod` (0.25).
    pub activity: f64,
    /// Movement: `|ret_open| / sigma_day` (0.20).
    pub movement: f64,
    /// Range: `atr_pct` (0.15).
    pub range: f64,
    /// Liquidity: `log10(dollar_adv20)` (0.15).
    pub liquidity: f64,
    /// Gap: `|gap_pct| / sigma_day` (0.10).
    pub gap: f64,
    /// Structure: `efficiency_30m` (0.10).
    pub structure: f64,
    /// Catalyst: a credible catalyst in the last session (0.05).
    pub catalyst: f64,
}

impl Default for ScoreWeights {
    fn default() -> Self {
        Self {
            activity: 0.25,
            movement: 0.20,
            range: 0.15,
            liquidity: 0.15,
            gap: 0.10,
            structure: 0.10,
            catalyst: 0.05,
        }
    }
}

impl Default for ScreenerConfig {
    fn default() -> Self {
        Self {
            version: 1,
            min_price: 5.0,
            max_price: 1000.0,
            min_dollar_adv: 5_000_000.0,
            min_atr_pct: 0.012,
            max_atr_pct: 0.15,
            max_spread_bps: 25.0,
            pump_block: 60.0,
            pump_tag: 40.0,
            max_candidates: 20,
            max_rejected: 30,
            early_session_min: 15,
            gap_tag_sigma: 1.5,
            high_rvol: 2.0,
            trend_day_efficiency: 0.5,
            trend_day_sigma: 1.0,
            near_high_dist: -0.02,
            excluded: Vec::new(),
            weights: ScoreWeights::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_toml_keeps_defaults_and_unknown_keys_fail() {
        let cfg: ScreenerConfig =
            serde_json::from_str(r#"{"max_candidates": 5, "weights": {"gap": 0.2}}"#).unwrap();
        assert_eq!(cfg.max_candidates, 5);
        assert_eq!(cfg.weights.gap, 0.2);
        assert_eq!(cfg.weights.activity, 0.25);
        assert_eq!(cfg.min_price, 5.0);
        assert!(serde_json::from_str::<ScreenerConfig>(r#"{"max_candidatez": 5}"#).is_err());
    }
}
