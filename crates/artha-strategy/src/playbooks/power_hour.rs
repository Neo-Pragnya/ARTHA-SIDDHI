//! `power_hour_long` — late continuation in the PowerHour bucket (docs/08 §4.6). A research hypothesis.
//!
//! Parameters: `active_from_min`, `active_to_min` (minutes of a full 390-minute session; on an early
//! close the window keeps its distance from the close, so 330–370 becomes the last 60 to 20 minutes),
//! `forming_ret_open_sigma`, `forming_min_range_pos`, `min_ret_open_sigma`, `min_efficiency`,
//! `min_range_pos`, `min_p_trend_up`, `min_rvol`, `stop_atr`, `target_r`, `expiry_min`. The time stop
//! is `flat_by`.

use crate::build::{Checks, Spec, TargetRule, decide, in_bucket, round_tick, tick};
use crate::context::{Proposal, Strategy, StrategyContext};
use crate::params::params;
use artha_core::prelude::*;

/// Minutes of a full regular session.
const FULL_SESSION_MIN: f64 = 390.0;

params! {
    /// Thresholds of `power_hour_long`.
    PowerHourParams {
        /// First minute of a full session at which it proposes (330 = 15:00 ET).
        active_from_min,
        /// Last minute at which it proposes (370 = 15:40 ET).
        active_to_min,
        /// Forming: minimum `ret_open / sigma_day`.
        forming_ret_open_sigma,
        /// Forming: minimum `range_pos`.
        forming_min_range_pos,
        /// Setup: minimum `ret_open / sigma_day`.
        min_ret_open_sigma,
        /// Setup: minimum `efficiency_30m`.
        min_efficiency,
        /// Setup: minimum `range_pos`.
        min_range_pos,
        /// Setup: minimum `p(TrendUp)`.
        min_p_trend_up,
        /// Setup: minimum `rvol_tod`.
        min_rvol,
        /// Stop at `max(vwap, last − k·ATR)`.
        stop_atr,
        /// Target in R.
        target_r,
        /// Entry window, minutes.
        expiry_min,
    }
}

/// Late continuation: strong trend days continue into the close.
#[derive(Debug, Clone)]
pub struct PowerHourLong {
    /// Parameters.
    pub p: PowerHourParams,
}

/// Invalidation code: a 5-minute close below the 20-period EMA of 5-minute closes.
pub const CLOSE_BELOW_EMA20_5M: &str = "close_below_ema20_5m";

impl Strategy for PowerHourLong {
    fn id(&self) -> &'static str {
        "power_hour_long"
    }
    fn version(&self) -> u32 {
        1
    }
    fn buckets(&self) -> &'static [BucketId] {
        &[BucketId::PowerHour]
    }

    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal {
        let p = &self.p;
        let Some(bucket) = in_bucket(ctx, self.buckets()) else {
            return Proposal::Skip;
        };
        let shift = FULL_SESSION_MIN - f64::from(ctx.session.regular_minutes());
        let m = f64::from(ctx.minute_of_session);
        if m < p.active_from_min - shift || m > p.active_to_min - shift {
            return Proposal::Skip;
        }
        let i = &ctx.features.intraday;
        let ret_sigma = ctx.per_sigma(i.ret_open);

        let mut forming = Checks::new();
        forming.min("intraday.ret_open_sigma", ret_sigma, p.forming_ret_open_sigma);
        forming.min("intraday.range_pos", i.range_pos, p.forming_min_range_pos);

        let mut setup = Checks::new();
        setup.min("intraday.ret_open_sigma", ret_sigma, p.min_ret_open_sigma);
        setup.min("intraday.efficiency_30m", i.efficiency_30m, p.min_efficiency);
        setup.min("intraday.range_pos", i.range_pos, p.min_range_pos);
        setup.min(
            "day_type.p_trend_up",
            ctx.p(PatternKind::TrendUp),
            p.min_p_trend_up,
        );
        setup.min("intraday.rvol_tod", i.rvol_tod, p.min_rvol);

        decide(ctx, self.reference(), bucket, forming, setup, || {
            let (last, vwap, atr) = (i.last?, i.vwap?, i.atr_5m.filter(|a| *a > 0.0)?);
            Some(Spec {
                thesis: PatternKind::TrendUp,
                entry: EntrySpec::Limit {
                    px: round_tick(last + tick(last)),
                },
                stop_raw: vwap.max(last - p.stop_atr * atr),
                target: TargetRule::R(p.target_r),
                expiry_min: p.expiry_min,
                time_stop_min: None,
                invalidation: CLOSE_BELOW_EMA20_5M,
            })
        })
    }

    fn invalidated(&self, ctx: &StrategyContext<'_>, _plan: &TradePlan) -> Option<String> {
        let i = &ctx.features.intraday;
        (i.last? < i.ema20_5m?).then(|| CLOSE_BELOW_EMA20_5M.to_string())
    }
}
