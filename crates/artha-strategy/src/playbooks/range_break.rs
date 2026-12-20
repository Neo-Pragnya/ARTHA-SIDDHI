//! `range_break_long` — afternoon range break (docs/08 §4.5). A research hypothesis.
//!
//! Parameters: `forming_ret_open_sigma`, `forming_max_range_30m_atr`, `min_ret_open_sigma`,
//! `max_range_30m_atr`, `min_p_trend_up`, `max_below_high_30m_atr`, `entry_limit_atr`, `stop_atr`,
//! `target_r`, `expiry_min`. The time stop is `flat_by`. `last > vwap` is a fixed rule.

use crate::build::{
    Checks, Spec, TargetRule, closed_below_vwap_twice, decide, diff, in_bucket, stop_limit_above,
};
use crate::context::{Proposal, Strategy, StrategyContext};
use crate::params::params;
use crate::playbooks::vwap_pullback::CLOSE_BELOW_VWAP_2BARS;
use artha_core::prelude::*;

params! {
    /// Thresholds of `range_break_long`.
    RangeBreakParams {
        /// Forming: minimum `ret_open / sigma_day`.
        forming_ret_open_sigma,
        /// Forming: maximum `range_30m_atr`.
        forming_max_range_30m_atr,
        /// Setup: minimum `ret_open / sigma_day`.
        min_ret_open_sigma,
        /// Setup: maximum `range_30m_atr`.
        max_range_30m_atr,
        /// Setup: minimum `p(TrendUp)`.
        min_p_trend_up,
        /// Setup: `last ≥ high_30m − k·ATR`.
        max_below_high_30m_atr,
        /// Entry limit above the trigger, in ATR.
        entry_limit_atr,
        /// Stop below `low_30m`, in ATR.
        stop_atr,
        /// Target in R.
        target_r,
        /// Entry window, minutes.
        expiry_min,
    }
}

/// Afternoon range break: an up day that tightens after lunch resumes when the range breaks upward.
#[derive(Debug, Clone)]
pub struct RangeBreakLong {
    /// Parameters.
    pub p: RangeBreakParams,
}

impl Strategy for RangeBreakLong {
    fn id(&self) -> &'static str {
        "range_break_long"
    }
    fn version(&self) -> u32 {
        1
    }
    fn buckets(&self) -> &'static [BucketId] {
        &[BucketId::Afternoon]
    }

    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal {
        let p = &self.p;
        let Some(bucket) = in_bucket(ctx, self.buckets()) else {
            return Proposal::Skip;
        };
        let i = &ctx.features.intraday;
        let ret_sigma = ctx.per_sigma(i.ret_open);
        let above_vwap = diff(i.last, i.vwap);

        let mut forming = Checks::new();
        forming.min("intraday.ret_open_sigma", ret_sigma, p.forming_ret_open_sigma);
        forming.above("intraday.last_minus_vwap", above_vwap, 0.0);
        forming.max(
            "intraday.range_30m_atr",
            i.range_30m_atr,
            p.forming_max_range_30m_atr,
        );

        let atr = i.atr_5m.filter(|a| *a > 0.0);
        let near_high = diff(i.last, i.high_30m).zip(atr).map(|(d, a)| d / a);
        let mut setup = Checks::new();
        setup.min("intraday.ret_open_sigma", ret_sigma, p.min_ret_open_sigma);
        setup.above("intraday.last_minus_vwap", above_vwap, 0.0);
        setup.max("intraday.range_30m_atr", i.range_30m_atr, p.max_range_30m_atr);
        setup.min(
            "day_type.p_trend_up",
            ctx.p(PatternKind::TrendUp),
            p.min_p_trend_up,
        );
        setup.min(
            "intraday.last_vs_high_30m_atr",
            near_high,
            -p.max_below_high_30m_atr,
        );

        decide(ctx, self.reference(), bucket, forming, setup, || {
            let atr = atr?;
            Some(Spec {
                thesis: PatternKind::TrendUp,
                entry: stop_limit_above(i.high_30m?, p.entry_limit_atr, atr),
                stop_raw: i.low_30m? - p.stop_atr * atr,
                target: TargetRule::R(p.target_r),
                expiry_min: p.expiry_min,
                time_stop_min: None,
                invalidation: CLOSE_BELOW_VWAP_2BARS,
            })
        })
    }

    fn invalidated(&self, ctx: &StrategyContext<'_>, _plan: &TradePlan) -> Option<String> {
        closed_below_vwap_twice(ctx.features).then(|| CLOSE_BELOW_VWAP_2BARS.to_string())
    }
}
