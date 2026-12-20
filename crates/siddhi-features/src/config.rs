//! `FeatureConfig`: retention and indicator parameters of a `SymbolState`.

use artha_core::config::MarketConfig;
use serde::{Deserialize, Serialize};

/// Parameters of the feature pipeline (defaults from docs/06 §2–5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FeatureConfig {
    /// Sessions of one- and five-minute bars kept (10).
    pub intraday_history_days: u32,
    /// Sessions of fifteen-minute bars kept (20).
    pub m15_history_days: u32,
    /// Opening-range window, minutes (15).
    pub opening_range_min: u16,
    /// Sessions in the time-of-day volume profile (10).
    pub rvol_days: u32,
    /// Pivot strength on 5-minute bars (3).
    pub pivot_k: u32,
    /// EWMA variance decay (0.94).
    pub ewma_lambda: f64,
    /// Kaufman efficiency window on one-minute closes (30).
    pub efficiency_n: u32,
}

impl Default for FeatureConfig {
    fn default() -> Self {
        Self {
            intraday_history_days: 10,
            m15_history_days: 20,
            opening_range_min: 15,
            rvol_days: 10,
            pivot_k: 3,
            ewma_lambda: 0.94,
            efficiency_n: 30,
        }
    }
}

impl FeatureConfig {
    /// Defaults, keeping no more sessions of one- and five-minute bars than the market delivers at
    /// warm-up and no more than the default 10 (the warm-up may deliver more, e.g. 22 for the `rv_m`
    /// term of the volatility forecast, which reads them directly).
    pub fn from_market(m: &MarketConfig) -> Self {
        let d = Self::default();
        Self {
            intraday_history_days: m.intraday_history_days.clamp(1, d.intraday_history_days),
            ..d
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_is_capped_at_the_default_and_the_market() {
        let mut m = MarketConfig {
            intraday_history_days: 22,
            ..MarketConfig::default()
        };
        assert_eq!(FeatureConfig::from_market(&m).intraday_history_days, 10);
        m.intraday_history_days = 4;
        assert_eq!(FeatureConfig::from_market(&m).intraday_history_days, 4);
        m.intraday_history_days = 0;
        assert_eq!(FeatureConfig::from_market(&m).intraday_history_days, 1);
    }
}
