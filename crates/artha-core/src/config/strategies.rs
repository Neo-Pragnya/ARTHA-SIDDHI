//! Strategy configuration (docs/08 §6). Parameter names follow the playbook tables of docs/08 §4;
//! times are minutes of the regular session, thresholds in the units of the feature they compare.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Enabled strategies and shared plan rules (`config/strategies.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct StrategiesConfig {
    /// Version (1).
    pub version: u32,
    /// Minimum reward to risk (1.2).
    pub min_rr: f64,
    /// Minimum conservative net edge in R (0.05).
    pub min_edge_r: f64,
    /// New plans per scan (6).
    pub max_plans_per_scan: u32,
    /// Cool-down after a stop-out on a symbol, minutes (30).
    pub cooldown_after_stop_min: u32,
    /// `P(Stress)` at or above which strategies abstain (0.5).
    pub stress_block: f64,
    /// Keep well-formed setups that fail the edge rule or the per-scan cap as shadow plans (true).
    pub shadow_enabled: bool,
    /// No new shadow plan for a (strategy, symbol) for this long after its last shadow plan resolved, minutes (30).
    pub shadow_cooldown_min: u32,
    /// New shadow plans per scan, highest `p_raw` first (12).
    pub max_shadow_per_scan: u32,
    /// Live shadow plans in total; at this count no new ones are made (400).
    pub max_live_shadow: u32,
    /// One entry per playbook, in registry order.
    pub strategies: Vec<StrategyConfig>,
}

/// One playbook's switches and parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct StrategyConfig {
    /// Strategy id.
    pub id: String,
    /// Enabled.
    pub enabled: bool,
    /// Move the stop to entry after this many R in favour (off by default).
    pub breakeven_at_r: Option<f64>,
    /// Thresholds by name, e.g. `"min_p_trend_up" = 0.35`.
    pub params: BTreeMap<String, f64>,
}

impl StrategyConfig {
    /// A parameter by name.
    pub fn param(&self, name: &str) -> Option<f64> {
        self.params.get(name).copied()
    }
}

fn strategy(id: &str, enabled: bool, params: &[(&str, f64)]) -> StrategyConfig {
    StrategyConfig {
        id: id.into(),
        enabled,
        breakeven_at_r: None,
        params: params.iter().map(|&(k, v)| (k.to_string(), v)).collect(),
    }
}

/// The six Phase 1 playbooks of docs/08 §4 with their default thresholds.
pub fn default_strategies() -> Vec<StrategyConfig> {
    vec![
        strategy(
            "orb_long",
            true,
            &[
                ("active_from_min", 15.0),
                ("active_to_min", 55.0),
                ("forming_below_or_atr", 0.25),
                ("forming_min_rvol", 1.2),
                ("min_rvol", 1.5),
                ("min_p_trend_up", 0.35),
                ("max_p_spike_fade", 0.35),
                ("max_gap_sigma", 3.0),
                ("entry_limit_atr", 0.10),
                ("stop_min_atr", 0.8),
                ("stop_max_atr", 1.8),
                ("target_r", 2.0),
                ("expiry_min", 20.0),
                ("time_stop_min", 120.0),
            ],
        ),
        strategy(
            "vwap_pullback_long",
            true,
            &[
                ("forming_ret_open_sigma", 0.6),
                ("forming_above_vwap_frac", 0.6),
                ("min_ret_open_sigma", 0.8),
                ("min_above_vwap_frac", 0.7),
                ("min_higher_lows", 2.0),
                ("min_p_trend_up", 0.40),
                ("min_vwap_dist_atr", -0.3),
                ("max_vwap_dist_atr", 0.8),
                ("min_pullback_depth", 0.25),
                ("max_pullback_depth", 0.60),
                ("stop_atr", 0.3),
                ("min_target_r", 1.2),
                ("target_r", 2.0),
                ("expiry_min", 10.0),
                ("time_stop_min", 150.0),
            ],
        ),
        strategy(
            "plunge_reclaim_long",
            true,
            &[
                ("forming_plunge_sigma", 0.8),
                ("forming_lod_age_min", 15.0),
                ("min_p_plunge_recover", 0.40),
                ("min_lod_age_min", 20.0),
                ("min_higher_lows", 1.0),
                ("min_vwap_dist_atr", 0.0),
                ("max_vwap_dist_atr", 0.8),
                ("max_vwap_cross_count", 3.0),
                ("entry_limit_atr", 0.10),
                ("stop_atr", 0.2),
                ("min_target_r", 1.2),
                ("target_r", 2.0),
                ("expiry_min", 15.0),
                ("time_stop_min", 120.0),
            ],
        ),
        strategy(
            "range_revert_long",
            false,
            &[
                ("forming_min_p_range", 0.45),
                ("forming_max_range_pos", 0.30),
                ("min_p_range", 0.55),
                ("max_adx", 18.0),
                ("max_range_pos", 0.20),
                ("min_cost_multiple", 4.0),
                ("stop_atr", 0.6),
                ("invalidation_adx", 25.0),
                ("expiry_min", 10.0),
                ("time_stop_min", 90.0),
            ],
        ),
        strategy(
            "range_break_long",
            true,
            &[
                ("forming_ret_open_sigma", 0.4),
                ("forming_max_range_30m_atr", 2.5),
                ("min_ret_open_sigma", 0.5),
                ("max_range_30m_atr", 2.0),
                ("min_p_trend_up", 0.35),
                ("max_below_high_30m_atr", 0.3),
                ("entry_limit_atr", 0.10),
                ("stop_atr", 0.2),
                ("target_r", 2.0),
                ("expiry_min", 20.0),
            ],
        ),
        strategy(
            "power_hour_long",
            true,
            &[
                ("active_from_min", 330.0),
                ("active_to_min", 370.0),
                ("forming_ret_open_sigma", 0.8),
                ("forming_min_range_pos", 0.65),
                ("min_ret_open_sigma", 1.0),
                ("min_efficiency", 0.40),
                ("min_range_pos", 0.75),
                ("min_p_trend_up", 0.50),
                ("min_rvol", 1.0),
                ("stop_atr", 1.5),
                ("target_r", 1.5),
                ("expiry_min", 5.0),
            ],
        ),
    ]
}

impl Default for StrategiesConfig {
    fn default() -> Self {
        Self {
            version: 1,
            min_rr: 1.2,
            min_edge_r: 0.05,
            max_plans_per_scan: 6,
            cooldown_after_stop_min: 30,
            stress_block: 0.5,
            shadow_enabled: true,
            shadow_cooldown_min: 30,
            max_shadow_per_scan: 12,
            max_live_shadow: 400,
            strategies: default_strategies(),
        }
    }
}

impl StrategiesConfig {
    /// A strategy's configuration by id.
    pub fn get(&self, id: &str) -> Option<&StrategyConfig> {
        self.strategies.iter().find(|s| s.id == id)
    }
}
