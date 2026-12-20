//! Shadow plans in a whole run (docs/08 §3, ADR 015): never sized, gated, ordered or booked; one tracked
//! case per (strategy, symbol); supersession; the cool-down; both caps. Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::{PlanId, SymbolId};
use artha_core::plan::{PlanStatus, TradePlan};
use artha_core::risk::RiskSubject;
use artha_core::run::RunConfig;
use artha_core::time::Ts;
use artha_engine::run_backtest_with;
use std::collections::{BTreeMap, BTreeSet};

/// Forced trend-up days with the default edge floor: many well-formed setups fail the edge rule.
fn shadow_config(seed: u64, universe: u32, sessions: u32) -> RunConfig {
    let mut cfg = common::forced_trend_config(seed, universe, sessions);
    cfg.strategies.min_edge_r = 0.05;
    cfg.with_hash().expect("hash")
}

fn events_of(cfg: &RunConfig) -> Vec<OutputEvent> {
    let mut evs = Vec::new();
    let r = run_backtest_with(cfg, |b| evs.extend_from_slice(b)).expect("run");
    assert_eq!(r.invariant_failures, Vec::<String>::new());
    evs
}

type Key = (String, SymbolId);

/// Checks every shadow-plan rule over an event stream; returns (shadow plans, superseded, real plans).
fn check_rules(cfg: &RunConfig, evs: &[OutputEvent]) -> (usize, usize, usize) {
    let s = &cfg.strategies;
    let mut plans: BTreeMap<PlanId, TradePlan> = BTreeMap::new();
    let mut live: BTreeMap<Key, BTreeSet<PlanId>> = BTreeMap::new();
    let mut live_shadow = 0usize;
    let mut last_resolved: BTreeMap<Key, Ts> = BTreeMap::new();
    let mut per_scan: BTreeMap<Ts, u32> = BTreeMap::new();
    let mut superseded: BTreeSet<PlanId> = BTreeSet::new();
    let (mut n_shadow, mut n_real) = (0, 0);
    let key = |p: &TradePlan| (p.strategy.id.clone(), p.symbol);
    let is_shadow = |plans: &BTreeMap<PlanId, TradePlan>, id: PlanId| {
        plans.get(&id).is_some_and(|p| p.shadow_reason.is_some())
    };
    for (i, e) in evs.iter().enumerate() {
        match &e.body {
            OutputBody::PlanProposed(p) => {
                let k = key(p);
                if p.status == PlanStatus::Shadow {
                    n_shadow += 1;
                    assert!(p.shadow_reason.is_some(), "plan {} has no reason", p.id.0);
                    assert!(
                        live.get(&k).is_none_or(BTreeSet::is_empty),
                        "shadow plan {} while {:?} is tracked for {k:?}",
                        p.id.0,
                        live.get(&k)
                    );
                    if let Some(t) = last_resolved.get(&k) {
                        assert!(
                            e.ts.minutes_since(*t) >= i64::from(s.shadow_cooldown_min),
                            "shadow plan {} inside the cool-down",
                            p.id.0
                        );
                    }
                    let n = per_scan.entry(e.ts).or_insert(0);
                    *n += 1;
                    assert!(*n <= s.max_shadow_per_scan, "per-scan cap at {}", e.ts);
                    live_shadow += 1;
                    assert!(live_shadow <= s.max_live_shadow as usize, "live cap");
                } else {
                    n_real += 1;
                    assert_eq!(p.shadow_reason, None);
                }
                live.entry(k).or_default().insert(p.id);
                plans.insert(p.id, p.clone());
            }
            OutputBody::PlanStatusChanged {
                plan,
                status: PlanStatus::Superseded,
                ..
            } => {
                let p = &plans[plan];
                assert_eq!(p.status, PlanStatus::Shadow, "only a shadow plan is superseded");
                // The real plan that takes its place follows in the same step.
                let next = evs[i + 1..]
                    .iter()
                    .take_while(|x| x.ts == e.ts)
                    .find_map(|x| match &x.body {
                        OutputBody::PlanProposed(r) if r.status == PlanStatus::Proposed => Some(r),
                        _ => None,
                    })
                    .expect("a real plan follows a supersession");
                assert_eq!(key(next), key(p));
                live.get_mut(&key(p)).unwrap().remove(plan);
                live_shadow -= 1;
                superseded.insert(*plan);
            }
            OutputBody::PlanResolved(r) => {
                assert!(!superseded.contains(&r.plan), "a superseded plan resolved");
                let p = &plans[&r.plan];
                live.get_mut(&key(p)).unwrap().remove(&r.plan);
                if p.shadow_reason.is_some() {
                    live_shadow -= 1;
                    last_resolved.insert(key(p), r.resolved);
                }
            }
            OutputBody::AllocationDecided(a) => assert!(!is_shadow(&plans, a.plan), "shadow plan sized"),
            OutputBody::RiskDecided(d) => {
                if let RiskSubject::Plan { plan } = d.subject {
                    assert!(!is_shadow(&plans, plan), "shadow plan gated");
                }
            }
            OutputBody::IntentCreated(it) => {
                assert!(
                    !it.plan.is_some_and(|p| is_shadow(&plans, p)),
                    "shadow plan ordered"
                );
            }
            OutputBody::OrderUpdated(o) => {
                assert!(
                    !o.intent.plan.is_some_and(|p| is_shadow(&plans, p)),
                    "shadow order"
                );
            }
            OutputBody::TradeClosed(t) => {
                assert!(!t.plan.is_some_and(|p| is_shadow(&plans, p)), "shadow trade");
            }
            OutputBody::Abstained(a) => {
                if let Some(id) = a.plan {
                    // The shadow plan is emitted in the same step.
                    let made = evs[i..].iter().take_while(|x| x.ts == e.ts).any(
                        |x| matches!(&x.body, OutputBody::PlanProposed(p) if p.id == id && p.shadow_reason.is_some()),
                    );
                    assert!(made, "abstention names plan {} that is not a shadow plan", id.0);
                }
            }
            _ => {}
        }
    }
    (n_shadow, superseded.len(), n_real)
}

#[test]
fn shadow_plans_follow_every_rule_and_never_trade() {
    let cfg = shadow_config(7, 40, 3);
    let evs = events_of(&cfg);
    let (shadow, superseded, real) = check_rules(&cfg, &evs);
    println!("shadow {shadow}, superseded {superseded}, real {real}");
    assert!(shadow > 20, "too few shadow plans to test anything: {shadow}");
}

#[test]
fn the_caps_bind_when_set_low() {
    let mut cfg = shadow_config(7, 40, 2);
    cfg.strategies.max_shadow_per_scan = 1;
    cfg.strategies.max_live_shadow = 3;
    cfg.strategies.shadow_cooldown_min = 90;
    let cfg = cfg.with_hash().expect("hash");
    let evs = events_of(&cfg);
    let (shadow, _, _) = check_rules(&cfg, &evs);
    assert!(shadow >= 3, "{shadow}");
}

#[test]
fn shadow_plans_leave_the_portfolio_unchanged() {
    // Within the first session the calibration maps are the same with and without shadow plans, so the
    // real plans, and therefore every portfolio snapshot, ledger entry and fill, must be identical.
    for seed in [7, 11] {
        let on = shadow_config(seed, 30, 1);
        let mut off = on.clone();
        off.strategies.shadow_enabled = false;
        let off = off.with_hash().expect("hash");
        let book = |evs: Vec<OutputEvent>| -> Vec<String> {
            evs.into_iter()
                .filter(|e| {
                    matches!(
                        e.body,
                        OutputBody::Portfolio(_) | OutputBody::Ledger(_) | OutputBody::Filled(_)
                    )
                })
                .map(|e| serde_json::to_string(&(e.ts, &e.body)).unwrap())
                .collect()
        };
        let (a, b) = (events_of(&on), events_of(&off));
        let shadows = a
            .iter()
            .filter(|e| matches!(&e.body, OutputBody::PlanProposed(p) if p.shadow_reason.is_some()))
            .count();
        assert!(shadows > 0, "seed {seed}: no shadow plan, nothing compared");
        assert_eq!(book(a), book(b), "seed {seed}");
    }
}
