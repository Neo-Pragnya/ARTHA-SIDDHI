//! `plunge_reclaim_long` — reversal after a morning plunge, LateMorning (docs/08 §4.3). A research hypothesis.
//!
//! Parameters: `forming_plunge_sigma` (the day low at least this many sigmas below the open),
//! `forming_lod_age_min`, `min_p_plunge_recover`, `min_lod_age_min`, `min_higher_lows`,
//! `min_vwap_dist_atr`, `max_vwap_dist_atr`, `max_vwap_cross_count`, `entry_limit_atr`, `stop_atr`,
//! `min_target_r`, `target_r`, `expiry_min`, `time_stop_min`.

use crate::build::{Checks, Spec, TargetRule, decide, in_bucket, ratio, stop_limit_above};
use crate::context::{Proposal, Strategy, StrategyContext};
use crate::params::params;
use artha_core::prelude::*;

params! {
    /// Thresholds of `plunge_reclaim_long`.
    PlungeReclaimParams {
        /// Forming: `(day_low − session_open) / session_open ≤ −k · sigma_day`.
        forming_plunge_sigma,
        /// Forming: minimum `lod_age_min`.
        forming_lod_age_min,
        /// Setup: minimum `p(PlungeRecover)`.
        min_p_plunge_recover,
        /// Setup: minimum `lod_age_min`.
        min_lod_age_min,
        /// Setup: minimum `higher_lows`.
        min_higher_lows,
        /// Setup: lowest `vwap_dist_atr`.
        min_vwap_dist_atr,
        /// Setup: highest `vwap_dist_atr`.
        max_vwap_dist_atr,
        /// Setup: maximum `vwap_cross_count`.
        max_vwap_cross_count,
        /// Entry limit above the trigger, in ATR.
        entry_limit_atr,
        /// Stop below `last_pivot_low`, in ATR.
        stop_atr,
        /// The session open is the target when it gives at least this many R.
        min_target_r,
        /// Otherwise the target in R.
        target_r,
        /// Entry window, minutes.
        expiry_min,
        /// Time stop, minutes.
        time_stop_min,
    }
}

/// Plunge and reclaim: after an early plunge, a confirmed higher low and a VWAP reclaim lead back to the open.
#[derive(Debug, Clone)]
pub struct PlungeReclaimLong {
    /// Parameters.
    pub p: PlungeReclaimParams,
}

/// Invalidation code: a new low of day after the plan was created.
pub const NEW_LOW_OF_DAY: &str = "new_low_of_day";

impl Strategy for PlungeReclaimLong {
    fn id(&self) -> &'static str {
        "plunge_reclaim_long"
    }
    fn version(&self) -> u32 {
        1
    }
    fn buckets(&self) -> &'static [BucketId] {
        &[BucketId::LateMorning]
    }

    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal {
        let p = &self.p;
        let Some(bucket) = in_bucket(ctx, self.buckets()) else {
            return Proposal::Skip;
        };
        let i = &ctx.features.intraday;
        let plunge = ctx.per_sigma(ratio(i.day_low, i.session_open, i.session_open));

        let mut forming = Checks::new();
        forming.max("intraday.day_low_vs_open_sigma", plunge, -p.forming_plunge_sigma);
        forming.min("intraday.lod_age_min", i.lod_age_min, p.forming_lod_age_min);

        let mut setup = Checks::new();
        setup.min(
            "day_type.p_plunge_recover",
            ctx.p(PatternKind::PlungeRecover),
            p.min_p_plunge_recover,
        );
        setup.min("intraday.lod_age_min", i.lod_age_min, p.min_lod_age_min);
        setup.min("intraday.higher_lows", i.higher_lows, p.min_higher_lows);
        setup.between(
            "intraday.vwap_dist_atr",
            i.vwap_dist_atr,
            p.min_vwap_dist_atr,
            p.max_vwap_dist_atr,
        );
        setup.max(
            "intraday.vwap_cross_count",
            i.vwap_cross_count,
            p.max_vwap_cross_count,
        );

        decide(ctx, self.reference(), bucket, forming, setup, || {
            let atr = i.atr_5m.filter(|a| *a > 0.0)?;
            Some(Spec {
                thesis: PatternKind::PlungeRecover,
                entry: stop_limit_above(i.high_30m?, p.entry_limit_atr, atr),
                stop_raw: i.last_pivot_low? - p.stop_atr * atr,
                target: TargetRule::LevelOr {
                    level: i.session_open?,
                    min_r: p.min_target_r,
                    fallback_r: p.target_r,
                },
                expiry_min: p.expiry_min,
                time_stop_min: Some(p.time_stop_min),
                invalidation: NEW_LOW_OF_DAY,
            })
        })
    }

    fn invalidated(&self, ctx: &StrategyContext<'_>, plan: &TradePlan) -> Option<String> {
        let age = ctx.features.intraday.lod_age_min?;
        let since_plan = ctx.as_of.minutes_since(plan.created) as f64;
        (age < since_plan).then(|| NEW_LOW_OF_DAY.to_string())
    }
}
