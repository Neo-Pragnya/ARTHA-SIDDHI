//! Table-driven cases for every row of docs/08 §3.

use super::*;
use crate::{PlanDraft, Proposal, Verdict, cap_per_scan, common_rules};

fn draft(f: &Fixture) -> PlanDraft {
    match strategy("orb_long").propose(&f.ctx()) {
        Proposal::Plan(d) => d,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn code(v: &Verdict) -> Option<AbstainCode> {
    match v {
        Verdict::Abstain(c, _) => Some(*c),
        _ => None,
    }
}

fn run(f: &Fixture, d: &PlanDraft, out: &OutcomeEstimate) -> Verdict {
    common_rules(&StrategiesConfig::default(), &f.ctx(), d, out)
}

#[test]
fn row_1_candidate_and_inference() {
    let base = orb();
    let d = draft(&base);
    let out = samples::outcome();
    for (rej, want) in [
        (RejectCode::NotWarm, Some(AbstainCode::NotWarm)),
        (RejectCode::StaleData, Some(AbstainCode::StaleData)),
        (RejectCode::Halted, Some(AbstainCode::Halted)),
    ] {
        let mut f = base.clone();
        f.candidate.eligible = false;
        f.candidate.rejections = vec![RejectCode::PriceBelowMin, rej];
        assert_eq!(code(&run(&f, &d, &out)), want, "{rej:?}");
    }
    let mut f = base.clone();
    f.candidate.eligible = false;
    f.candidate.rejections = vec![RejectCode::SpreadWide];
    assert_eq!(
        run(&f, &d, &out),
        Verdict::Skip,
        "not a candidate for other reasons"
    );
    for c in [
        AbstainCode::NotWarm,
        AbstainCode::StaleData,
        AbstainCode::Halted,
        AbstainCode::LowConfidence,
    ] {
        let mut f = base.clone();
        f.inference.abstain = Some(c);
        assert_eq!(code(&run(&f, &d, &out)), Some(c));
    }
}

#[test]
fn data_rejection_names_the_first_data_reason() {
    let mut c = samples::candidate();
    assert_eq!(
        crate::data_rejection(&c),
        None,
        "an eligible candidate has no row-1 abstention"
    );
    c.eligible = false;
    c.rejections = vec![RejectCode::SpreadWide];
    assert_eq!(crate::data_rejection(&c), None, "a non-data rejection is a skip");
    c.rejections = vec![RejectCode::Halted, RejectCode::StaleData, RejectCode::NotWarm];
    let (code, ev) = crate::data_rejection(&c).unwrap();
    assert_eq!(
        code,
        AbstainCode::NotWarm,
        "NotWarm, StaleData, Halted in that order"
    );
    assert_eq!(ev[0].key, "candidate.eligible");
}

#[test]
fn row_2_regime() {
    let base = orb();
    let d = draft(&base);
    let out = samples::outcome();
    let mut f = base.clone();
    f.inference.regime.probs = [0.2, 0.2, 0.1, 0.5];
    assert_eq!(code(&run(&f, &d, &out)), Some(AbstainCode::RegimeBlocked));
    f.inference.regime.probs = [0.21, 0.2, 0.1, 0.49];
    assert_eq!(run(&f, &d, &out), Verdict::Pass);
    f.inference.regime.probs = [0.0, 0.0, 0.1, 0.9];
    f.inference.regime.warm = false;
    assert_eq!(
        run(&f, &d, &out),
        Verdict::Pass,
        "a cold regime model does not block"
    );
}

#[test]
fn row_3_position_or_live_plan() {
    let base = orb();
    let d = draft(&base);
    let out = samples::outcome();
    let mut f = base.clone();
    f.has_position = true;
    assert_eq!(run(&f, &d, &out), Verdict::Skip);
    let mut f = base.clone();
    f.has_live_plan = true;
    assert_eq!(run(&f, &d, &out), Verdict::Skip);
}

#[test]
fn row_4_cooldown_after_stop_out() {
    let base = orb();
    let d = draft(&base);
    let out = samples::outcome();
    let mut f = base.clone();
    f.last_stop_out = Some(f.as_of().plus_minutes(-29));
    assert_eq!(run(&f, &d, &out), Verdict::Skip);
    f.last_stop_out = Some(f.as_of().plus_minutes(-30));
    assert_eq!(run(&f, &d, &out), Verdict::Pass);
}

#[test]
fn row_5_stop_distance() {
    let f = orb();
    let out = samples::outcome();
    let mut d = draft(&f); // atr 0.5, entry 50.01
    for (r, ok) in [(0.19, false), (0.2, true), (1.5, true), (1.51, false)] {
        d.r_per_share = r;
        d.stop_px = 50.01 - r;
        d.targets[0].px = 50.01 + 2.0 * r;
        assert_eq!(code(&run(&f, &d, &out)).is_none(), ok, "r = {r}");
    }
    let mut wide = orb();
    wide.features.intraday.spread_bps = Some(40.0); // 0.20 per share → r must be ≥ 0.60
    let d = draft(&wide);
    assert_eq!(code(&run(&wide, &d, &out)), Some(AbstainCode::NoSetup));
    let mut no_atr = orb();
    let d = draft(&no_atr);
    no_atr.features.intraday.atr_5m = None;
    assert_eq!(code(&run(&no_atr, &d, &out)), Some(AbstainCode::NoSetup));
}

#[test]
fn row_6_reward_to_risk() {
    let f = orb();
    let out = samples::outcome();
    let mut d = draft(&f); // entry 50.01, r 0.51
    d.targets[0].px = 50.01 + 1.19 * 0.51;
    assert_eq!(code(&run(&f, &d, &out)), Some(AbstainCode::NoSetup));
    d.targets[0].px = 50.01 + 1.21 * 0.51;
    assert_eq!(run(&f, &d, &out), Verdict::Pass);
}

#[test]
fn row_7_edge_after_costs() {
    let f = orb();
    let d = draft(&f);
    let mut out = samples::outcome();
    out.exp_r_net_lo = 0.05;
    assert_eq!(run(&f, &d, &out), Verdict::Pass);
    out.exp_r_net_lo = 0.04;
    out.exp_r_gross = 0.06;
    assert_eq!(code(&run(&f, &d, &out)), Some(AbstainCode::CostsExceedEdge));
    out.exp_r_gross = 0.04;
    assert_eq!(code(&run(&f, &d, &out)), Some(AbstainCode::NegativeEdge));
}

#[test]
fn row_8_cap_per_scan_keeps_the_best_and_breaks_ties_by_position() {
    let cfg = StrategiesConfig {
        max_plans_per_scan: 3,
        ..StrategiesConfig::default()
    };
    let keep = cap_per_scan(&cfg, &[0.1, 0.3, f64::NAN, 0.2, 0.2, 0.05]);
    assert_eq!(keep, vec![false, true, false, true, true, false]);
    let all = cap_per_scan(&StrategiesConfig::default(), &[0.1, 0.2]);
    assert_eq!(all, vec![true, true]);
    assert_eq!(cap_per_scan(&cfg, &[]), [] as [bool; 0]);
}

#[test]
fn rows_apply_in_table_order() {
    let mut f = orb();
    let d = draft(&f);
    let mut out = samples::outcome();
    out.exp_r_net_lo = -1.0;
    f.inference.regime.probs = [0.0, 0.0, 0.0, 1.0];
    f.has_position = true;
    assert_eq!(
        code(&run(&f, &d, &out)),
        Some(AbstainCode::RegimeBlocked),
        "row 2 before rows 3 and 7"
    );
}
