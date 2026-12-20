//! Pagination and filters of every list query (WP-16 acceptance).
#![allow(clippy::unwrap_used, clippy::assert_is_empty, clippy::many_single_char_names)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_store::{
    AbstentionFilter, DecisionFilter, LedgerFilter, OrderFilter, Page, Paged, PlanFilter, RunFilter,
    StoreError, TradeFilter,
};
use common::{events, paper_run, plan, run_info, temp_writer};
use proptest::prelude::*;

/// Follows `next_cursor` until the end and returns every item.
fn collect<T>(mut fetch: impl FnMut(&Page) -> Paged<T>, limit: u32) -> Vec<T> {
    let mut out = Vec::new();
    let mut page = Page::first(limit);
    loop {
        let p = fetch(&page);
        assert!(p.items.len() <= limit as usize);
        out.extend(p.items);
        match p.next_cursor {
            Some(c) => page = Page::after(limit, c),
            None => return out,
        }
    }
}

#[test]
fn plans_filter_and_paginate_newest_first() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    let other = paper_run(&mut w, 2);
    let mut bodies = Vec::new();
    for id in 1..=30_u64 {
        let strategy = if id % 2 == 0 {
            "orb_breakout"
        } else {
            "vwap_reclaim"
        };
        let bucket = if id % 3 == 0 {
            BucketId::Midday
        } else {
            BucketId::Open
        };
        bodies.push(OutputBody::PlanProposed(plan(
            id,
            (id % 4) as u32,
            strategy,
            bucket,
            PlanStatus::Proposed,
        )));
    }
    // Plan 7 is later approved.
    bodies.push(OutputBody::PlanStatusChanged {
        plan: PlanId(7),
        status: PlanStatus::Approved,
        reason: None,
    });
    w.apply(&run, &events(1, samples::ts(), bodies)).unwrap();
    // Another run's plans never leak into this run's lists.
    w.apply(
        &other,
        &events(1, samples::ts(), vec![OutputBody::PlanProposed(samples::plan())]),
    )
    .unwrap();
    let r = w.reader().unwrap();

    let ids = |f: &PlanFilter, limit| -> Vec<u64> {
        collect(|p| r.plans(&run, f, p).unwrap(), limit)
            .iter()
            .map(|p| p.id.0)
            .collect()
    };
    assert_eq!(ids(&PlanFilter::default(), 7), (1..=30).rev().collect::<Vec<_>>());
    let orb = PlanFilter {
        strategy: Some("orb_breakout".into()),
        ..Default::default()
    };
    assert_eq!(
        ids(&orb, 4),
        (1..=30).rev().filter(|i| i % 2 == 0).collect::<Vec<_>>()
    );
    let midday_sym0 = PlanFilter {
        bucket: Some(BucketId::Midday),
        symbol: Some(SymbolId(0)),
        ..Default::default()
    };
    assert_eq!(ids(&midday_sym0, 50), vec![24, 12]);
    let approved = PlanFilter {
        status: Some(PlanStatus::Approved),
        ..Default::default()
    };
    let got = r.plans(&run, &approved, &Page::default()).unwrap();
    assert_eq!(got.items.len(), 1);
    assert_eq!(got.items[0].status, PlanStatus::Approved);
    assert!(got.next_cursor.is_none());

    // Exactly-full last page: no further cursor after the final item.
    let p = r.plans(&run, &PlanFilter::default(), &Page::first(30)).unwrap();
    assert_eq!(p.items.len(), 30);
    assert!(p.next_cursor.is_none());

    // Offset and total (WP-46a): total counts the whole filtered list; offset skips items.
    let at = |offset, limit| Page {
        limit: Some(limit),
        cursor: None,
        offset: Some(offset),
    };
    let p = r.plans(&run, &PlanFilter::default(), &at(10, 5)).unwrap();
    assert_eq!(p.total, 30);
    assert_eq!(
        p.items.iter().map(|x| x.id.0).collect::<Vec<_>>(),
        vec![20, 19, 18, 17, 16]
    );
    assert!(p.next_cursor.is_some());
    let p = r.plans(&run, &orb, &at(14, 5)).unwrap();
    assert_eq!(p.total, 15);
    assert_eq!(p.items.iter().map(|x| x.id.0).collect::<Vec<_>>(), vec![2]);
    assert!(p.next_cursor.is_none());
    let p = r.plans(&run, &orb, &at(40, 5)).unwrap();
    assert_eq!((p.total, p.items.len()), (15, 0));
    // After a cursor the offset counts from the cursor; the total ignores both.
    let c = r.plans(&run, &PlanFilter::default(), &Page::first(3)).unwrap();
    assert_eq!(c.total, 30);
    let p = r
        .plans(
            &run,
            &PlanFilter::default(),
            &Page {
                limit: Some(2),
                cursor: c.next_cursor,
                offset: Some(1),
            },
        )
        .unwrap();
    assert_eq!(p.items.iter().map(|x| x.id.0).collect::<Vec<_>>(), vec![26, 25]);
    assert_eq!(p.total, 30);
    let runs = r.runs(&RunFilter::default(), &at(1, 1)).unwrap();
    assert_eq!((runs.total, runs.items.len()), (2, 1));
}

#[test]
fn cursors_are_checked() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    let bodies =
        (1..=3).map(|i| OutputBody::PlanProposed(plan(i, 1, "s", BucketId::Open, PlanStatus::Proposed)));
    w.apply(&run, &events(1, samples::ts(), bodies.collect()))
        .unwrap();
    let r = w.reader().unwrap();
    let c = r
        .plans(&run, &PlanFilter::default(), &Page::first(1))
        .unwrap()
        .next_cursor
        .unwrap();
    // A plans cursor handed to the orders list is refused, as is garbage.
    let err = r
        .orders(&run, &OrderFilter::default(), &Page::after(1, c))
        .unwrap_err();
    assert!(matches!(err, StoreError::InvalidCursor(_)));
    assert_eq!(CoreError::from(err).api_code(), "bad_request");
    assert!(
        r.plans(&run, &PlanFilter::default(), &Page::after(1, "not-a-cursor"))
            .is_err()
    );
}

#[test]
fn other_lists_filter() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    let mut bodies = Vec::new();
    for k in 1..=12_u64 {
        let mut a = samples::abstention();
        a.strategy.id = if k <= 4 { "a".into() } else { "b".into() };
        a.code = if k % 2 == 0 {
            AbstainCode::NoSetup
        } else {
            AbstainCode::NegativeEdge
        };
        bodies.push(OutputBody::Abstained(a));

        let mut d = samples::risk_decision();
        d.id = DecisionId(k);
        d.approved = k % 3 == 0;
        if d.approved {
            d.checks.iter_mut().for_each(|c| c.passed = true);
        }
        bodies.push(OutputBody::RiskDecided(d));

        let mut o = samples::order();
        o.id = OrderId(k);
        o.intent.symbol = SymbolId((k % 2) as u32);
        o.status = if k <= 6 {
            OrderStatus::Filled
        } else {
            OrderStatus::Cancelled
        };
        bodies.push(OutputBody::OrderUpdated(o));

        let mut l = samples::ledger_entry();
        l.seq = k;
        l.kind = if k % 4 == 0 {
            LedgerKind::Fee
        } else {
            LedgerKind::Buy
        };
        bodies.push(OutputBody::Ledger(l));

        let mut t = samples::trade();
        t.id = TradeId(k);
        t.exit_reason = if k % 2 == 0 {
            ExitReason::Target
        } else {
            ExitReason::Stop
        };
        t.bucket = if k <= 3 {
            BucketId::PowerHour
        } else {
            BucketId::Open
        };
        t.strategy = if k == 12 { None } else { Some(samples::strategy()) };
        bodies.push(OutputBody::TradeClosed(t));

        let mut f = samples::fill();
        f.id = FillId(k);
        bodies.push(OutputBody::Filled(f));
    }
    w.apply(&run, &events(1, samples::ts(), bodies)).unwrap();
    let r = w.reader().unwrap();
    let all = Page::first(500);

    let f = AbstentionFilter {
        strategy: Some("b".into()),
        code: Some(AbstainCode::NoSetup),
        ..Default::default()
    };
    assert_eq!(r.abstentions(&run, &f, &all).unwrap().items.len(), 4);
    assert_eq!(
        collect(
            |p| r.abstentions(&run, &AbstentionFilter::default(), p).unwrap(),
            5
        )
        .len(),
        12
    );

    let approved = DecisionFilter {
        approved: Some(true),
        code: None,
    };
    let ids: Vec<u64> = r
        .decisions(&run, &approved, &all)
        .unwrap()
        .items
        .iter()
        .map(|d| d.id.0)
        .collect();
    assert_eq!(ids, vec![12, 9, 6, 3]);
    // `code` = decisions where that check failed (SpreadWide fails in the sample).
    let spread = DecisionFilter {
        approved: None,
        code: Some(RiskCode::SpreadWide),
    };
    assert_eq!(r.decisions(&run, &spread, &all).unwrap().items.len(), 8);
    let kill = DecisionFilter {
        approved: None,
        code: Some(RiskCode::KillSwitch),
    };
    assert!(r.decisions(&run, &kill, &all).unwrap().items.is_empty());

    let f = OrderFilter {
        status: Some(OrderStatus::Cancelled),
        symbol: Some(SymbolId(1)),
    };
    let ids: Vec<u64> = r
        .orders(&run, &f, &all)
        .unwrap()
        .items
        .iter()
        .map(|o| o.id.0)
        .collect();
    assert_eq!(ids, vec![11, 9, 7]);

    let fees = LedgerFilter {
        kind: Some(LedgerKind::Fee),
    };
    assert_eq!(r.ledger(&run, &fees, &all).unwrap().items.len(), 3);

    let f = TradeFilter {
        strategy: None,
        bucket: Some(BucketId::PowerHour),
        exit_reason: Some(ExitReason::Stop),
        ..Default::default()
    };
    let ids: Vec<u64> = r
        .trades(&run, &f, &all)
        .unwrap()
        .items
        .iter()
        .map(|t| t.id.0)
        .collect();
    assert_eq!(ids, vec![3, 1]);
    let by_strategy = TradeFilter {
        strategy: Some("orb_breakout".into()),
        ..Default::default()
    };
    assert_eq!(r.trades(&run, &by_strategy, &all).unwrap().items.len(), 11);

    let fills: Vec<u64> = collect(|p| r.fills(&run, p).unwrap(), 5)
        .iter()
        .map(|f| f.id.0)
        .collect();
    assert_eq!(fills, (1..=12).rev().collect::<Vec<_>>());
}

#[test]
fn runs_paginate_by_creation_time_and_filter() {
    let (_dir, mut w) = temp_writer();
    for n in 1..=9_u64 {
        let mode = if n % 3 == 0 {
            RunMode::Backtest
        } else {
            RunMode::Paper
        };
        // Two runs share each creation time, so the id breaks ties.
        let wall = format!("2026-12-19T10:0{}:00.000Z", n / 2);
        let mut info = run_info(n, mode, &wall);
        if n == 5 {
            info.status = RunStatus::Completed;
        }
        w.create_run(&info).unwrap();
    }
    let r = w.reader().unwrap();
    let all: Vec<RunInfo> = collect(|p| r.runs(&RunFilter::default(), p).unwrap(), 2);
    assert_eq!(all.len(), 9);
    let keys: Vec<(String, String)> = all
        .iter()
        .map(|i| (i.created_wall.clone(), i.config.id.as_str().to_owned()))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    sorted.reverse();
    assert_eq!(keys, sorted);

    let bt = RunFilter {
        mode: Some(RunMode::Backtest),
        status: None,
    };
    assert_eq!(collect(|p| r.runs(&bt, p).unwrap(), 1).len(), 3);
    let done = RunFilter {
        mode: None,
        status: Some(RunStatus::Completed),
    };
    let got = r.runs(&done, &Page::default()).unwrap().items;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].config.id, RunId::from_u64(5));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Paging through any subset of ids at any page size yields each id once, newest first.
    #[test]
    fn paging_visits_every_item_once(ids in proptest::collection::btree_set(1_u64..5_000, 0..120), limit in 1_u32..40) {
        let (_dir, mut w) = temp_writer();
        let run = paper_run(&mut w, 1);
        let bodies = ids.iter().map(|&id| {
            let mut f = samples::fill();
            f.id = FillId(id);
            OutputBody::Filled(f)
        });
        w.apply(&run, &events(1, samples::ts(), bodies.collect())).unwrap();
        let r = w.reader().unwrap();
        let got: Vec<u64> = collect(|p| r.fills(&run, p).unwrap(), limit).iter().map(|f| f.id.0).collect();
        let want: Vec<u64> = ids.iter().rev().copied().collect();
        prop_assert_eq!(got, want);
    }
}
