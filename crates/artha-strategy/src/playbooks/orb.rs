//! `orb_long` — opening-range breakout in the Open bucket (docs/08 §4.1). A research hypothesis.
//!
//! Parameters (`config/strategies.toml`): `active_from_min`, `active_to_min` (minutes of session),
//! `forming_below_or_atr`, `forming_min_rvol`, `min_rvol`, `min_p_trend_up`, `max_p_spike_fade`,
//! `max_gap_sigma`, `entry_limit_atr`, `stop_min_atr`, `stop_max_atr`, `target_r`, `expiry_min`,
//! `time_stop_min`.

use crate::build::{Checks, Spec, TargetRule, decide, diff, in_bucket, stop_limit_above};
use crate::context::{Proposal, Strategy, StrategyContext};
use crate::params::params;
use artha_core::prelude::*;

params! {
    /// Thresholds of `orb_long`.
    OrbParams {
        /// First minute of session at which the playbook proposes (15 = 09:45 ET).
        active_from_min,
        /// Last minute of session at which it proposes (55 = 10:25 ET).
        active_to_min,
        /// Forming: `last ≥ or_high − k·ATR`.
        forming_below_or_atr,
        /// Forming: minimum `rvol_tod`.
        forming_min_rvol,
        /// Setup: minimum `rvol_tod`.
        min_rvol,
        /// Setup: minimum `p(TrendUp)`.
        min_p_trend_up,
        /// Setup: maximum `p(SpikeFade)`.
        max_p_spike_fade,
        /// Setup: maximum `gap_pct / sigma_day`.
        max_gap_sigma,
        /// Entry limit above the trigger, in ATR.
        entry_limit_atr,
        /// Smallest stop distance, in ATR.
        stop_min_atr,
        /// Largest stop distance, in ATR.
        stop_max_atr,
        /// Target in R.
        target_r,
        /// Entry window, minutes.
        expiry_min,
        /// Time stop, minutes.
        time_stop_min,
    }
}

/// Opening-range breakout: a break of the first 15 minutes' high on high relative volume.
#[derive(Debug, Clone)]
pub struct OrbLong {
    /// Parameters.
    pub p: OrbParams,
}

/// Invalidation code: a 5-minute close below the opening-range midpoint.
pub const CLOSE_BELOW_OR_MID: &str = "close_below_or_mid";

impl Strategy for OrbLong {
    fn id(&self) -> &'static str {
        "orb_long"
    }
    fn version(&self) -> u32 {
        1
    }
    fn buckets(&self) -> &'static [BucketId] {
        &[BucketId::Open]
    }

    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal {
        let p = &self.p;
        let Some(bucket) = in_bucket(ctx, self.buckets()) else {
            return Proposal::Skip;
        };
        let m = f64::from(ctx.minute_of_session);
        if m < p.active_from_min || m > p.active_to_min {
            return Proposal::Skip;
        }
        let i = &ctx.features.intraday;
        let atr = i.atr_5m.filter(|a| *a > 0.0);

        let mut forming = Checks::new();
        let gap_to_or = diff(i.last, i.or_high).zip(atr).map(|(d, a)| d / a);
        forming.min("intraday.last_vs_or_high_atr", gap_to_or, -p.forming_below_or_atr);
        forming.min("intraday.rvol_tod", i.rvol_tod, p.forming_min_rvol);

        let mut setup = Checks::new();
        setup.min("intraday.rvol_tod", i.rvol_tod, p.min_rvol);
        setup.above("intraday.last_minus_vwap", diff(i.last, i.vwap), 0.0);
        setup.min(
            "day_type.p_trend_up",
            ctx.p(PatternKind::TrendUp),
            p.min_p_trend_up,
        );
        setup.max(
            "day_type.p_spike_fade",
            ctx.p(PatternKind::SpikeFade),
            p.max_p_spike_fade,
        );
        setup.max("intraday.gap_sigma", ctx.per_sigma(i.gap_pct), p.max_gap_sigma);

        decide(ctx, self.reference(), bucket, forming, setup, || {
            let (or_high, or_low, atr) = (i.or_high?, i.or_low?, atr?);
            let entry = stop_limit_above(or_high, p.entry_limit_atr, atr);
            let EntrySpec::StopLimit { trigger, .. } = entry else {
                return None;
            };
            let mid = f64::midpoint(or_high, or_low);
            let dist = (trigger - mid).clamp(p.stop_min_atr * atr, p.stop_max_atr * atr);
            Some(Spec {
                thesis: PatternKind::TrendUp,
                entry,
                stop_raw: trigger - dist,
                target: TargetRule::R(p.target_r),
                expiry_min: p.expiry_min,
                time_stop_min: Some(p.time_stop_min),
                invalidation: CLOSE_BELOW_OR_MID,
            })
        })
    }

    fn invalidated(&self, ctx: &StrategyContext<'_>, _plan: &TradePlan) -> Option<String> {
        let i = &ctx.features.intraday;
        let mid = f64::midpoint(i.or_high?, i.or_low?);
        (i.last? < mid).then(|| CLOSE_BELOW_OR_MID.to_string())
    }
}
