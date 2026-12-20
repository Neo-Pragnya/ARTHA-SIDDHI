//! `range_revert_long` — range reversion in the Midday bucket, disabled by default (docs/08 §4.4).
//! A research hypothesis.
//!
//! Parameters: `forming_min_p_range`, `forming_max_range_pos`, `min_p_range`, `max_adx` (strict),
//! `max_range_pos`, `min_cost_multiple` (`vwap − last ≥ k × est_cost_per_share`), `stop_atr`,
//! `invalidation_adx`, `expiry_min`, `time_stop_min`.

use crate::build::{Checks, Spec, TargetRule, decide, diff, in_bucket, round_tick};
use crate::context::{Proposal, Strategy, StrategyContext};
use crate::params::params;
use artha_core::prelude::*;

params! {
    /// Thresholds of `range_revert_long`.
    RangeRevertParams {
        /// Forming: minimum `p(Range)`.
        forming_min_p_range,
        /// Forming: maximum `range_pos`.
        forming_max_range_pos,
        /// Setup: minimum `p(Range)`.
        min_p_range,
        /// Setup: `adx_5m` strictly below this.
        max_adx,
        /// Setup: maximum `range_pos`.
        max_range_pos,
        /// Setup: `(vwap − last)` at least this multiple of the round-trip cost per share.
        min_cost_multiple,
        /// Stop below the day low, in ATR.
        stop_atr,
        /// Invalidation: `adx_5m` above this.
        invalidation_adx,
        /// Entry window, minutes.
        expiry_min,
        /// Time stop, minutes.
        time_stop_min,
    }
}

/// Range reversion: on a range day the lower edge reverts to VWAP.
#[derive(Debug, Clone)]
pub struct RangeRevertLong {
    /// Parameters.
    pub p: RangeRevertParams,
}

/// Invalidation code: ADX rising above the invalidation level (a trend is starting).
pub const ADX_RISING_ABOVE_25: &str = "adx_rising_above_25";

impl Strategy for RangeRevertLong {
    fn id(&self) -> &'static str {
        "range_revert_long"
    }
    fn version(&self) -> u32 {
        1
    }
    fn buckets(&self) -> &'static [BucketId] {
        &[BucketId::Midday]
    }

    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal {
        let p = &self.p;
        let Some(bucket) = in_bucket(ctx, self.buckets()) else {
            return Proposal::Skip;
        };
        let fs = ctx.features;
        let i = &fs.intraday;
        let p_range = ctx.p(PatternKind::Range);

        let mut forming = Checks::new();
        forming.min("day_type.p_range", p_range, p.forming_min_p_range);
        forming.max("intraday.range_pos", i.range_pos, p.forming_max_range_pos);

        let cost = i.last.map(|last| {
            estimate_round_trip(
                last,
                i.spread_bps.unwrap_or(0.0),
                ctx.inference.vol.sigma_day,
                fs.daily.adv20.unwrap_or(0.0),
                ctx.qty_hint,
                ctx.cost,
            )
        });
        let room = diff(i.vwap, i.last)
            .zip(cost)
            .map(|(d, c)| if c > 0.0 { d / c } else { f64::INFINITY });

        let mut setup = Checks::new();
        setup.min("day_type.p_range", p_range, p.min_p_range);
        setup.below("intraday.adx_5m", i.adx_5m, p.max_adx);
        setup.max("intraday.range_pos", i.range_pos, p.max_range_pos);
        setup.min("plan.vwap_room_cost_multiple", room, p.min_cost_multiple);

        decide(ctx, self.reference(), bucket, forming, setup, || {
            let atr = i.atr_5m.filter(|a| *a > 0.0)?;
            Some(Spec {
                thesis: PatternKind::Range,
                entry: EntrySpec::Limit {
                    px: round_tick(i.last?),
                },
                stop_raw: i.day_low? - p.stop_atr * atr,
                target: TargetRule::Level(i.vwap?),
                expiry_min: p.expiry_min,
                time_stop_min: Some(p.time_stop_min),
                invalidation: ADX_RISING_ABOVE_25,
            })
        })
    }

    fn invalidated(&self, ctx: &StrategyContext<'_>, _plan: &TradePlan) -> Option<String> {
        let adx = ctx.features.intraday.adx_5m?;
        (adx > self.p.invalidation_adx).then(|| ADX_RISING_ABOVE_25.to_string())
    }
}
