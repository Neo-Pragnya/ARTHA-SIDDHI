//! Portfolio thinning, backtest retention and deletion.
#![allow(clippy::unwrap_used, clippy::assert_is_empty, clippy::many_single_char_names)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_store::{
    Page, PlanFilter, PortfolioEvery, Retention, RunFilter, StoreError, TimeRange, TradeFilter,
};
use common::{events, paper_run, run_info, temp_writer};

const MIN: i64 = 60_000;

fn snap(ts: i64) -> PortfolioSnapshot {
    let mut p = samples::portfolio();
    p.as_of = Ts(ts);
    p.equity = Money(ts);
    p
}

fn session_summary(day: TradingDay) -> OutputBody {
    OutputBody::SessionSummary {
        day,
        summary: samples::eval_summary(),
    }
}

#[test]
fn portfolio_is_thinned_to_five_minutes_plus_session_close() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    let open = 1_735_828_200_000_i64; // 2025-01-02 14:30 UTC, a multiple of 5 minutes
    let mut seq = 1;
    // One snapshot per minute step for 23 minutes: rows at minutes 0, 5, 10, 15, 20.
    for m in 0..23 {
        let t = open + m * MIN;
        w.apply(&run, &events(seq, Ts(t), vec![OutputBody::Portfolio(snap(t))]))
            .unwrap();
        seq += 1;
    }
    // Session close at minute 23: the step's snapshot is kept as a close row.
    let close = open + 23 * MIN;
    let step = vec![
        OutputBody::Portfolio(snap(close)),
        session_summary(samples::day()),
    ];
    w.apply(&run, &events(seq, Ts(close), step)).unwrap();
    seq += 2;
    let r = w.reader().unwrap();
    let rows: Vec<i64> = r
        .portfolio_history(&run, TimeRange::ALL, PortfolioEvery::FiveMinutes)
        .unwrap()
        .iter()
        .map(|p| p.as_of.0)
        .collect();
    let want: Vec<i64> = [0, 5, 10, 15, 20, 23].iter().map(|m| open + m * MIN).collect();
    assert_eq!(rows, want);
    let closes = r
        .portfolio_history(&run, TimeRange::ALL, PortfolioEvery::Session)
        .unwrap();
    assert_eq!(closes, vec![snap(close)]);
    assert_eq!(r.portfolio_latest(&run).unwrap(), Some(snap(close)));
    let range = TimeRange {
        from: Some(Ts(open + 5 * MIN)),
        to: Some(Ts(open + 15 * MIN)),
    };
    assert_eq!(
        r.portfolio_history(&run, range, PortfolioEvery::FiveMinutes)
            .unwrap()
            .len(),
        3
    );

    // A session summary in a step without a snapshot flushes the pending (thinned) one.
    let day2 = open + 1_440 * MIN;
    w.apply(
        &run,
        &events(seq, Ts(day2), vec![OutputBody::Portfolio(snap(day2))]),
    )
    .unwrap();
    w.apply(
        &run,
        &events(
            seq + 1,
            Ts(day2 + MIN),
            vec![OutputBody::Portfolio(snap(day2 + MIN))],
        ),
    )
    .unwrap();
    w.apply(
        &run,
        &events(
            seq + 2,
            Ts(day2 + 2 * MIN),
            vec![session_summary(samples::day().succ())],
        ),
    )
    .unwrap();
    let closes = r
        .portfolio_history(&run, TimeRange::ALL, PortfolioEvery::Session)
        .unwrap();
    assert_eq!(
        closes.iter().map(|p| p.as_of.0).collect::<Vec<_>>(),
        vec![close, day2 + MIN]
    );
    assert_eq!(r.run(&run).unwrap().unwrap().sessions_done, 2);
}

#[test]
fn thinning_survives_reopening_the_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("artha.db");
    let open = 1_735_828_200_000_i64;
    let run = {
        let mut w = artha_store::Writer::open(&path).unwrap();
        let run = paper_run(&mut w, 1);
        w.apply(
            &run,
            &events(1, Ts(open), vec![OutputBody::Portfolio(snap(open))]),
        )
        .unwrap();
        run
    };
    let mut w = artha_store::Writer::open(&path).unwrap();
    // Same 5-minute bucket as the stored row: thinned out, even after reopening.
    w.apply(
        &run,
        &events(2, Ts(open + MIN), vec![OutputBody::Portfolio(snap(open + MIN))]),
    )
    .unwrap();
    w.apply(
        &run,
        &events(
            3,
            Ts(open + 5 * MIN),
            vec![OutputBody::Portfolio(snap(open + 5 * MIN))],
        ),
    )
    .unwrap();
    let r = w.reader().unwrap();
    let rows = r
        .portfolio_history(&run, TimeRange::ALL, PortfolioEvery::FiveMinutes)
        .unwrap();
    assert_eq!(
        rows.iter().map(|p| p.as_of.0).collect::<Vec<_>>(),
        vec![open, open + 5 * MIN]
    );
}

#[test]
fn backtest_runs_keep_only_trades_summaries_and_closes() {
    let (_dir, mut w) = temp_writer();
    let info = run_info(5, RunMode::Backtest, "2026-12-19T10:00:00.000Z");
    w.create_run(&info).unwrap();
    let run = info.config.id.clone();
    let mut evs = samples::output_events();
    let n = evs.len() as u64;
    let stats = w.apply(&run, &evs).unwrap();
    assert_eq!(stats.applied, evs.len());
    let r = w.reader().unwrap();
    assert!(
        r.plans(&run, &PlanFilter::default(), &Page::default())
            .unwrap()
            .items
            .is_empty()
    );
    assert!(r.fills(&run, &Page::default()).unwrap().items.is_empty());
    assert!(r.positions(&run).unwrap().is_empty());
    assert!(r.regime_latest(&run).unwrap().is_none());
    assert_eq!(
        r.trades(&run, &TradeFilter::default(), &Page::default())
            .unwrap()
            .items
            .len(),
        1
    );
    assert_eq!(r.summaries(&run).unwrap().len(), 1);
    assert_eq!(
        r.portfolio_history(&run, TimeRange::ALL, PortfolioEvery::Session)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(r.run(&run).unwrap().unwrap().last_seq, n);

    // `--keep-events`: the shell switches the run to full retention.
    w.set_retention(&run, Retention::Full);
    for e in &mut evs {
        e.seq = EventSeq(e.seq.0 + n);
    }
    w.apply(&run, &evs).unwrap();
    assert_eq!(
        r.plans(&run, &PlanFilter::default(), &Page::default())
            .unwrap()
            .items
            .len(),
        1
    );
}

#[test]
fn delete_run_removes_every_row_and_delete_report_its_runs() {
    let (_dir, mut w) = temp_writer();
    let keep = paper_run(&mut w, 1);
    let gone = paper_run(&mut w, 2);
    for run in [&keep, &gone] {
        w.apply(run, &samples::output_events()).unwrap();
        w.put_truth(run, &samples::truth_session()).unwrap();
    }
    w.delete_run(&gone).unwrap();
    assert!(matches!(w.delete_run(&gone), Err(StoreError::NotFound(_))));
    let r = w.reader().unwrap();
    assert!(r.run(&gone).unwrap().is_none());
    assert!(r.plan_trail(&gone, PlanId(1)).unwrap().is_none());
    assert!(r.truth_days(&gone).unwrap().is_empty());
    assert!(r.summaries(&gone).unwrap().is_empty());
    assert!(r.portfolio_latest(&gone).unwrap().is_none());
    // The other run is untouched.
    assert!(r.plan_trail(&keep, PlanId(1)).unwrap().is_some());

    let mut report = samples::backtest_report();
    report.seeds[0].run_id = keep.clone();
    w.put_report(&report, "2026-12-19T12:00:00.000Z").unwrap();
    w.delete_report(&report.report_id, true).unwrap();
    assert!(
        r.runs(&RunFilter::default(), &Page::default())
            .unwrap()
            .items
            .is_empty()
    );
    assert!(r.report(&report.report_id).unwrap().is_none());
}
