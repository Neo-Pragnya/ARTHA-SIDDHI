//! `vwap_pullback_long` — pullback to VWAP in an up-trend, LateMorning and Afternoon (docs/08 §4.2).
//! A research hypothesis.
//!
//! Parameters: `forming_ret_open_sigma`, `forming_above_vwap_frac`, `min_ret_open_sigma`,
//! `min_above_vwap_frac`, `min_higher_lows`, `min_p_trend_up`, `min_vwap_dist_atr`, `max_vwap_dist_atr`,
//! `min_pullback_depth`, `max_pullback_depth`, `stop_atr`, `min_target_r`, `target_r`, `expiry_min`,
//! `time_stop_min`. "The pullback has turned" is the fixed rule `ret_5m > 0`.

use crate::build::{Checks, Spec, TargetRule, closed_below_vwap_twice, decide, in_bucket, round_tick};
use crate::context::{Proposal, Strategy, StrategyContext};
use crate::params::params;
use artha_core::prelude::*;

params! {
    /// Thresholds of `vwap_pullback_long`.
    VwapPullbackParams {
        /// Forming: minimum `ret_open / sigma_day`.
        forming_ret_open_sigma,
        /// Forming: minimum `above_vwap_frac`.
        forming_above_vwap_frac,
        /// Setup: minimum `ret_open / sigma_day`.
        min_ret_open_sigma,
        /// Setup: minimum `above_vwap_frac`.
        min_above_vwap_frac,
        /// Setup: minimum `higher_lows`.
        min_higher_lows,
        /// Setup: minimum `p(TrendUp)`.
        min_p_trend_up,
        /// Setup: lowest `vwap_dist_atr`.
        min_vwap_dist_atr,
        /// Setup: highest `vwap_dist_atr`.
        max_vwap_dist_atr,
        /// Setup: shallowest `pullback_depth`.
        min_pullback_depth,
        /// Setup: deepest `pullback_depth`.
        max_pullback_depth,
        /// Stop below `min(last_pivot_low, vwap)`, in ATR.
        stop_atr,
        /// The day high is the target when it gives at least this many R.
        min_target_r,
        /// Otherwise the target in R.
        target_r,
        /// Entry window, minutes.
        expiry_min,
        /// Time stop, minutes.
        time_stop_min,
    }
}

/// Pullback to VWAP on a trend day: the first orderly pullbacks are bought.
#[derive(Debug, Clone)]
pub struct VwapPullbackLong {
    /// Parameters.
    pub p: VwapPullbackParams,
}

/// Invalidation code: two consecutive 5-minute closes below VWAP.
pub const CLOSE_BELOW_VWAP_2BARS: &str = "close_below_vwap_2bars";

impl Strategy for VwapPullbackLong {
    fn id(&self) -> &'static str {
        "vwap_pullback_long"
    }
    fn version(&self) -> u32 {
        1
    }
    fn buckets(&self) -> &'static [BucketId] {
        &[BucketId::LateMorning, BucketId::Afternoon]
    }

    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal {
        let p = &self.p;
        let Some(bucket) = in_bucket(ctx, self.buckets()) else {
            return Proposal::Skip;
        };
        let i = &ctx.features.intraday;
        let ret_sigma = ctx.per_sigma(i.ret_open);

        let mut forming = Checks::new();
        forming.min("intraday.ret_open_sigma", ret_sigma, p.forming_ret_open_sigma);
        forming.min(
            "intraday.above_vwap_frac",
            i.above_vwap_frac,
            p.forming_above_vwap_frac,
        );

        let mut setup = Checks::new();
        setup.min("intraday.ret_open_sigma", ret_sigma, p.min_ret_open_sigma);
        setup.min(
            "intraday.above_vwap_frac",
            i.above_vwap_frac,
            p.min_above_vwap_frac,
        );
        setup.min("intraday.higher_lows", i.higher_lows, p.min_higher_lows);
        setup.min(
            "day_type.p_trend_up",
            ctx.p(PatternKind::TrendUp),
            p.min_p_trend_up,
        );
        setup.between(
            "intraday.vwap_dist_atr",
            i.vwap_dist_atr,
            p.min_vwap_dist_atr,
            p.max_vwap_dist_atr,
        );
        setup.between(
            "intraday.pullback_depth",
            i.pullback_depth,
            p.min_pullback_depth,
            p.max_pullback_depth,
        );
        setup.above("intraday.ret_5m", i.ret_5m, 0.0);

        decide(ctx, self.reference(), bucket, forming, setup, || {
            let (last, vwap, atr) = (i.last?, i.vwap?, i.atr_5m.filter(|a| *a > 0.0)?);
            let pivot = i.last_pivot_low?;
            Some(Spec {
                thesis: PatternKind::TrendUp,
                entry: EntrySpec::Limit { px: round_tick(last) },
                stop_raw: pivot.min(vwap) - p.stop_atr * atr,
                target: TargetRule::LevelOr {
                    level: i.day_high?,
                    min_r: p.min_target_r,
                    fallback_r: p.target_r,
                },
                expiry_min: p.expiry_min,
                time_stop_min: Some(p.time_stop_min),
                invalidation: CLOSE_BELOW_VWAP_2BARS,
            })
        })
    }

    fn invalidated(&self, ctx: &StrategyContext<'_>, _plan: &TradePlan) -> Option<String> {
        closed_below_vwap_twice(ctx.features).then(|| CLOSE_BELOW_VWAP_2BARS.to_string())
    }
}
