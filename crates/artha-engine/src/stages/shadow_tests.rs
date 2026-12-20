//! Unit tests of the shadow-plan limits on a kernel opened on its first session.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::ShadowCand;
use crate::drivers::backtest::market_for;
use crate::kernel::Kernel;
use artha_core::events::{InputEvent, OutputBody, OutputEvent};
use artha_core::ids::{PlanId, SymbolId};
use artha_core::market::{Bar, Quote};
use artha_core::plan::{AbstainCode, EntrySpec, PlanStatus, StrategyRef, Target};
use artha_core::samples;
use artha_core::time::Session;
use artha_core::time::Ts;
use artha_market::MarketProvider;
use artha_strategy::PlanDraft;

/// A kernel stepped through the first `SessionOpen` of a small run; returns it and the open time.
fn opened() -> (Kernel, Ts) {
    let mut cfg = samples::run_config();
    cfg.market.universe_size = 6;
    cfg.sessions = 1;
    cfg.burn_in_sessions = 0;
    let cfg = cfg.with_hash().unwrap();
    let mut m = market_for(&cfg).unwrap();
    let mut k = Kernel::new(cfg, m.universe().clone(), m.warmup()).unwrap();
    let s = m.next_session().unwrap();
    let mut out = Vec::new();
    for ev in &s.events {
        k.step(ev, &mut out);
        if let InputEvent::SessionOpen { ts, .. } = ev {
            return (k, *ts);
        }
    }
    unreachable!("no session open")
}

fn draft(sym: u32, strategy: &str, ts: Ts) -> PlanDraft {
    PlanDraft {
        symbol: SymbolId(sym),
        created: ts,
        strategy: StrategyRef {
            id: strategy.into(),
            version: 1,
        },
        bucket: artha_core::time::BucketId::Open,
        side: artha_core::plan::Side::Long,
        thesis: artha_core::inference::PatternKind::TrendUp,
        entry: EntrySpec::Market,
        ref_px: 10.0,
        stop_px: 9.8,
        targets: vec![Target { px: 10.5, frac: 1.0 }],
        expiry: ts.plus_minutes(20),
        time_stop: ts.plus_minutes(60),
        r_per_share: 0.2,
        est_cost_per_share: 0.01,
        invalidation: vec![],
        evidence: vec![],
    }
}

fn cand(sym: u32, strategy: &str, ts: Ts, p_raw: f64, pos: usize) -> ShadowCand {
    let mut o = samples::outcome();
    o.p_target.raw = p_raw;
    ShadowCand::new(draft(sym, strategy, ts), o, pos, AbstainCode::NegativeEdge)
}

fn chosen_symbols(k: &Kernel, chosen: &[(usize, PlanId)], cands: &[ShadowCand]) -> Vec<u32> {
    let _ = k;
    chosen.iter().map(|(i, _)| cands[*i].draft.symbol.0).collect()
}

#[test]
fn highest_p_raw_first_ties_by_position_and_the_per_scan_cap() {
    let (mut k, ts) = opened();
    k.inputs.cfg.strategies.max_shadow_per_scan = 2;
    let cands = vec![
        cand(1, "orb_long", ts, 0.30, 1),
        cand(2, "orb_long", ts, 0.50, 2),
        cand(3, "orb_long", ts, 0.30, 0),
        cand(4, "orb_long", ts, 0.10, 3),
    ];
    let chosen = k.choose_shadow(ts, &cands, &[], false);
    assert_eq!(chosen_symbols(&k, &chosen, &cands), vec![2, 3]);
    let ids: Vec<u64> = chosen.iter().map(|c| c.1.0).collect();
    assert_eq!(ids, vec![1, 2], "ids follow the selection order");
    // Burn-in ignores the per-scan cap.
    let all = k.choose_shadow(ts, &cands, &[], true);
    assert_eq!(all.len(), 4);
}

#[test]
fn one_case_per_strategy_and_symbol_and_the_live_cap() {
    let (mut k, ts) = opened();
    let cands = vec![
        cand(1, "orb_long", ts, 0.4, 0),
        cand(1, "vwap_pullback_long", ts, 0.3, 1),
    ];
    let chosen = k.choose_shadow(ts, &cands, &[("orb_long".into(), SymbolId(1))], false);
    assert_eq!(
        chosen.len(),
        1,
        "a new real plan of the same key blocks the shadow plan"
    );
    let mut out = Vec::new();
    k.add_shadow_plans(ts, cands, &chosen, &mut out);
    assert_eq!(k.live_shadow(), 1);
    let again = vec![
        cand(1, "vwap_pullback_long", ts, 0.9, 0),
        cand(2, "orb_long", ts, 0.1, 1),
    ];
    let chosen = k.choose_shadow(ts, &again, &[], false);
    assert_eq!(
        chosen_symbols(&k, &chosen, &again),
        vec![2],
        "a live shadow plan blocks its key"
    );
    k.inputs.cfg.strategies.max_live_shadow = 1;
    assert_eq!(k.choose_shadow(ts, &again, &[], false), vec![], "the live cap");
}

#[test]
fn cool_down_after_a_shadow_resolution() {
    let (mut k, ts) = opened();
    k.book
        .shadow_cooldown
        .insert(("orb_long".into(), SymbolId(1)), ts.plus_minutes(-29));
    let c = vec![cand(1, "orb_long", ts, 0.4, 0)];
    assert_eq!(k.choose_shadow(ts, &c, &[], false), vec![]);
    assert_eq!(k.choose_shadow(ts.plus_minutes(1), &c, &[], false).len(), 1);
}

fn proposed(out: &[OutputEvent]) -> Vec<(u64, PlanStatus)> {
    out.iter()
        .filter_map(|e| match &e.body {
            OutputBody::PlanProposed(p) => Some((p.id.0, p.status)),
            OutputBody::PlanStatusChanged { plan, status, .. } => Some((plan.0, *status)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_real_plan_supersedes_a_shadow_plan_that_has_not_entered() {
    let (mut k, ts) = opened();
    let c = vec![cand(1, "orb_long", ts, 0.4, 0)];
    let chosen = k.choose_shadow(ts, &c, &[], false);
    let mut out = Vec::new();
    k.add_shadow_plans(ts, c, &chosen, &mut out);
    let real = draft(1, "orb_long", ts).into_plan(PlanId(k.book.next_plan), samples::outcome());
    k.book.next_plan += 1;
    k.add_real_plan(ts, &real, &mut out);
    assert_eq!(
        proposed(&out),
        vec![
            (1, PlanStatus::Shadow),
            (1, PlanStatus::Superseded),
            (2, PlanStatus::Proposed)
        ]
    );
    assert!(!k.book.tracked.contains_key(&PlanId(1)));
    assert_eq!(k.book.shadow.open(), 1, "only the real plan is followed");
}

#[test]
fn an_entered_shadow_plan_runs_on_beside_the_real_plan() {
    let (mut k, ts) = opened();
    let c = vec![cand(1, "orb_long", ts, 0.4, 0)];
    let chosen = k.choose_shadow(ts, &c, &[], false);
    let mut out = Vec::new();
    k.add_shadow_plans(ts, c, &chosen, &mut out);
    let t1 = ts.plus_minutes(1);
    let bar = Bar {
        ts,
        o: 10.0,
        h: 10.1,
        l: 9.9,
        c: 10.05,
        vwap: 10.0,
        session: Session::Regular,
        ..samples::bar()
    };
    let quote = Quote {
        ts,
        bid: 9.99,
        ask: 10.01,
        ..samples::quote()
    };
    let mut res = Vec::new();
    k.book
        .shadow
        .on_minute(t1, &[(SymbolId(1), bar)], &[(SymbolId(1), quote)], &mut res);
    assert!(res.is_empty() && k.book.shadow.is_entered(PlanId(1)));
    let real = draft(1, "orb_long", t1).into_plan(PlanId(k.book.next_plan), samples::outcome());
    k.book.next_plan += 1;
    out.clear();
    k.add_real_plan(t1, &real, &mut out);
    assert_eq!(proposed(&out), vec![(2, PlanStatus::Proposed)]);
    assert!(k.book.tracked.contains_key(&PlanId(1)) && k.book.tracked.contains_key(&PlanId(2)));
}
