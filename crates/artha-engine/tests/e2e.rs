//! End-to-end: seed 7, 50 symbols, 3 sessions (WP-30 acceptance). Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::events::{OutputBody, OutputEvent};
use artha_core::plan::PlanStatus;
use artha_core::risk::RiskSubject;
use artha_engine::{RunOutcome, run_backtest_with};
use std::collections::{BTreeMap, BTreeSet};

fn run(cfg: &artha_core::run::RunConfig) -> (RunOutcome, Vec<OutputEvent>) {
    let mut evs: Vec<OutputEvent> = Vec::new();
    let out = run_backtest_with(cfg, |b| evs.extend_from_slice(b)).expect("run");
    (out, evs)
}

#[test]
fn seed7_three_sessions_has_every_stage() {
    let (out, evs) = run(&common::exercise_config(7, 50, 3, 5));
    let k = common::kinds(&evs);
    println!("{k:#?}\ntrades {}", out.trades.len());
    assert_eq!(out.invariant_failures, Vec::<String>::new());
    assert_eq!(out.sessions, 3);
    for kind in [
        "screener_updated",
        "inference_updated",
        "plan_proposed",
        "allocation_decided",
        "risk_decided",
        "intent_created",
        "order_updated",
        "filled",
        "trade_closed",
        "plan_resolved",
        "session_summary",
    ] {
        assert!(k.get(kind).copied().unwrap_or(0) > 0, "no {kind} events");
    }
    assert_ne!(out.trades.len(), 0);
    let has_candidates = evs.iter().any(|e| {
        matches!(&e.body, OutputBody::ScreenerUpdated { candidates } if candidates.iter().any(|c| c.eligible))
    });
    assert!(has_candidates, "no eligible candidate");

    // Every funded plan has a positive allocation and an approved decision before its orders.
    let mut alloc: BTreeMap<_, i64> = BTreeMap::new();
    let mut approved = BTreeSet::new();
    let mut funded = 0;
    for e in &evs {
        match &e.body {
            OutputBody::AllocationDecided(a) => {
                alloc.insert(a.plan, a.qty);
            }
            OutputBody::RiskDecided(d) if d.approved => {
                if let RiskSubject::Plan { plan } = d.subject {
                    assert!(
                        alloc.get(&plan).copied().unwrap_or(0) > 0,
                        "approved plan {plan:?} without allocation"
                    );
                    approved.insert(plan);
                }
            }
            OutputBody::PlanStatusChanged {
                plan,
                status: PlanStatus::Approved,
                ..
            } => {
                funded += 1;
                assert!(
                    approved.contains(plan),
                    "funded plan {plan:?} has no approved decision"
                );
            }
            OutputBody::IntentCreated(i) => {
                if let Some(p) = i.plan {
                    assert!(approved.contains(&p), "intent for unapproved plan {p:?}");
                }
            }
            _ => {}
        }
    }
    assert!(funded > 0, "no funded plan");
}

#[test]
fn default_rules_fund_nothing_on_a_cold_start() {
    // Without burn-in the uncalibrated interval (p − 0.15) and costs keep `exp_r_net_lo` below
    // `min_edge_r`: setups become shadow plans (docs/08 §3), which teach the calibration maps but
    // are never funded.
    let (out, evs) = run(&common::config(7, 20, 1));
    assert_eq!(out.invariant_failures, Vec::<String>::new());
    let real = evs
        .iter()
        .filter(|e| matches!(&e.body, OutputBody::PlanProposed(p) if p.shadow_reason.is_none()))
        .count();
    assert_eq!(real, 0);
    assert_eq!(common::kinds(&evs).get("allocation_decided"), None);
}
