//! Shared building blocks of the playbooks: condition checks with evidence, tick rounding, plan assembly.

use crate::context::{PlanDraft, Proposal, StrategyContext};
use artha_core::money::tick_micros;
use artha_core::prelude::*;

/// Tolerance, in micro-dollars, below which a price is treated as already on the tick.
const TICK_EPS_MICROS: f64 = 1e-3;

/// One tick at `px`, dollars (0.01 at or above $1, 0.0001 below).
pub fn tick(px: f64) -> f64 {
    tick_micros(px) as f64 / 1e6
}

/// `px` rounded up to its tick, dollars (an exact tick multiple stays put).
pub fn ceil_tick(px: f64) -> f64 {
    let t = tick_micros(px) as f64;
    ((px * 1e6 - TICK_EPS_MICROS) / t).ceil() * t / 1e6
}

/// `px` rounded down to its tick, dollars (an exact tick multiple stays put).
pub fn floor_tick(px: f64) -> f64 {
    let t = tick_micros(px) as f64;
    ((px * 1e6 + TICK_EPS_MICROS) / t).floor() * t / 1e6
}

/// `px` rounded to the nearest tick, dollars.
pub fn round_tick(px: f64) -> f64 {
    artha_core::money::round_to_tick(px)
}

/// A list of named conditions with the evidence behind each; fails on the first false or missing input
/// but records every condition.
#[derive(Debug, Default)]
pub(crate) struct Checks {
    pub(crate) evidence: Vec<Evidence>,
    pub(crate) ok: bool,
}

impl Checks {
    /// An empty, passing list.
    pub(crate) fn new() -> Self {
        Self {
            evidence: Vec::new(),
            ok: true,
        }
    }

    fn record(&mut self, key: &str, value: Option<f64>, pass: Option<bool>, rule: &str) {
        let status = match pass {
            Some(true) => "pass",
            Some(false) => "fail",
            None => "missing",
        };
        self.ok &= pass == Some(true);
        let e = Evidence::info(key, value).with_note(format!("{rule}: {status}"));
        self.evidence.push(e);
    }

    /// `value ≥ min`.
    pub(crate) fn min(&mut self, key: &str, value: Option<f64>, min: f64) {
        let v = artha_core::num::finite_opt(value);
        self.record(key, v, v.map(|x| x >= min), &format!(">= {min}"));
    }

    /// `value ≤ max`.
    pub(crate) fn max(&mut self, key: &str, value: Option<f64>, max: f64) {
        let v = artha_core::num::finite_opt(value);
        self.record(key, v, v.map(|x| x <= max), &format!("<= {max}"));
    }

    /// `value < max` (strict).
    pub(crate) fn below(&mut self, key: &str, value: Option<f64>, max: f64) {
        let v = artha_core::num::finite_opt(value);
        self.record(key, v, v.map(|x| x < max), &format!("< {max}"));
    }

    /// `value > min` (strict).
    pub(crate) fn above(&mut self, key: &str, value: Option<f64>, min: f64) {
        let v = artha_core::num::finite_opt(value);
        self.record(key, v, v.map(|x| x > min), &format!("> {min}"));
    }

    /// `lo ≤ value ≤ hi`.
    pub(crate) fn between(&mut self, key: &str, value: Option<f64>, lo: f64, hi: f64) {
        let v = artha_core::num::finite_opt(value);
        self.record(
            key,
            v,
            v.map(|x| (lo..=hi).contains(&x)),
            &format!("in [{lo}, {hi}]"),
        );
    }

    /// Appends another list's evidence and result.
    pub(crate) fn extend(&mut self, other: Checks) {
        self.ok &= other.ok;
        self.evidence.extend(other.evidence);
    }
}

/// `a − b` when both exist.
pub(crate) fn diff(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    Some(a? - b?)
}

/// `(a − b) / d` when all exist and `d > 0`.
pub(crate) fn ratio(a: Option<f64>, b: Option<f64>, d: Option<f64>) -> Option<f64> {
    let d = d.filter(|d| *d > 0.0)?;
    Some((a? - b?) / d)
}

/// How a playbook sets its target from the rounded entry and R.
#[derive(Debug, Clone, Copy)]
pub(crate) enum TargetRule {
    /// `entry + k·R`.
    R(f64),
    /// `level` when it gives at least `min_r`·R, else `entry + fallback_r·R`.
    LevelOr { level: f64, min_r: f64, fallback_r: f64 },
    /// A fixed level (the reward-to-risk rule of docs/08 §3 judges it).
    Level(f64),
}

impl TargetRule {
    /// The raw target price, dollars, for entry `e` and risk `r` per share.
    fn price(self, e: f64, r: f64) -> f64 {
        match self {
            Self::R(k) => e + k * r,
            Self::LevelOr {
                level,
                min_r,
                fallback_r,
            } => {
                if level - e >= min_r * r {
                    level
                } else {
                    e + fallback_r * r
                }
            }
            Self::Level(level) => level,
        }
    }
}

/// The prices and times of a plan before rounding checks; turned into a `Proposal` by [`assemble`].
pub(crate) struct Spec {
    /// Thesis.
    pub(crate) thesis: PatternKind,
    /// Entry, already tick-rounded.
    pub(crate) entry: EntrySpec,
    /// Stop before rounding, dollars.
    pub(crate) stop_raw: f64,
    /// Target rule.
    pub(crate) target: TargetRule,
    /// Entry window, minutes.
    pub(crate) expiry_min: f64,
    /// Time stop, minutes from creation; `None` means `flat_by`.
    pub(crate) time_stop_min: Option<f64>,
    /// Invalidation code.
    pub(crate) invalidation: &'static str,
}

/// Rounds a plan to the tick (stop and target down for a long), checks `stop < entry < target`, sets
/// the times (`expiry < time_stop ≤ flat_by`) and the cost estimate, and returns the proposal.
///
/// A plan whose prices do not order correctly after rounding abstains with `NoSetup`; one with no time
/// left before `flat_by` skips.
pub(crate) fn assemble(
    ctx: &StrategyContext<'_>,
    strategy: StrategyRef,
    bucket: BucketId,
    spec: &Spec,
    mut checks: Checks,
) -> Proposal {
    let draft_entry = match spec.entry {
        EntrySpec::Market => ctx.features.intraday.last.unwrap_or(f64::NAN),
        EntrySpec::Limit { px } => px,
        EntrySpec::StopLimit { trigger, .. } => trigger,
    };
    let stop = floor_tick(spec.stop_raw);
    // R in whole micro-dollars: both prices are on the tick, so this only removes float noise.
    let r = ((draft_entry - stop) * 1e6).round() / 1e6;
    let target = if r.is_finite() && r > 0.0 {
        floor_tick(spec.target.price(draft_entry, r))
    } else {
        f64::NAN
    };
    let valid = [draft_entry, stop, target]
        .iter()
        .all(|x| x.is_finite() && *x > 0.0)
        && stop < draft_entry
        && draft_entry < target;
    checks.evidence.push(Evidence::info(
        "plan.entry_px",
        artha_core::num::finite(draft_entry),
    ));
    checks
        .evidence
        .push(Evidence::info("plan.stop_px", artha_core::num::finite(stop)));
    checks
        .evidence
        .push(Evidence::info("plan.target_px", artha_core::num::finite(target)));
    if !valid {
        let e = Evidence::info("plan.prices_ordered", Some(0.0)).with_note("stop < entry < target: fail");
        checks.evidence.push(e);
        return Proposal::Abstain(AbstainCode::NoSetup, checks.evidence);
    }

    let time_stop = match spec.time_stop_min {
        Some(m) => ctx.as_of.plus_minutes(m.round() as i64).min(ctx.flat_by),
        None => ctx.flat_by,
    };
    let expiry = ctx
        .as_of
        .plus_minutes(spec.expiry_min.round() as i64)
        .min(time_stop.plus_minutes(-1));
    if expiry <= ctx.as_of {
        return Proposal::Skip;
    }

    let fs = ctx.features;
    let cost = estimate_round_trip(
        draft_entry,
        fs.intraday.spread_bps.unwrap_or(0.0),
        ctx.inference.vol.sigma_day,
        fs.daily.adv20.unwrap_or(0.0),
        ctx.qty_hint,
        ctx.cost,
    );
    Proposal::Plan(PlanDraft {
        symbol: ctx.symbol.id,
        created: ctx.as_of,
        strategy,
        bucket,
        side: Side::Long,
        thesis: spec.thesis,
        entry: spec.entry,
        ref_px: fs.intraday.last.unwrap_or(draft_entry),
        stop_px: stop,
        targets: vec![Target {
            px: target,
            frac: 1.0,
        }],
        expiry,
        time_stop,
        r_per_share: r,
        est_cost_per_share: cost,
        invalidation: vec![spec.invalidation.to_string()],
        evidence: checks.evidence,
    })
}

/// A stop-limit entry: trigger one tick above `level`, rounded up; limit `limit_atr · ATR` above, rounded up.
pub(crate) fn stop_limit_above(level: f64, limit_atr: f64, atr: f64) -> EntrySpec {
    let trigger = ceil_tick(level + tick(level));
    EntrySpec::StopLimit {
        trigger,
        limit: ceil_tick(trigger + limit_atr * atr),
    }
}

/// The standard flow: skip unless forming; abstain `NoSetup` unless the setup holds; otherwise assemble.
pub(crate) fn decide(
    ctx: &StrategyContext<'_>,
    strategy: StrategyRef,
    bucket: BucketId,
    forming: Checks,
    setup: Checks,
    spec: impl FnOnce() -> Option<Spec>,
) -> Proposal {
    if !forming.ok {
        return Proposal::Skip;
    }
    let mut all = forming;
    all.extend(setup);
    if !all.ok {
        return Proposal::Abstain(AbstainCode::NoSetup, all.evidence);
    }
    match spec() {
        Some(s) => assemble(ctx, strategy, bucket, &s, all),
        None => Proposal::Abstain(AbstainCode::NoSetup, all.evidence),
    }
}

/// The context's bucket when it is one of `buckets`.
pub(crate) fn in_bucket(ctx: &StrategyContext<'_>, buckets: &[BucketId]) -> Option<BucketId> {
    ctx.bucket.filter(|b| buckets.contains(b))
}

/// Two consecutive 5-minute closes below VWAP, read without state: the previous close is
/// `last · e^(−ret_5m)` and the previous VWAP is `vwap · (1 − 5 · vwap_slope / 1e4)` (slope in bp/min).
/// `false` when an input is missing.
pub(crate) fn closed_below_vwap_twice(fs: &FeatureSet) -> bool {
    let i = &fs.intraday;
    let (Some(last), Some(vwap), Some(r5)) = (i.last, i.vwap, i.ret_5m) else {
        return false;
    };
    let prev_close = last * (-r5).exp();
    let prev_vwap = vwap * (1.0 - 5.0 * i.vwap_slope.unwrap_or(0.0) / 1e4);
    last < vwap && prev_close < prev_vwap
}
