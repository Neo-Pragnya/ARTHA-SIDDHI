//! Calibration of stated `P(target)` against shadow resolutions (docs/07 §7.3, docs/11 §3).

use crate::stats::{clip_p, wilson};
use artha_core::eval::{CalibrationReport, ReliabilityBin, StatusCount, StrategyBrier};
use artha_core::inference::CalibrationStatus;
use artha_core::plan::{AbstainCode, TradePlan};
use artha_core::trade::{PlanResolution, ShadowOutcome};
use std::collections::BTreeMap;

/// Number of equal-width bins of the reliability table.
pub const RELIABILITY_BINS: usize = 10;

/// One scored case: stated probability and outcome.
#[derive(Debug, Clone, Copy)]
struct Case {
    p: f64,
    y: bool,
}

/// Brier score, base-rate Brier score and base rate of a set of cases (zeros when empty).
fn brier(cases: &[Case]) -> (f64, f64, f64) {
    if cases.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let n = cases.len() as f64;
    let base = cases.iter().filter(|c| c.y).count() as f64 / n;
    let b = cases
        .iter()
        .map(|c| (c.p - f64::from(u8::from(c.y))).powi(2))
        .sum::<f64>()
        / n;
    (b, base * (1.0 - base), base)
}

/// Mean binary log loss of probability `p(case)` with `p` clipped to `[1e-6, 1 − 1e-6]`.
fn log_loss(cases: &[Case], p: impl Fn(&Case) -> f64) -> f64 {
    if cases.is_empty() {
        return 0.0;
    }
    let s: f64 = cases
        .iter()
        .map(|c| {
            let q = clip_p(p(c));
            if c.y { -q.ln() } else { -(1.0 - q).ln() }
        })
        .sum();
    s / cases.len() as f64
}

/// Reliability bins (non-empty only) and the expected calibration error.
fn reliability(cases: &[Case]) -> (Vec<ReliabilityBin>, f64) {
    let mut acc = [(0u32, 0u32, 0.0f64); RELIABILITY_BINS];
    for c in cases {
        let b = ((c.p * RELIABILITY_BINS as f64).floor().max(0.0) as usize).min(RELIABILITY_BINS - 1);
        acc[b].0 += 1;
        acc[b].1 += u32::from(c.y);
        acc[b].2 += c.p;
    }
    let n = cases.len() as f64;
    let mut ece = 0.0;
    let mut bins = Vec::new();
    for (i, &(m, x, sum_p)) in acc.iter().enumerate() {
        if m == 0 {
            continue;
        }
        let stated = sum_p / f64::from(m);
        let observed = f64::from(x) / f64::from(m);
        ece += f64::from(m) / n * (stated - observed).abs();
        bins.push(ReliabilityBin {
            lo: i as f64 / RELIABILITY_BINS as f64,
            hi: (i + 1) as f64 / RELIABILITY_BINS as f64,
            n: m,
            mean_stated: stated,
            observed,
            ci: wilson(x, m),
        });
    }
    (bins, ece)
}

/// Calibration report of the stated `p_target.p` of every entered plan, real or shadow, against its shadow
/// outcome (1 for `Target`, else 0); `from_burn_in` and `from_shadow` say how many cases came from burn-in shadow
/// plans and from shadow plans of the reported sessions (the rest came from real plans). Plans that never entered are not scored. Bins are listed only when non-empty;
/// status counts list all three statuses in enum order. All scores are 0 for an empty set, and the skill
/// is 0 when the base-rate Brier score is 0.
pub fn calibration(resolutions: &[(TradePlan, PlanResolution)]) -> CalibrationReport {
    let mut cases = Vec::new();
    let mut by_strategy: BTreeMap<&str, Vec<Case>> = BTreeMap::new();
    let mut status: BTreeMap<CalibrationStatus, u32> = [
        CalibrationStatus::Uncalibrated,
        CalibrationStatus::Shrunk,
        CalibrationStatus::Calibrated,
    ]
    .into_iter()
    .map(|s| (s, 0))
    .collect();
    let (mut from_shadow, mut from_burn_in) = (0u32, 0u32);
    for (plan, res) in resolutions {
        if res.outcome == ShadowOutcome::NotEntered || !plan.outcome.p_target.p.is_finite() {
            continue;
        }
        match plan.shadow_reason {
            Some(AbstainCode::BurnIn) => from_burn_in += 1,
            Some(_) => from_shadow += 1,
            None => {}
        }
        let c = Case {
            p: plan.outcome.p_target.p.clamp(0.0, 1.0),
            y: res.outcome == ShadowOutcome::Target,
        };
        cases.push(c);
        by_strategy.entry(plan.strategy.id.as_str()).or_default().push(c);
        *status.entry(plan.outcome.p_target.status).or_insert(0) += 1;
    }
    let (b, b0, base) = brier(&cases);
    let (bins, ece) = reliability(&cases);
    CalibrationReport {
        n: cases.len() as u32,
        base_rate: base,
        brier: b,
        brier_baseline: b0,
        brier_skill: if b0 > 0.0 { 1.0 - b / b0 } else { 0.0 },
        log_loss: log_loss(&cases, |c| c.p),
        log_loss_baseline: log_loss(&cases, |_| base),
        ece,
        bins,
        by_strategy: by_strategy
            .iter()
            .map(|(id, cs)| {
                let (b, b0, _) = brier(cs);
                StrategyBrier {
                    id: (*id).to_owned(),
                    n: cs.len() as u32,
                    brier: b,
                    brier_baseline: b0,
                }
            })
            .collect(),
        status_counts: status
            .into_iter()
            .map(|(status, count)| StatusCount { status, count })
            .collect(),
        from_shadow,
        from_burn_in,
    }
}
