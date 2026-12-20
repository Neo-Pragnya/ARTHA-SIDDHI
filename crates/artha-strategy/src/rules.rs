//! The common rules of docs/08 §3, applied by the kernel to every plan a strategy proposes.

use crate::context::{PlanDraft, StrategyContext};
use artha_core::prelude::*;

/// The verdict of the common rules on one proposed plan.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// Every rule passed: emit `PlanProposed`.
    Pass,
    /// A rule failed: emit `Abstained` with this code and evidence.
    Abstain(AbstainCode, Vec<Evidence>),
    /// Not applicable (held, live plan, cool-down, not a candidate): record nothing.
    Skip,
}

fn abstain(code: AbstainCode, key: &str, value: f64, note: String) -> Verdict {
    Verdict::Abstain(
        code,
        vec![Evidence::info(key, artha_core::num::finite(value)).with_note(note)],
    )
}

/// Row 1 of docs/08 §3 for an ineligible candidate: `NotWarm`, `StaleData` or `Halted` (first in that
/// order) when one of them is among its rejections, with the evidence `candidate.eligible`; `None`
/// when it was rejected for another reason (the screener has already recorded why).
pub fn data_rejection(cand: &ScreenerCandidate) -> Option<(AbstainCode, Vec<Evidence>)> {
    if cand.eligible {
        return None;
    }
    let data = [
        (RejectCode::NotWarm, AbstainCode::NotWarm),
        (RejectCode::StaleData, AbstainCode::StaleData),
        (RejectCode::Halted, AbstainCode::Halted),
    ];
    data.iter()
        .find(|(r, _)| cand.rejections.contains(r))
        .map(|(r, a)| {
            (
                *a,
                vec![Evidence::info("candidate.eligible", Some(0.0)).with_note(format!("rejected: {r:?}"))],
            )
        })
}

/// Rows 1–4 of docs/08 §3, which need no plan: data and inference, regime, position or live plan,
/// cool-down. The kernel may run these before asking for an outcome estimate.
///
/// Row 1: an ineligible candidate abstains with `NotWarm`, `StaleData` or `Halted` when one of those is
/// among its rejections (first in that order) and skips otherwise (the screener has already recorded
/// why); an inference abstention is passed through with its own code.
pub fn pre_checks(cfg: &StrategiesConfig, ctx: &StrategyContext<'_>) -> Verdict {
    let cand = ctx.candidate;
    if !cand.eligible {
        return data_rejection(cand).map_or(Verdict::Skip, |(c, e)| Verdict::Abstain(c, e));
    }
    if let Some(code) = ctx.inference.abstain {
        return abstain(
            code,
            "inference.abstain",
            1.0,
            format!("inference abstained: {code:?}"),
        );
    }
    let regime = &ctx.inference.regime;
    let p_stress = regime.probs[3];
    if regime.warm && p_stress >= cfg.stress_block {
        return abstain(
            AbstainCode::RegimeBlocked,
            "regime.p_stress",
            p_stress,
            format!("< {}: fail", cfg.stress_block),
        );
    }
    if ctx.has_position || ctx.has_live_plan {
        return Verdict::Skip;
    }
    if let Some(t) = ctx.last_stop_out
        && ctx.as_of.minutes_since(t) < i64::from(cfg.cooldown_after_stop_min)
    {
        return Verdict::Skip;
    }
    Verdict::Pass
}

/// Rows 5–6 of docs/08 §3, which need the plan: a sane stop distance and the reward to risk.
///
/// Stop: `0.4·atr_5m ≤ r_per_share ≤ 3·atr_5m` and `r_per_share ≥ 3 × spread` (spread in dollars per
/// share from `spread_bps` at `ref_px`). Reward to risk: `(target₁ − entry) / r_per_share ≥ min_rr`.
/// A missing ATR or spread fails the rule (`NoSetup`).
pub fn plan_checks(cfg: &StrategiesConfig, ctx: &StrategyContext<'_>, draft: &PlanDraft) -> Verdict {
    let r = draft.r_per_share;
    let i = &ctx.features.intraday;
    let Some(atr) = i.atr_5m.filter(|a| *a > 0.0) else {
        return abstain(
            AbstainCode::NoSetup,
            "intraday.atr_5m",
            f64::NAN,
            "missing".into(),
        );
    };
    let r_atr = r / atr;
    if !(0.4..=3.0).contains(&r_atr) {
        return abstain(
            AbstainCode::NoSetup,
            "plan.r_atr",
            r_atr,
            "in [0.4, 3]: fail".into(),
        );
    }
    let Some(spread) = i.spread_bps.map(|b| draft.ref_px * b / 1e4) else {
        return abstain(
            AbstainCode::NoSetup,
            "intraday.spread_bps",
            f64::NAN,
            "missing".into(),
        );
    };
    if r < 3.0 * spread {
        return abstain(
            AbstainCode::NoSetup,
            "plan.r_spread",
            r / spread,
            ">= 3: fail".into(),
        );
    }
    let Some(target) = draft.targets.first() else {
        return abstain(AbstainCode::NoSetup, "plan.targets", 0.0, "no target".into());
    };
    let rr = (target.px - draft.entry_px()) / r;
    // NaN fails too.
    if rr.is_nan() || rr < cfg.min_rr {
        return abstain(
            AbstainCode::NoSetup,
            "plan.reward_risk",
            rr,
            format!(">= {}: fail", cfg.min_rr),
        );
    }
    Verdict::Pass
}

/// Row 7 of docs/08 §3: `exp_r_net_lo ≥ min_edge_r`; otherwise `CostsExceedEdge` when the gross
/// edge would have passed, else `NegativeEdge`.
pub fn edge_check(cfg: &StrategiesConfig, outcome: &OutcomeEstimate) -> Verdict {
    if outcome.exp_r_net_lo >= cfg.min_edge_r {
        return Verdict::Pass;
    }
    let code = if outcome.exp_r_gross >= cfg.min_edge_r {
        AbstainCode::CostsExceedEdge
    } else {
        AbstainCode::NegativeEdge
    };
    Verdict::Abstain(
        code,
        vec![
            Evidence::info(
                "outcome.exp_r_net_lo",
                artha_core::num::finite(outcome.exp_r_net_lo),
            )
            .with_note(format!(">= {}: fail", cfg.min_edge_r)),
            Evidence::info(
                "outcome.exp_r_gross",
                artha_core::num::finite(outcome.exp_r_gross),
            ),
        ],
    )
}

/// Rows 1–7 of docs/08 §3 in table order, for one plan once the outcome estimate is known.
/// Row 8 (the per-scan cap) is [`cap_per_scan`], applied over all plans that pass.
pub fn common_rules(
    cfg: &StrategiesConfig,
    ctx: &StrategyContext<'_>,
    draft: &PlanDraft,
    outcome: &OutcomeEstimate,
) -> Verdict {
    match pre_checks(cfg, ctx) {
        Verdict::Pass => {}
        v => return v,
    }
    match plan_checks(cfg, ctx, draft) {
        Verdict::Pass => {}
        v => return v,
    }
    edge_check(cfg, outcome)
}

/// Row 8 of docs/08 §3: which of this scan's passing plans are kept — at most `max_plans_per_scan`,
/// best `exp_r_net_lo` first, ties by input position. Returns one flag per input; the rest abstain with
/// `LowConfidence`. Non-finite values rank last.
pub fn cap_per_scan(cfg: &StrategiesConfig, exp_r_net_lo: &[f64]) -> Vec<bool> {
    let mut order: Vec<usize> = (0..exp_r_net_lo.len()).collect();
    let key = |i: usize| artha_core::num::finite(exp_r_net_lo[i]).unwrap_or(f64::NEG_INFINITY);
    order.sort_by(|&a, &b| key(b).total_cmp(&key(a)).then(a.cmp(&b)));
    let mut keep = vec![false; exp_r_net_lo.len()];
    for &i in order.iter().take(cfg.max_plans_per_scan as usize) {
        keep[i] = true;
    }
    keep
}
