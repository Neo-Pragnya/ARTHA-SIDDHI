//! Positions, trades, buckets and the portfolio aggregate (docs/09 §3, docs/11 §2).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{EntryMeta, Portfolio, PortfolioError, Positions, reservation_amount};
use common::{days, fill, intent, plan, policy};

fn usd(x: f64) -> Money {
    Money::from_dollars(x)
}

fn meta() -> EntryMeta {
    let p = plan(1, 1, 10.0, 0.5, 11.0, 0.6);
    EntryMeta::from_plan(&p, RegimeState::Bull)
}

#[test]
fn round_trip_emits_one_trade_with_the_docs_11_arithmetic() {
    let t = samples::ts();
    let mut book = Positions::new();
    let buy = intent(
        1,
        1,
        OrderSide::Buy,
        200,
        OrderKind::Limit { px: 11.0 },
        OrderRole::Entry,
    );
    let sell = intent(2, 1, OrderSide::Sell, 200, OrderKind::Market, OrderRole::Exit);
    let m = meta();
    let r = book
        .apply_fill(&fill(1, &buy, 100, 10.0, 0.10, t), &m, ExitReason::Manual)
        .unwrap();
    assert_eq!(r.realized, Money::ZERO);
    book.apply_fill(
        &fill(2, &buy, 100, 11.0, 0.10, t.plus_minutes(1)),
        &m,
        ExitReason::Manual,
    )
    .unwrap();
    let p = book.get(SymbolId(1)).unwrap();
    assert_eq!((p.qty, p.avg_px, p.cost), (200, 10.5, usd(2_100.0)));
    assert_eq!(p.opened, t);
    book.mark(SymbolId(1), 12.0);
    book.mark(SymbolId(1), 9.0);
    book.mark(SymbolId(1), f64::NAN); // ignored
    let p = book.get(SymbolId(1)).unwrap();
    assert_eq!((p.mfe_px, p.mae_px, p.last_px), (12.0, 9.0, 9.0));
    assert_eq!(p.unrealized, usd(1_800.0 - 2_100.0));

    let first = book
        .apply_fill(
            &fill(3, &sell, 100, 12.0, 0.05, t.plus_minutes(30)),
            &m,
            ExitReason::Target,
        )
        .unwrap();
    // 1200 − 1050 cost − 0.10 entry-fee share − 0.05 fee
    assert_eq!(first.realized, usd(149.85));
    assert!(first.trade.is_none());
    let last = book
        .apply_fill(
            &fill(4, &sell, 100, 9.0, 0.05, t.plus_minutes(45)),
            &m,
            ExitReason::Stop,
        )
        .unwrap();
    let tr = last.trade.expect("position closed");
    assert!(book.get(SymbolId(1)).is_none());
    assert_eq!(tr.id, TradeId(1));
    assert_eq!(tr.qty, 200);
    assert_eq!((tr.entry_px, tr.exit_px), (10.5, 10.5));
    assert_eq!(tr.gross, Money::ZERO);
    assert_eq!(tr.fees, usd(0.30));
    assert_eq!(tr.net, usd(-0.30));
    assert_eq!(tr.net, first.realized + last.realized, "net = Σ realised");
    assert!((tr.r - (-0.30 / (200.0 * 0.5))).abs() < 1e-12);
    assert!((tr.mfe_r - 3.0).abs() < 1e-12 && (tr.mae_r - 3.0).abs() < 1e-12);
    assert_eq!(
        (tr.exit_reason, tr.hit_target, tr.hold_min),
        (ExitReason::Stop, false, 45)
    );
    assert_eq!(tr.plan, Some(PlanId(1)));
    assert_eq!(tr.bucket, BucketId::Open);
}

#[test]
fn oversell_is_refused_and_changes_nothing() {
    let t = samples::ts();
    let mut book = Positions::new();
    let buy = intent(1, 1, OrderSide::Buy, 10, OrderKind::Market, OrderRole::Entry);
    let sell = intent(2, 1, OrderSide::Sell, 11, OrderKind::Market, OrderRole::Exit);
    book.apply_fill(&fill(1, &buy, 10, 10.0, 0.0, t), &meta(), ExitReason::Manual)
        .unwrap();
    let err = book
        .apply_fill(&fill(2, &sell, 11, 10.0, 0.0, t), &meta(), ExitReason::Manual)
        .unwrap_err();
    assert_eq!(
        err,
        PortfolioError::Oversell {
            symbol: SymbolId(1),
            qty: 11,
            held: 10
        }
    );
    assert_eq!(book.get(SymbolId(1)).unwrap().qty, 10);
    let none = intent(3, 2, OrderSide::Sell, 1, OrderKind::Market, OrderRole::Exit);
    assert!(
        book.apply_fill(&fill(3, &none, 1, 10.0, 0.0, t), &meta(), ExitReason::Manual)
            .is_err()
    );
}

#[test]
fn portfolio_keeps_ledger_positions_and_buckets_in_step() {
    let pol = policy();
    let (today, next) = days();
    let t = samples::ts();
    let mut pf = Portfolio::open(usd(110_000.0), t, &pol);
    let p = plan(1, 1, 20.0, 0.5, 21.5, 0.6);
    let buy = intent(
        1,
        1,
        OrderSide::Buy,
        500,
        OrderKind::Limit { px: 20.0 },
        OrderRole::Entry,
    );
    let reserve = reservation_amount(&buy.kind, buy.qty, None, &pol).unwrap();
    assert_eq!(reserve, usd(10_000.0));
    pf.accept_entry(&buy, EntryMeta::from_plan(&p, RegimeState::Chop), reserve, t)
        .unwrap();
    let open = |pf: &Portfolio| pf.buckets().get(BucketId::Open).unwrap().clone();
    assert_eq!(open(&pf).reserved, usd(10_000.0));
    assert_eq!(open(&pf).envelope, usd(25_000.0));
    assert_eq!(pf.view(t).committed_risk(), usd(500.0 * 0.52));

    pf.apply_fill(
        &fill(1, &buy, 200, 19.95, 0.0, t.plus_minutes(1)),
        &buy,
        next,
        None,
    )
    .unwrap();
    assert_eq!(open(&pf).reserved, usd(6_000.0));
    assert_eq!(open(&pf).used, usd(3_990.0));
    assert_eq!(pf.working()[0].filled, 200);
    pf.close_entry(buy.id, t.plus_minutes(2));
    assert_eq!(pf.working().len(), 0);
    assert_eq!(pf.ledger().cash().reserved, Money::ZERO);
    assert_eq!(open(&pf).open_risk, usd(200.0 * (19.95 - 19.5)));

    pf.mark(SymbolId(1), 21.0);
    let sell = intent(
        2,
        1,
        OrderSide::Sell,
        200,
        OrderKind::Limit { px: 21.0 },
        OrderRole::TakeProfit,
    );
    let trade = pf
        .apply_fill(
            &fill(2, &sell, 200, 21.0, 0.0, t.plus_minutes(9)),
            &sell,
            next,
            None,
        )
        .unwrap()
        .expect("closed");
    assert_eq!(trade.exit_reason, ExitReason::Target);
    assert_eq!(trade.regime, RegimeState::Chop);
    assert_eq!(
        open(&pf).used,
        usd(3_990.0),
        "used does not decrease within the session"
    );
    assert_eq!(open(&pf).realized_day, usd(210.0));
    let snap = pf.snapshot(t.plus_minutes(9), &KillState::Armed);
    assert_eq!(snap.realized_day, usd(210.0));
    assert_eq!(snap.day_pnl, usd(210.0));
    assert_eq!(snap.cash.unsettled, usd(4_200.0));
    // WP-33 item 8: the unsettled proceeds by settlement day.
    assert_eq!(
        snap.pending_settlements,
        vec![artha_core::ledger::SettlementDue {
            settle_day: next,
            amount: usd(4_200.0)
        }]
    );
    assert_eq!(snap.equity, usd(110_210.0));
    assert_eq!(snap.peak_equity, usd(110_210.0));
    assert_eq!(snap.open_positions, 0);
    pf.check_invariants().unwrap();

    pf.start_session(next, t.plus_minutes(24 * 60), &pol);
    assert_eq!(pf.ledger().cash().unsettled, Money::ZERO);
    assert!(pf.pending_settlements().is_empty(), "settled at the next open");
    assert_eq!(open(&pf).used, Money::ZERO);
    assert_eq!(open(&pf).envelope, Money::from_micros(110_210_000_000 * 25 / 110));
    assert_eq!(pf.view(t).equity_at_open, usd(110_210.0));
    let _ = today;
    pf.check_invariants().unwrap();
    let kinds: Vec<LedgerKind> = pf.drain_entries().iter().map(|e| e.kind).collect();
    assert_eq!(kinds.first(), Some(&LedgerKind::Deposit));
    assert_eq!(kinds.last(), Some(&LedgerKind::Settle));
}

#[test]
fn buy_fill_without_an_accepted_entry_is_refused() {
    let pol = policy();
    let (_, next) = days();
    let mut pf = Portfolio::open(usd(10_000.0), samples::ts(), &pol);
    let buy = intent(9, 1, OrderSide::Buy, 10, OrderKind::Market, OrderRole::Entry);
    let err = pf.apply_fill(&fill(1, &buy, 10, 10.0, 0.0, samples::ts()), &buy, next, None);
    assert_eq!(err, Err(PortfolioError::UnknownEntry(IntentId(9))));
    let sell = intent(3, 1, OrderSide::Sell, 10, OrderKind::Market, OrderRole::Entry);
    let bad = pf.accept_entry(&sell, meta(), usd(1.0), samples::ts());
    assert_eq!(bad, Err(PortfolioError::InvalidEntry(IntentId(3))));
    pf.check_invariants().unwrap();
}
