//! Execution cost model shared by the simulator, strategies and the outcome estimate (docs/10 §4, §5, §7).

use crate::money::{MICROS_PER_DOLLAR, Money};
use crate::order::OrderSide;
use serde::{Deserialize, Serialize};

/// Fill and cost parameters of the paper broker (embedded in `Policy::exec`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct ExecConfig {
    /// Version (1).
    pub version: u32,
    /// Maximum share of a bar's volume (0.10).
    pub max_participation: f64,
    /// Square-root impact coefficient, dimensionless (0.7).
    pub impact_coeff: f64,
    /// Extra slippage on stop fills, basis points (5.0).
    pub stop_slippage_bps: f64,
    /// Commission per share, dollars (0.0).
    pub commission_per_share: f64,
    /// Regulatory fee on sells, dollars per million of notional (27.80, illustrative).
    pub sec_fee_per_million: f64,
    /// Activity fee on sells, dollars per share (0.000166, illustrative).
    pub taf_per_share: f64,
    /// Cap of the activity fee per fill, dollars (8.30, illustrative).
    pub taf_cap: f64,
    /// Entry and its own stop in one bar: the stop fills in that bar (docs/10 §3.5 rule 2; true).
    /// Rule 1 (stop and target both reachable: the stop fills) always applies.
    pub same_bar_stop: bool,
}

impl Default for ExecConfig {
    fn default() -> Self {
        Self {
            version: 1,
            max_participation: 0.10,
            impact_coeff: 0.7,
            stop_slippage_bps: 5.0,
            commission_per_share: 0.0,
            sec_fee_per_million: 27.80,
            taf_per_share: 0.000_166,
            taf_cap: 8.30,
            same_bar_stop: true,
        }
    }
}

/// Square-root market impact per share, dollars: `impact_coeff × sigma_day × √(qty / adv20) × px`.
///
/// `sigma_day` is the daily volatility as a decimal; returns 0 when `adv20 ≤ 0` or inputs are not finite.
pub fn impact(px: f64, sigma_day: f64, qty: f64, adv20: f64, cfg: &ExecConfig) -> f64 {
    if adv20 <= 0.0 || qty <= 0.0 {
        return 0.0;
    }
    let x = cfg.impact_coeff * sigma_day * (qty / adv20).sqrt() * px;
    if x.is_finite() { x.max(0.0) } else { 0.0 }
}

/// Fees of one fill, rounded up to the micro-dollar: commission on every fill; on sells the
/// regulatory fee on notional and the activity fee per share (capped).
pub fn fill_fees(side: OrderSide, px: f64, qty: i64, cfg: &ExecConfig) -> Money {
    let q = qty.unsigned_abs() as f64;
    let mut dollars = cfg.commission_per_share * q;
    if side == OrderSide::Sell {
        dollars += cfg.sec_fee_per_million * px * q / 1e6;
        dollars += (cfg.taf_per_share * q).min(cfg.taf_cap);
    }
    if !dollars.is_finite() || dollars <= 0.0 {
        return Money::ZERO;
    }
    // Round up, but forgive floating-point noise below a thousandth of a micro-dollar.
    let micros = dollars * MICROS_PER_DOLLAR as f64;
    Money((micros - 1e-3).ceil().max(0.0) as i64)
}

/// Estimated round-trip cost per share, dollars, for entering and exiting `qty_hint` shares (docs/10 §5):
/// spread + entry and exit impact + half a stop slippage + fees per share for one buy and one sell.
pub fn estimate_round_trip(
    px: f64,
    spread_bps: f64,
    sigma_day: f64,
    adv20: f64,
    qty_hint: f64,
    cfg: &ExecConfig,
) -> f64 {
    let spread = px * spread_bps / 1e4;
    let imp = 2.0 * impact(px, sigma_day, qty_hint, adv20, cfg);
    let stop = px * cfg.stop_slippage_bps / 1e4 * 0.5;
    let q = qty_hint.max(1.0);
    let taf = (cfg.taf_per_share * q).min(cfg.taf_cap) / q;
    let fees = 2.0 * cfg.commission_per_share + cfg.sec_fee_per_million * px / 1e6 + taf;
    let total = spread + imp + stop + fees;
    if total.is_finite() { total } else { f64::MAX }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impact_follows_square_root_law() {
        let cfg = ExecConfig::default();
        let one = impact(10.0, 0.02, 100.0, 1_000_000.0, &cfg);
        let four = impact(10.0, 0.02, 400.0, 1_000_000.0, &cfg);
        assert!((four / one - 2.0).abs() < 1e-12);
        assert!((one - 0.7 * 0.02 * 0.01 * 10.0).abs() < 1e-15);
        assert_eq!(impact(10.0, 0.02, 100.0, 0.0, &cfg), 0.0);
    }

    #[test]
    fn fees_on_sells_only_and_rounded_up() {
        let cfg = ExecConfig::default();
        assert_eq!(fill_fees(OrderSide::Buy, 10.0, 100, &cfg), Money::ZERO);
        // 27.80 × 1000 / 1e6 = 0.0278; TAF 0.0166 → 0.0444
        assert_eq!(fill_fees(OrderSide::Sell, 10.0, 100, &cfg), Money(44_400));
        // TAF capped at 8.30 for 100 000 shares.
        let big = fill_fees(OrderSide::Sell, 1.0, 100_000, &cfg);
        assert_eq!(big, Money::from_dollars(2.78 + 8.30));
        let odd = ExecConfig {
            commission_per_share: 0.000_000_3,
            ..cfg
        };
        assert_eq!(fill_fees(OrderSide::Buy, 1.0, 1, &odd), Money(1));
    }

    #[test]
    fn round_trip_estimate_adds_components() {
        let cfg = ExecConfig::default();
        let est = estimate_round_trip(20.0, 10.0, 0.03, 2_000_000.0, 500.0, &cfg);
        let expect = 20.0 * 10.0 / 1e4
            + 2.0 * impact(20.0, 0.03, 500.0, 2_000_000.0, &cfg)
            + 20.0 * 5.0 / 1e4 * 0.5
            + 27.80 * 20.0 / 1e6
            + 0.000_166;
        assert!((est - expect).abs() < 1e-12, "{est} vs {expect}");
    }
}
