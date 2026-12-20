//! Ledger: reservations, fills, fees, T+1 settlement, replay (docs/09 §2), with a property test
//! over random operation sequences.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{Ledger, LedgerError, replay};
use common::{days, fill, intent};
use proptest::prelude::*;

use LedgerKind as K;

fn usd(x: f64) -> Money {
    Money::from_dollars(x)
}

#[test]
fn open_deposits_settled_cash() {
    let mut l = Ledger::open(usd(100_000.0), samples::ts());
    assert_eq!(l.cash().settled, usd(100_000.0));
    let e = l.drain_entries();
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].kind, LedgerKind::Deposit);
    assert_eq!(e[0].seq, 1);
    assert!(l.drain_entries().is_empty(), "drain returns only new entries");
    l.check_invariants().unwrap();
}

#[test]
fn reservation_beyond_settled_is_refused_and_changes_nothing() {
    let mut l = Ledger::open(usd(1_000.0), samples::ts());
    l.reserve(IntentId(1), usd(600.0), samples::ts()).unwrap();
    let before = l.cash();
    let err = l.reserve(IntentId(2), usd(500.0), samples::ts()).unwrap_err();
    assert_eq!(
        err,
        LedgerError::InsufficientCash {
            need: usd(500.0),
            available: usd(400.0)
        }
    );
    assert_eq!(l.cash(), before);
    assert!(matches!(
        l.reserve(IntentId(1), usd(1.0), samples::ts()),
        Err(LedgerError::DuplicateReservation(_))
    ));
    assert!(matches!(
        l.reserve(IntentId(3), Money::ZERO, samples::ts()),
        Err(LedgerError::NonPositive(_))
    ));
    l.check_invariants().unwrap();
}

#[test]
fn buy_fills_release_their_share_then_pay_cost_and_fee() {
    let (_, next) = days();
    let t = samples::ts();
    let mut l = Ledger::open(usd(10_000.0), t);
    let buy = intent(
        1,
        1,
        OrderSide::Buy,
        100,
        OrderKind::Limit { px: 20.0 },
        OrderRole::Entry,
    );
    l.reserve(buy.id, usd(2_000.0), t).unwrap();
    l.apply_fill(&fill(1, &buy, 40, 19.9, 0.25, t), &buy, next);
    let c = l.cash();
    assert_eq!(c.reserved, usd(1_200.0), "40% of the reservation released");
    assert_eq!(c.settled, usd(10_000.0 - 796.0 - 0.25));
    assert_eq!(l.reserved_for(buy.id), usd(1_200.0));
    l.apply_fill(&fill(2, &buy, 60, 20.0, 0.0, t), &buy, next);
    assert_eq!(
        l.cash().reserved,
        Money::ZERO,
        "a complete fill releases the rest"
    );
    let kinds: Vec<LedgerKind> = l.entries().iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            K::Deposit,
            K::Reserve,
            K::Release,
            K::Buy,
            K::Fee,
            K::Release,
            K::Buy
        ]
    );
    l.check_invariants().unwrap();
}

#[test]
fn cancel_releases_what_remains() {
    let (_, next) = days();
    let t = samples::ts();
    let mut l = Ledger::open(usd(10_000.0), t);
    let buy = intent(
        7,
        1,
        OrderSide::Buy,
        100,
        OrderKind::Limit { px: 10.0 },
        OrderRole::Entry,
    );
    l.reserve(buy.id, usd(1_000.0), t).unwrap();
    l.apply_fill(&fill(1, &buy, 30, 10.0, 0.0, t), &buy, next);
    l.release(buy.id, t);
    l.release(buy.id, t); // a second release is a no-op
    assert_eq!(l.cash().reserved, Money::ZERO);
    assert_eq!(l.cash().settled, usd(9_700.0));
    l.check_invariants().unwrap();
}

#[test]
fn sale_proceeds_settle_on_the_next_session_only() {
    let (today, next) = days();
    let t = samples::ts();
    let mut l = Ledger::open(usd(1_000.0), t);
    let sell = intent(2, 1, OrderSide::Sell, 10, OrderKind::Market, OrderRole::Exit);
    l.apply_fill(&fill(3, &sell, 10, 50.0, 0.01, t), &sell, next);
    assert_eq!(l.cash().unsettled, usd(499.99), "fees netted from proceeds");
    assert_eq!(l.cash().available(), usd(1_000.0), "not spendable the same day");
    l.settle(today, t);
    assert_eq!(l.cash().unsettled, usd(499.99), "not due today");
    l.settle(next, t.plus_minutes(24 * 60));
    assert_eq!(l.cash().unsettled, Money::ZERO);
    assert_eq!(l.cash().settled, usd(1_499.99));
    let last = l.entries().last().unwrap();
    assert_eq!((last.kind, last.settles_on), (LedgerKind::Settle, Some(next)));
    assert_eq!(replay(l.entries()).unwrap(), l.cash());
    l.check_invariants().unwrap();
}

#[test]
fn replay_detects_a_tampered_entry() {
    let mut l = Ledger::open(usd(1_000.0), samples::ts());
    l.reserve(IntentId(1), usd(10.0), samples::ts()).unwrap();
    let mut entries = l.entries().to_vec();
    entries[1].d_reserved = usd(11.0);
    assert!(replay(&entries).is_err());
}

/// One random ledger operation.
#[derive(Debug, Clone)]
enum Op {
    Reserve {
        qty: i64,
        px_cents: i64,
    },
    Fill {
        pick: usize,
        frac: u8,
        px_off_cents: i64,
    },
    Cancel {
        pick: usize,
    },
    Sell {
        qty: i64,
        px_cents: i64,
    },
    NextSession,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (1i64..400, 100i64..10_000).prop_map(|(qty, px_cents)| Op::Reserve { qty, px_cents }),
        4 => (any::<usize>(), 1u8..=100, 0i64..50).prop_map(|(pick, frac, px_off_cents)| Op::Fill { pick, frac, px_off_cents }),
        1 => any::<usize>().prop_map(|pick| Op::Cancel { pick }),
        2 => (1i64..300, 100i64..10_000).prop_map(|(qty, px_cents)| Op::Sell { qty, px_cents }),
        1 => Just(Op::NextSession),
    ]
}

/// A working buy in the model: intent, limit price, filled so far.
struct Working {
    intent: OrderIntent,
    px_cents: i64,
    filled: i64,
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]
    #[test]
    fn ledger_invariants_hold_after_every_operation(ops in proptest::collection::vec(op(), 1..60)) {
        let cal = UsEquityCalendar;
        let (mut today, _) = days();
        let mut t = samples::ts();
        let mut l = Ledger::open(usd(50_000.0), t);
        let mut working: Vec<Working> = Vec::new();
        let (mut next_id, mut fill_id) = (1u64, 1u64);
        for op in ops {
            t = t.plus_minutes(1);
            match op {
                Op::Reserve { qty, px_cents } => {
                    let px = px_cents as f64 / 100.0;
                    let i = intent(next_id, 1, OrderSide::Buy, qty, OrderKind::Limit { px }, OrderRole::Entry);
                    next_id += 1;
                    let amount = Money::notional(px, qty);
                    let before = l.cash();
                    if l.reserve(i.id, amount, t).is_ok() {
                        working.push(Working { intent: i, px_cents, filled: 0 });
                    } else {
                        prop_assert_eq!(l.cash(), before);
                    }
                }
                Op::Fill { pick, frac, px_off_cents } if !working.is_empty() => {
                    let k = pick % working.len();
                    let w = &mut working[k];
                    let left = w.intent.qty - w.filled;
                    let q = (left * i64::from(frac) / 100).max(1);
                    // A limit buy never fills above its limit.
                    let px = (w.px_cents - px_off_cents).max(1) as f64 / 100.0;
                    let f = fill(fill_id, &w.intent, q, px, 0.0, t);
                    fill_id += 1;
                    l.apply_fill(&f, &w.intent, cal.next_trading_day(today));
                    w.filled += q;
                    if w.filled >= w.intent.qty {
                        working.remove(k);
                    }
                }
                Op::Cancel { pick } if !working.is_empty() => {
                    let w = working.remove(pick % working.len());
                    l.release(w.intent.id, t);
                }
                Op::Sell { qty, px_cents } => {
                    let i = intent(next_id, 2, OrderSide::Sell, qty, OrderKind::Market, OrderRole::Exit);
                    next_id += 1;
                    let px = px_cents as f64 / 100.0;
                    let fee = fill_fees(OrderSide::Sell, px, qty, &ExecConfig::default());
                    let mut f = fill(fill_id, &i, qty, px, 0.0, t);
                    f.fees = fee;
                    fill_id += 1;
                    l.apply_fill(&f, &i, cal.next_trading_day(today));
                }
                Op::NextSession => {
                    today = cal.next_trading_day(today);
                    l.settle(today, t);
                    prop_assert!(l.pending().iter().all(|p| p.settles_on > today));
                }
                _ => {}
            }
            prop_assert!(l.check_invariants().is_ok(), "{:?}", l.check_invariants());
            for w in &working {
                prop_assert!(l.reserved_for(w.intent.id) >= Money::ZERO);
            }
        }
        prop_assert_eq!(replay(l.entries()).unwrap(), l.cash());
    }
}

proptest! {
    /// docs/10 §3, docs/09 §2: the ledger charges a fill exactly at the price the fill states.
    /// Settled plus unsettled cash moves by `−(qty × px) − fees` for a buy and `qty × px − fees` for a sell,
    /// to the micro-dollar, with `px` any tick-aligned price.
    #[test]
    fn cash_moves_by_qty_times_the_fill_price_and_fees(
        ticks in 100_i64..50_000, qty in 1_i64..2_000, fee_micros in 0_i64..5_000_000, sell in any::<bool>(),
    ) {
        let px = ticks as f64 / 100.0;
        let (_, next) = days();
        let t = samples::ts();
        let mut l = Ledger::open(usd(10_000_000.0), t);
        let side = if sell { OrderSide::Sell } else { OrderSide::Buy };
        let it = intent(1, 1, side, qty, OrderKind::Limit { px }, OrderRole::Entry);
        if !sell {
            l.reserve(it.id, Money::from_micros(ticks * 10_000 * qty + fee_micros), t).unwrap();
        }
        let mut f = fill(1, &it, qty, px, 0.0, t);
        f.fees = Money::from_micros(fee_micros);
        let before = l.entries().len();
        l.apply_fill(&f, &it, next);
        let moved: i64 = l.entries()[before..]
            .iter()
            .map(|e| e.d_settled.micros() + e.d_unsettled.micros())
            .sum();
        let notional = ticks * 10_000 * qty;
        let want = if sell { notional - fee_micros } else { -notional - fee_micros };
        prop_assert_eq!(moved, want);
    }
}
