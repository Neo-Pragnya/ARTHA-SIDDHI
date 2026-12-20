//! Burn-in sessions (docs/11 §8, ADR 015): learning only before the first reported session, the
//! burn-in summary first in the reported stream, fitted maps at the first reported open, equity at
//! `starting_cash`, no trading statistic from burn-in. Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::events::{Command, InputEvent, OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::ledger::LedgerKind;
use artha_core::order::{OrderKind, OrderSide};
use artha_core::plan::{AbstainCode, PlanStatus};
use artha_core::run::RunConfig;
use artha_engine::{Kernel, PaperSession, market_for, run_backtest, run_backtest_with};
use artha_market::MarketProvider;

/// The default market and rules with `burn_in` burn-in sessions.
fn burn_in_config(seed: u64, universe: u32, sessions: u32, burn_in: u32) -> RunConfig {
    common::with_burn_in(common::config(seed, universe, sessions), burn_in)
}

/// The output of every burn-in step, stepped by hand (the drivers drop it).
fn burn_in_outputs(cfg: &RunConfig) -> Vec<OutputEvent> {
    let mut market = market_for(cfg).expect("market");
    assert_eq!(market.burn_in_sessions(), cfg.burn_in_sessions);
    let mut k = Kernel::new(cfg.clone(), market.universe().clone(), market.warmup()).expect("kernel");
    let mut out = Vec::new();
    for _ in 0..cfg.burn_in_sessions {
        assert!(k.view().in_burn_in());
        let s = market.next_session().expect("session");
        for ev in &s.events {
            k.step(ev, &mut out);
        }
    }
    assert!(!k.view().in_burn_in());
    assert_eq!(k.view().sessions_done(), 0);
    out
}

#[test]
fn burn_in_trades_nothing_and_books_nothing() {
    let cfg = burn_in_config(7, 60, 1, 3);
    let evs = burn_in_outputs(&cfg);
    let mut shadow = 0;
    for e in &evs {
        match &e.body {
            OutputBody::AllocationDecided(_)
            | OutputBody::RiskDecided(_)
            | OutputBody::IntentCreated(_)
            | OutputBody::OrderUpdated(_)
            | OutputBody::Filled(_)
            | OutputBody::Ledger(_)
            | OutputBody::PositionUpdated(_)
            | OutputBody::TradeClosed(_)
            | OutputBody::BurnInDone(_) => panic!("burn-in emitted {}", e.body.kind()),
            OutputBody::PlanProposed(p) => {
                assert_eq!(p.status, PlanStatus::Shadow);
                assert_eq!(p.shadow_reason, Some(AbstainCode::BurnIn));
                shadow += 1;
            }
            OutputBody::Portfolio(p) => assert_eq!(p.equity, cfg.starting_cash),
            _ => {}
        }
    }
    assert!(shadow > 0, "no burn-in shadow plan; the test proves nothing");
}

#[test]
fn the_reported_stream_starts_with_the_summary_and_the_deposit() {
    let cfg = burn_in_config(7, 60, 2, 5);
    let mut evs = Vec::new();
    let r = run_backtest_with(&cfg, |b| evs.extend_from_slice(b)).expect("run");
    assert_eq!(r.invariant_failures, Vec::<String>::new());
    let OutputBody::BurnInDone(summary) = &evs[0].body else {
        panic!("first event is {}", evs[0].body.kind());
    };
    assert_eq!(summary.sessions, 5);
    assert!(summary.resolved <= summary.plans);
    assert!(summary.entered <= summary.resolved);
    let by: u32 = summary.by_strategy.iter().map(|c| c.entered).sum();
    assert_eq!(by, summary.entered);
    for c in &summary.by_strategy {
        assert_eq!(c.target + c.stop + c.timeout, c.entered);
    }
    assert_eq!(summary.plans as usize, {
        let b = burn_in_outputs(&cfg);
        b.iter()
            .filter(|e| matches!(e.body, OutputBody::PlanProposed(_)))
            .count()
    });
    // Sequence ids continue after burn-in.
    assert!(evs[0].seq.0 > 1);
    // The opening deposit is in the reported stream; equity is starting cash at the first open.
    let first_open = cfg.start_day;
    let deposit = evs.iter().find_map(|e| match &e.body {
        OutputBody::Ledger(l) if l.kind == LedgerKind::Deposit => Some(l.clone()),
        _ => None,
    });
    let deposit = deposit.expect("deposit entry");
    assert_eq!(deposit.d_settled, cfg.starting_cash);
    assert_eq!(deposit.ts, UsEquityCalendar.session_bounds(first_open).pre_open);
    let snap = evs
        .iter()
        .find_map(|e| match &e.body {
            OutputBody::Portfolio(p) => Some(p.clone()),
            _ => None,
        })
        .expect("snapshot");
    assert_eq!(snap.equity, cfg.starting_cash);
    assert!(
        evs.iter()
            .all(|e| e.ts >= artha_core::calendar::et_instant(first_open, 0, 0))
    );
    // Burn-in is not a reported session.
    assert_eq!(r.sessions, 2);
    assert_eq!(r.equity_daily.len(), 2);
    assert_eq!(r.equity_daily[0].0, first_open);
    assert_eq!(r.record.sessions.len(), 2);
    let counted: u32 = r.summary.abstentions.iter().map(|a| a.count).sum();
    let reported: u32 = evs
        .iter()
        .filter(|e| matches!(e.body, OutputBody::Abstained(_)))
        .count() as u32;
    assert_eq!(counted, reported, "burn-in abstentions leaked into the counts");
}

#[test]
fn the_first_reported_session_opens_with_fitted_maps() {
    let cfg = burn_in_config(7, 100, 3, 5);
    let mut evs = Vec::new();
    let r = run_backtest_with(&cfg, |b| evs.extend_from_slice(b)).expect("run");
    let OutputBody::BurnInDone(summary) = &evs[0].body else {
        panic!("no burn-in summary");
    };
    assert!(summary.entered > 0, "burn-in resolved no entered case");
    let close = UsEquityCalendar.session_bounds(cfg.start_day).close;
    let ns: Vec<u32> = evs
        .iter()
        .filter_map(|e| match &e.body {
            OutputBody::PlanProposed(p) if p.created <= close => Some(p.outcome.p_target.n),
            _ => None,
        })
        .collect();
    assert!(!ns.is_empty(), "no plan in the first reported session");
    assert!(ns.iter().all(|n| *n > 0), "a map had no case: {ns:?}");
    // The cold-start run has none.
    let cold = common::config(7, 100, 3);
    let mut cold_evs = Vec::new();
    run_backtest_with(&cold, |b| cold_evs.extend_from_slice(b)).expect("run");
    let first = cold_evs.iter().find_map(|e| match &e.body {
        OutputBody::PlanProposed(p) => Some(p.outcome.p_target.n),
        _ => None,
    });
    assert_eq!(first, Some(0));
    // The calibration cases from burn-in are kept.
    assert!(
        r.resolutions
            .iter()
            .any(|(p, _)| p.shadow_reason == Some(AbstainCode::BurnIn))
    );
}

#[test]
fn burn_in_zero_reproduces_the_run_without_it() {
    let a = common::config(11, 30, 2);
    let mut b = a.clone();
    b.burn_in_sessions = 0;
    let b = b.with_hash().unwrap();
    assert_eq!(
        run_backtest(&a).unwrap().output_hash,
        run_backtest(&b).unwrap().output_hash
    );
    let c = common::with_burn_in(a.clone(), 2);
    assert_ne!(
        a.config_hash, c.config_hash,
        "burn_in_sessions is in the config hash"
    );
}

#[test]
fn paper_and_backtest_agree_with_burn_in() {
    let cfg = burn_in_config(11, 30, 2, 2);
    let r = run_backtest(&cfg).unwrap();
    let mut s = PaperSession::new(&cfg).unwrap();
    assert!(!s.view().in_burn_in());
    assert_eq!(s.view().sessions_done(), 0);
    let mut out = Vec::new();
    s.run_to_end(&mut out);
    assert_eq!(s.output_hash(), r.output_hash);
    assert!(matches!(out[0].body, OutputBody::BurnInDone(_)));
    assert_eq!(s.take_truth().len(), 2, "burn-in truth was kept");
}

#[test]
fn manual_orders_are_refused_during_burn_in() {
    let cfg = burn_in_config(7, 10, 1, 1);
    let mut market = market_for(&cfg).unwrap();
    let mut k = Kernel::new(cfg.clone(), market.universe().clone(), market.warmup()).unwrap();
    let s = market.next_session().unwrap();
    let mut out = Vec::new();
    let mut sent = false;
    for ev in &s.events {
        k.step(ev, &mut out);
        if let (InputEvent::MinuteClose { ts, .. }, false) = (ev, sent) {
            sent = true;
            let cmd = Command::ManualOrder {
                symbol: SymbolId(1),
                side: OrderSide::Buy,
                qty: 10,
                kind: OrderKind::Market,
                stop_px: None,
                client_ref: None,
            };
            k.step(&InputEvent::Command { ts: *ts, cmd }, &mut out);
        }
    }
    let refused = out.iter().any(|e| {
        matches!(&e.body, OutputBody::DataFault { code, detail, .. }
            if code == "command_refused" && detail.contains("burn-in"))
    });
    assert!(refused);
    assert!(!out.iter().any(|e| matches!(e.body, OutputBody::IntentCreated(_))));
}
