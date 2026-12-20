//! Every stored type written and read back unchanged (WP-16 acceptance: round trips).
#![allow(clippy::unwrap_used, clippy::assert_is_empty, clippy::many_single_char_names)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_store::{
    AbstentionFilter, DecisionFilter, LedgerFilter, OrderFilter, Page, PlanFilter, PortfolioEvery, Reader,
    RunFilter, StoreError, TimeRange, TradeFilter,
};
use common::{events, paper_run, run_info, temp_writer};

#[test]
fn every_output_body_round_trips() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    // One event of every body; PlanStatusChanged (seq 6) is applied after the plan (seq 5).
    let evs = samples::output_events();
    let stats = w.apply(&run, &evs).unwrap();
    assert_eq!(stats.applied, evs.len());
    assert_eq!(stats.skipped, 0);
    let r = w.reader().unwrap();
    let all = Page::default();

    // Plan: stored with the status of the later PlanStatusChanged.
    let mut plan = samples::plan();
    plan.status = PlanStatus::Rejected;
    assert_eq!(r.plan(&run, PlanId(1)).unwrap(), Some(plan.clone()));
    assert_eq!(
        r.plans(&run, &PlanFilter::default(), &all).unwrap().items,
        vec![plan.clone()]
    );
    assert_eq!(r.plans_all(&run).unwrap(), vec![plan.clone()]);

    assert_eq!(
        r.abstentions(&run, &AbstentionFilter::default(), &all)
            .unwrap()
            .items,
        vec![samples::abstention()]
    );
    assert_eq!(
        r.decisions(&run, &DecisionFilter::default(), &all).unwrap().items,
        vec![samples::risk_decision()]
    );
    assert_eq!(
        r.orders(&run, &OrderFilter::default(), &all).unwrap().items,
        vec![samples::order()]
    );
    assert_eq!(r.fills(&run, &all).unwrap().items, vec![samples::fill()]);
    assert_eq!(
        r.ledger(&run, &LedgerFilter::default(), &all).unwrap().items,
        vec![samples::ledger_entry()]
    );
    assert_eq!(r.positions(&run).unwrap(), vec![samples::position()]);
    assert_eq!(
        r.trades(&run, &TradeFilter::default(), &all).unwrap().items,
        vec![samples::trade()]
    );
    assert_eq!(r.trades_all(&run).unwrap(), vec![samples::trade()]);
    assert_eq!(r.resolutions_all(&run).unwrap(), vec![samples::resolution()]);
    assert_eq!(r.regime_latest(&run).unwrap(), Some(samples::regime()));
    assert_eq!(
        r.regime_history(&run, TimeRange::ALL).unwrap(),
        vec![samples::regime()]
    );
    let inf = samples::inference();
    assert_eq!(r.inference_latest(&run, inf.symbol).unwrap(), Some(inf.clone()));
    assert_eq!(
        r.inference_history(&run, inf.symbol, TimeRange::ALL).unwrap(),
        vec![inf]
    );
    let scan = r.screener_at(&run, None).unwrap().unwrap();
    assert_eq!(scan.as_of, samples::ts());
    assert_eq!(scan.candidates, vec![samples::candidate()]);
    assert_eq!(
        r.screener_times(&run, TimeRange::ALL).unwrap(),
        vec![samples::ts()]
    );
    assert_eq!(r.faults(&run, &all).unwrap().items, vec![evs[0].clone()]);
    // The session summary is the close: the batch's snapshot is stored as a close row.
    assert_eq!(r.portfolio_latest(&run).unwrap(), Some(samples::portfolio()));
    assert_eq!(
        r.portfolio_history(&run, TimeRange::ALL, PortfolioEvery::Session)
            .unwrap(),
        vec![samples::portfolio()]
    );
    let sums = r.summaries(&run).unwrap();
    assert_eq!(sums.len(), 1);
    assert_eq!(sums[0].day, samples::day());
    assert_eq!(sums[0].summary, samples::eval_summary());

    // The plan trail joins everything about plan 1.
    let trail = r.plan_trail(&run, PlanId(1)).unwrap().unwrap();
    assert_eq!(trail.plan, plan);
    assert_eq!(trail.allocation, Some(samples::allocation()));
    assert_eq!(trail.decision, Some(samples::risk_decision()));
    assert_eq!(trail.orders, vec![samples::order()]);
    assert_eq!(trail.fills, vec![samples::fill()]);
    assert_eq!(trail.trade, Some(samples::trade()));
    assert_eq!(trail.resolution, Some(samples::resolution()));
    assert!(r.plan_trail(&run, PlanId(2)).unwrap().is_none());

    let detail = r.order(&run, OrderId(1)).unwrap().unwrap();
    assert_eq!(detail.order, samples::order());
    assert_eq!(detail.fills, vec![samples::fill()]);
    assert!(r.order(&run, OrderId(9)).unwrap().is_none());

    // Run progress: last_seq, clock and one completed session.
    let info = r.run(&run).unwrap().unwrap();
    assert_eq!(info.last_seq, evs.len() as u64);
    assert_eq!(info.clock, Some(samples::ts()));
    assert_eq!(info.sessions_done, 1);

    let counts = r.strategy_counts(&run).unwrap();
    assert_eq!(counts.len(), 1);
    assert_eq!(
        (counts[0].plans, counts[0].abstentions, counts[0].trades),
        (1, 1, 1)
    );
}

#[test]
fn replayed_events_are_skipped_and_closed_positions_removed() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 2);
    let evs = events(
        1,
        samples::ts(),
        vec![OutputBody::PositionUpdated(samples::position())],
    );
    w.apply(&run, &evs).unwrap();
    let again = w.apply(&run, &evs).unwrap();
    assert_eq!((again.applied, again.skipped), (0, 1));
    let mut closed = samples::position();
    closed.qty = 0;
    w.apply(
        &run,
        &events(2, samples::ts(), vec![OutputBody::PositionUpdated(closed)]),
    )
    .unwrap();
    let r = w.reader().unwrap();
    assert!(r.positions(&run).unwrap().is_empty());
    assert_eq!(r.run(&run).unwrap().unwrap().last_seq, 2);
}

#[test]
fn applying_to_an_unknown_run_fails_and_writes_nothing() {
    let (_dir, mut w) = temp_writer();
    let err = w
        .apply(&RunId::from_u64(77), &samples::output_events())
        .unwrap_err();
    assert!(matches!(err, StoreError::NotFound(_)));
    let core: CoreError = err.into();
    assert_eq!(core.api_code(), "not_found");
}

#[test]
fn run_crud_round_trips() {
    let (_dir, mut w) = temp_writer();
    let info = run_info(3, RunMode::Paper, "2026-12-19T10:00:00.000Z");
    w.create_run(&info).unwrap();
    assert!(matches!(w.create_run(&info), Err(StoreError::Conflict(_))));
    let r = w.reader().unwrap();
    assert_eq!(r.run(&info.config.id).unwrap(), Some(info.clone()));

    w.set_run_status(&info.config.id, RunStatus::Running).unwrap();
    w.set_run_label(&info.config.id, Some("renamed")).unwrap();
    let got = r.run(&info.config.id).unwrap().unwrap();
    assert_eq!(got.status, RunStatus::Running);
    assert_eq!(got.config.label.as_deref(), Some("renamed"));
    assert!(!got.truth_revealed);
    w.set_truth_revealed(&info.config.id).unwrap();
    assert!(r.run(&info.config.id).unwrap().unwrap().truth_revealed);
    assert!(matches!(
        w.set_truth_revealed(&RunId::from_u64(98)),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        w.set_run_status(&RunId::from_u64(99), RunStatus::Failed),
        Err(StoreError::NotFound(_))
    ));

    let listed = r.runs(&RunFilter::default(), &Page::default()).unwrap();
    assert_eq!(listed.items.len(), 1);
    assert!(listed.next_cursor.is_none());
}

#[test]
fn truth_and_reports_round_trip() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 4);
    let truth = samples::truth_session();
    w.put_truth(&run, &truth).unwrap();
    let r: Reader = w.reader().unwrap();
    assert_eq!(r.truth(&run, truth.day).unwrap(), Some(truth.clone()));
    assert_eq!(r.truth_days(&run).unwrap(), vec![truth.day]);
    assert_eq!(
        r.truth_symbol(&run, truth.day, SymbolId(1)).unwrap(),
        Some(truth.symbols[0].clone())
    );
    assert_eq!(r.truth_symbol(&run, truth.day, SymbolId(42)).unwrap(), None);
    assert_eq!(r.truth(&run, truth.day.succ()).unwrap(), None);

    let report = samples::backtest_report();
    w.put_report(&report, "2026-12-19T11:00:00.000Z").unwrap();
    assert_eq!(r.report(&report.report_id).unwrap(), Some(report.clone()));
    let mut updated = report.clone();
    updated.status = "failed".into();
    w.put_report(&updated, "2026-12-19T11:00:00.000Z").unwrap();
    assert_eq!(r.reports(&Page::default()).unwrap().items, vec![updated]);
    w.delete_report(&report.report_id, false).unwrap();
    assert_eq!(r.report(&report.report_id).unwrap(), None);
    assert!(matches!(
        w.delete_report("nope", false),
        Err(StoreError::NotFound(_))
    ));
}
