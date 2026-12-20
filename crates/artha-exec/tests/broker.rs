//! Order life cycle, brackets, conservatism, halts, quantities and costs (docs/10 §2–4, §8).
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    clippy::type_complexity
)]

mod common;

use artha_core::prelude::*;
use artha_exec::{Broker, BrokerEvent, LiquidityTable, NoImpact, PaperBroker};
use common::{SYM, assert_px, bar, bracket, fills, intent, quote, t};

const HALF: f64 = 0.01;

/// A broker that has seen a quote (mid 10.00, half 0.01) at minute 0.
fn broker(cfg: ExecConfig) -> PaperBroker {
    let mut br = PaperBroker::new(cfg);
    br.on_minute(t(0), &[], &[(SYM, quote(10.0, HALF))], &NoImpact, &mut Vec::new());
    br
}

/// Runs minute `n` with one bar; returns its events.
fn step(br: &mut PaperBroker, n: i64, b: Bar) -> Vec<BrokerEvent> {
    let mut out = Vec::new();
    br.on_minute(t(n), &[(SYM, b)], &[(SYM, quote(b.c, HALF))], &NoImpact, &mut out);
    out
}

fn neutral(v: f64) -> Bar {
    bar(10.0, 10.10, 9.90, 10.05, v)
}

fn submit_bracket(br: &mut PaperBroker, qty: i64, entry: OrderKind) -> [OrderId; 3] {
    bracket(1, qty, entry, 9.80, 10.50).map(|i| br.submit(i, t(0)).id)
}

fn status(br: &PaperBroker, id: OrderId) -> (OrderStatus, i64, i64) {
    let o = br.order(id).unwrap();
    (o.status, o.intent.qty, o.filled_qty)
}

fn assert_ordered(ev: &[BrokerEvent]) {
    let ids: Vec<OrderId> = ev.iter().map(BrokerEvent::order_id).collect();
    assert!(
        ids.windows(2).all(|w| w[0] <= w[1]),
        "events not in OrderId order: {ids:?}"
    );
}

#[test]
fn ids_start_at_one_and_children_are_held() {
    let mut br = broker(ExecConfig::default());
    let [e, s, g] = submit_bracket(&mut br, 100, OrderKind::Market);
    assert_eq!([e, s, g], [OrderId(1), OrderId(2), OrderId(3)]);
    assert_eq!(status(&br, s).0, OrderStatus::Held);
    assert_eq!(status(&br, g).0, OrderStatus::Held);
    let ev = step(&mut br, 1, neutral(10_000.0));
    assert_eq!(fills(&ev)[0].id, FillId(1));
    assert_eq!(status(&br, s), (OrderStatus::New, 100, 0));
}

#[test]
fn children_track_the_parents_fills() {
    let mut br = broker(ExecConfig::default());
    let [e, s, g] = submit_bracket(&mut br, 1500, OrderKind::Market);
    let ev = step(&mut br, 1, neutral(10_000.0)); // cap 1000
    assert_ordered(&ev);
    assert_eq!(status(&br, e), (OrderStatus::PartiallyFilled, 1500, 1000));
    assert_eq!(status(&br, s), (OrderStatus::New, 1000, 0));
    assert_eq!(status(&br, g), (OrderStatus::New, 1000, 0));
    let ev = step(&mut br, 2, neutral(10_000.0));
    assert_ordered(&ev);
    assert_eq!(status(&br, e), (OrderStatus::Filled, 1500, 1500));
    assert_eq!(status(&br, s), (OrderStatus::New, 1500, 0));
    assert_eq!(status(&br, g), (OrderStatus::New, 1500, 0));
    assert_eq!(br.position(SYM), 1500);
}

#[test]
fn target_fill_cancels_the_stop() {
    let mut br = broker(ExecConfig::default());
    let [_, s, g] = submit_bracket(&mut br, 100, OrderKind::Market);
    step(&mut br, 1, neutral(10_000.0));
    let ev = step(&mut br, 2, bar(10.40, 10.55, 10.35, 10.50, 10_000.0));
    assert_ordered(&ev);
    assert_eq!(status(&br, g).0, OrderStatus::Filled);
    let stop = br.order(s).unwrap();
    assert_eq!(
        (stop.status, stop.reason.as_deref()),
        (OrderStatus::Cancelled, Some("oco"))
    );
    assert_eq!(br.position(SYM), 0);
    assert!(br.working().is_empty());
}

#[test]
fn partial_target_fill_reduces_the_stop() {
    let mut br = broker(ExecConfig::default());
    let [_, s, g] = submit_bracket(&mut br, 1000, OrderKind::Market);
    step(&mut br, 1, neutral(10_000.0));
    step(&mut br, 2, bar(10.40, 10.55, 10.35, 10.50, 5_000.0)); // cap 500
    assert_eq!(status(&br, g), (OrderStatus::PartiallyFilled, 1000, 500));
    assert_eq!(status(&br, s), (OrderStatus::New, 500, 0));
}

#[test]
fn triggered_stop_cancels_target_and_its_remainder_trades_at_market() {
    let mut br = broker(ExecConfig::default());
    let [_, s, g] = submit_bracket(&mut br, 1000, OrderKind::Market);
    step(&mut br, 1, neutral(10_000.0));
    assert!(br.triggered_stops().is_empty());
    let ev = step(&mut br, 2, bar(10.0, 10.05, 9.75, 9.90, 3_000.0)); // cap 300
    // The stop has triggered and still works: the kernel's fill check knows its remainder is a market sell.
    assert_eq!(br.triggered_stops(), vec![s]);
    assert_ordered(&ev);
    let f = fills(&ev);
    assert_eq!(f[0].qty, 300);
    // 9.7851 on the tick against the account (a sell rounds down).
    assert_px(f[0].px, 9.78, "inside stop");
    assert_eq!(status(&br, g).0, OrderStatus::Cancelled);
    // The next bar does not reach the stop: the remainder sells at market at that bar's price.
    let f = fills(&step(&mut br, 3, bar(10.20, 10.30, 10.10, 10.25, 10_000.0)));
    assert_eq!(f[0].qty, 700);
    assert_px(f[0].px, 10.19, "market remainder");
    assert_eq!(status(&br, s).0, OrderStatus::Filled);
    assert!(
        br.triggered_stops().is_empty(),
        "a filled stop is no longer working"
    );
    assert_eq!(br.position(SYM), 0);
}

#[test]
fn stop_and_target_in_one_bar_is_a_stop_whatever_the_order_ids() {
    for target_first in [false, true] {
        let mut br = broker(ExecConfig::default());
        let [e, s, g] = bracket(1, 100, OrderKind::Market, 9.80, 10.50);
        br.submit(e, t(0));
        let (s, g) = if target_first {
            let g = br.submit(g, t(0)).id;
            (br.submit(s, t(0)).id, g)
        } else {
            (br.submit(s, t(0)).id, br.submit(g, t(0)).id)
        };
        step(&mut br, 1, neutral(10_000.0));
        let ev = step(&mut br, 2, bar(10.0, 10.60, 9.70, 10.0, 10_000.0));
        let f = fills(&ev);
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].order, s);
        assert_eq!(status(&br, g).0, OrderStatus::Cancelled);
    }
}

#[test]
fn gap_through_a_stop_fills_at_the_open() {
    let mut br = broker(ExecConfig::default());
    let [_, s, _] = submit_bracket(&mut br, 100, OrderKind::Market);
    step(&mut br, 1, neutral(10_000.0));
    let f = fills(&step(&mut br, 2, bar(9.00, 9.20, 8.95, 9.10, 10_000.0)));
    assert_eq!(f[0].order, s);
    assert_px(f[0].px, 8.99, "gap fill at open − half");
}

#[test]
fn entry_and_its_stop_in_one_bar() {
    let entry_bar = bar(10.0, 10.10, 9.70, 9.90, 10_000.0);
    let mut br = broker(ExecConfig::default());
    let [_, s, g] = submit_bracket(&mut br, 100, OrderKind::Market);
    let ev = step(&mut br, 1, entry_bar);
    assert_ordered(&ev);
    let f = fills(&ev);
    assert_eq!(f.len(), 2);
    assert_eq!(f[1].order, s);
    // 9.7851 rounded down to the tick.
    assert_px(f[1].px, 9.78, "rule 2 stop");
    assert_eq!(status(&br, g).0, OrderStatus::Cancelled);
    assert_eq!(br.position(SYM), 0);
    // Switched off, the stop waits for the next bar.
    let mut br = broker(ExecConfig {
        same_bar_stop: false,
        ..ExecConfig::default()
    });
    submit_bracket(&mut br, 100, OrderKind::Market);
    assert_eq!(fills(&step(&mut br, 1, entry_bar)).len(), 1);
}

#[test]
fn entry_and_its_target_in_one_bar_does_not_fill_the_target() {
    let mut br = broker(ExecConfig::default());
    let [_, _, g] = submit_bracket(&mut br, 100, OrderKind::Market);
    let f = fills(&step(&mut br, 1, bar(10.0, 10.60, 9.95, 10.55, 10_000.0)));
    assert_eq!(f.len(), 1);
    assert_eq!(status(&br, g).0, OrderStatus::New);
    let f = fills(&step(&mut br, 2, bar(10.45, 10.60, 10.40, 10.55, 10_000.0)));
    assert_eq!(f[0].order, g);
}

#[test]
fn expiry_of_an_unfilled_entry_cancels_its_children() {
    let mut br = broker(ExecConfig::default());
    let [e, s, g] = submit_bracket(&mut br, 100, OrderKind::Limit { px: 9.50 });
    assert!(br.set_expiry(e, t(2)));
    step(&mut br, 1, neutral(10_000.0));
    assert_eq!(status(&br, e).0, OrderStatus::New);
    let ev = step(&mut br, 2, neutral(10_000.0));
    assert_ordered(&ev);
    assert_eq!(status(&br, e).0, OrderStatus::Expired);
    for c in [s, g] {
        let o = br.order(c).unwrap();
        assert_eq!(
            (o.status, o.reason.as_deref()),
            (OrderStatus::Cancelled, Some("parent expired"))
        );
    }
    assert_eq!(ev.len(), 3);
}

#[test]
fn expiry_of_a_partly_filled_entry_keeps_its_children() {
    let mut br = broker(ExecConfig::default());
    let [e, s, g] = submit_bracket(&mut br, 1500, OrderKind::Limit { px: 10.00 });
    br.set_expiry(e, t(2));
    step(&mut br, 1, bar(10.05, 10.10, 9.95, 10.02, 10_000.0)); // traded through: 1000 at 10.00
    step(&mut br, 2, neutral(10_000.0)); // l = 9.90 trades through again
    assert_eq!(status(&br, e), (OrderStatus::Filled, 1500, 1500));
    // Same again, but the second bar stays above the limit.
    let mut br = broker(ExecConfig::default());
    let [e2, s2, g2] = submit_bracket(&mut br, 1500, OrderKind::Limit { px: 10.00 });
    br.set_expiry(e2, t(2));
    step(&mut br, 1, bar(10.05, 10.10, 9.95, 10.02, 10_000.0));
    step(&mut br, 2, bar(10.05, 10.10, 10.01, 10.05, 10_000.0));
    assert_eq!(status(&br, e2), (OrderStatus::Expired, 1500, 1000));
    assert_eq!(status(&br, s2), (OrderStatus::New, 1000, 0));
    assert_eq!(status(&br, g2), (OrderStatus::New, 1000, 0));
    let _ = (s, g);
}

#[test]
fn cancelling_an_entry_cancels_held_children_through_take_events() {
    let mut br = broker(ExecConfig::default());
    let [e, s, g] = submit_bracket(&mut br, 100, OrderKind::Limit { px: 9.50 });
    let o = br.cancel(e, "user", t(0)).unwrap();
    assert_eq!(
        (o.status, o.reason.as_deref()),
        (OrderStatus::Cancelled, Some("user"))
    );
    let mut out = Vec::new();
    br.take_events(&mut out);
    let ids: Vec<OrderId> = out.iter().map(BrokerEvent::order_id).collect();
    assert_eq!(ids, vec![s, g]);
    assert!(br.working().is_empty());
    assert_eq!(br.cancel(e, "again", t(0)), None);
    assert_eq!(br.cancel(OrderId(99), "unknown", t(0)), None);
}

#[test]
fn submit_is_idempotent_by_key() {
    let mut br = broker(ExecConfig::default());
    let a = br.submit(
        intent(1, OrderSide::Buy, 100, OrderKind::Market, OrderRole::Entry),
        t(0),
    );
    let mut again = intent(7, OrderSide::Buy, 300, OrderKind::Market, OrderRole::Entry);
    again.key = a.intent.key.clone();
    let b = br.submit(again, t(0));
    assert_eq!(a, b);
    assert_eq!(br.working().len(), 1);
    let c = br.submit(
        intent(2, OrderSide::Buy, 100, OrderKind::Market, OrderRole::Entry),
        t(0),
    );
    assert_eq!(c.id, OrderId(2));
}

#[test]
fn invalid_intents_are_rejected() {
    let mut br = broker(ExecConfig::default());
    br.set_position(SYM, 200);
    let buy = |id, qty, kind| intent(id, OrderSide::Buy, qty, kind, OrderRole::Entry);
    let sell = |id, qty, kind| intent(id, OrderSide::Sell, qty, kind, OrderRole::Exit);
    let mut live = buy(5, 100, OrderKind::Market);
    live.env = Environment::Live;
    let cases = [
        buy(1, 0, OrderKind::Market),
        buy(2, 100, OrderKind::Limit { px: 10.005 }),
        buy(3, 100, OrderKind::Limit { px: -1.0 }),
        buy(
            4,
            100,
            OrderKind::StopLimit {
                stop: 10.70,
                limit: 10.65,
            },
        ),
        live,
        buy(6, 100, OrderKind::Stop { px: 10.0 }),
        sell(
            7,
            100,
            OrderKind::StopLimit {
                stop: 9.0,
                limit: 8.9,
            },
        ),
        sell(8, 201, OrderKind::Market),
    ];
    for c in cases {
        let o = br.submit(c, t(0));
        assert_eq!(o.status, OrderStatus::Rejected, "{:?}", o.intent);
        assert!(o.reason.is_some());
    }
    assert!(br.working().is_empty());
    // An OCO pair counts once against the position: 200 − 100 leaves 100 to sell.
    let mut s = sell(10, 100, OrderKind::Stop { px: 9.80 });
    let mut g = sell(11, 100, OrderKind::Limit { px: 10.50 });
    s.oco = Some(9);
    g.oco = Some(9);
    assert_eq!(br.submit(s, t(0)).status, OrderStatus::New);
    assert_eq!(br.submit(g, t(0)).status, OrderStatus::New);
    assert_eq!(
        br.submit(sell(12, 100, OrderKind::Market), t(0)).status,
        OrderStatus::New
    );
    assert_eq!(
        br.submit(sell(13, 1, OrderKind::Market), t(0)).status,
        OrderStatus::Rejected
    );
}

#[test]
fn children_of_unknown_filled_or_dead_parents() {
    let mut br = broker(ExecConfig::default());
    let [e, s, g] = bracket(1, 100, OrderKind::Market, 9.80, 10.50);
    let mut orphan = s.clone();
    orphan.key = "orphan".into();
    orphan.parent = Some(IntentId(99));
    assert_eq!(br.submit(orphan, t(0)).status, OrderStatus::Rejected);
    br.submit(e, t(0));
    step(&mut br, 1, neutral(10_000.0));
    let late = br.submit(s, t(1));
    assert_eq!((late.status, late.intent.qty), (OrderStatus::New, 100));
    // A child of a rejected parent is cancelled at once.
    let [mut e2, s2, _] = bracket(20, 100, OrderKind::Market, 9.80, 10.50);
    e2.qty = 0;
    assert_eq!(br.submit(e2, t(1)).status, OrderStatus::Rejected);
    assert_eq!(br.submit(s2, t(1)).status, OrderStatus::Cancelled);
    let _ = g;
}

#[test]
fn nothing_fills_during_a_halt_and_the_reopening_gap_is_taken() {
    let mut br = broker(ExecConfig::default());
    let [_, s, _] = submit_bracket(&mut br, 100, OrderKind::Market);
    step(&mut br, 1, neutral(10_000.0));
    let halt = Halt {
        symbol: SYM,
        start: t(1).plus_ms(30_000),
        end: None,
        code: HaltCode::Volatility,
    };
    br.on_halt(&halt);
    // A bar that would trigger the stop, inside the halt: nothing happens.
    assert!(step(&mut br, 2, bar(9.70, 9.70, 9.70, 9.70, 1_000.0)).is_empty());
    let flat = Bar {
        v: 0.0,
        n: 0,
        ..bar(9.70, 9.70, 9.70, 9.70, 0.0)
    };
    assert!(step(&mut br, 3, flat).is_empty());
    br.on_halt(&Halt {
        end: Some(t(3)),
        ..halt
    });
    // Reopening bar gaps below the stop: fill at its open.
    let f = fills(&step(&mut br, 4, bar(9.40, 9.60, 9.30, 9.50, 10_000.0)));
    assert_eq!(f[0].order, s);
    assert_px(f[0].px, 9.39, "reopening gap");
}

#[test]
fn session_close_expires_day_orders_and_carries_the_stop() {
    let mut br = broker(ExecConfig::default());
    let [_, s, g] = submit_bracket(&mut br, 100, OrderKind::Market);
    let pending = br.submit(
        intent(
            9,
            OrderSide::Buy,
            50,
            OrderKind::Limit { px: 9.00 },
            OrderRole::Entry,
        ),
        t(0),
    );
    step(&mut br, 1, neutral(10_000.0));
    let mut out = Vec::new();
    br.on_session_close(t(2), &mut out);
    assert_ordered(&out);
    assert_eq!(status(&br, s).0, OrderStatus::New);
    assert_eq!(status(&br, g).0, OrderStatus::Expired);
    assert_eq!(status(&br, pending.id).0, OrderStatus::Expired);
    assert_eq!(br.working().len(), 1);
}

#[test]
fn ioc_remainder_is_cancelled() {
    let mut br = broker(ExecConfig::default());
    let mut a = intent(1, OrderSide::Buy, 1500, OrderKind::Market, OrderRole::Entry);
    a.tif = Tif::Ioc;
    let mut b = intent(
        2,
        OrderSide::Buy,
        100,
        OrderKind::Limit { px: 9.00 },
        OrderRole::Entry,
    );
    b.tif = Tif::Ioc;
    let (a, b) = (br.submit(a, t(0)).id, br.submit(b, t(0)).id);
    let ev = step(&mut br, 1, neutral(10_000.0));
    assert_ordered(&ev);
    assert_eq!(status(&br, a), (OrderStatus::Cancelled, 1500, 1000));
    assert_eq!(status(&br, b), (OrderStatus::Cancelled, 100, 0));
}

#[test]
fn participation_cap_is_shared_in_order_id_order() {
    let mut br = broker(ExecConfig::default());
    let a = br
        .submit(
            intent(1, OrderSide::Buy, 800, OrderKind::Market, OrderRole::Entry),
            t(0),
        )
        .id;
    let b = br
        .submit(
            intent(2, OrderSide::Buy, 800, OrderKind::Market, OrderRole::Entry),
            t(0),
        )
        .id;
    let f = fills(&step(&mut br, 1, neutral(10_000.0)));
    assert_eq!((f[0].order, f[0].qty, f[1].order, f[1].qty), (a, 800, b, 200));
    let f = fills(&step(&mut br, 2, bar(10.20, 10.30, 10.10, 10.25, 10_000.0)));
    assert_eq!((f[0].order, f[0].qty), (b, 600));
    assert_px(f[0].px, 10.21, "remainder at the next bar's price");
}

#[test]
fn half_spread_comes_from_the_previous_minutes_quote() {
    let mut br = broker(ExecConfig::default()); // minute 0 quote: half 0.01
    br.submit(
        intent(1, OrderSide::Buy, 100, OrderKind::Market, OrderRole::Entry),
        t(0),
    );
    let b = neutral(10_000.0);
    let mut out = Vec::new();
    br.on_minute(
        t(1),
        &[(SYM, b)],
        &[(SYM, quote(10.0, 0.05))],
        &NoImpact,
        &mut out,
    );
    assert_px(fills(&out)[0].px, 10.01, "previous half");
}

#[test]
fn reference_prices_slippage_and_fees() {
    let cfg = ExecConfig::default();
    let mut br = broker(cfg.clone());
    let [_, _, g] = submit_bracket(&mut br, 100, OrderKind::Market);
    let entry = fills(&step(&mut br, 1, neutral(10_000.0)))[0].clone();
    assert_px(entry.ref_px, 10.0, "mid at decision");
    assert!((entry.slippage_bps - 10.0).abs() < 1e-9, "{}", entry.slippage_bps);
    assert_eq!(entry.fees, Money::ZERO);
    let exit = fills(&step(&mut br, 2, bar(10.40, 10.55, 10.35, 10.50, 10_000.0)))[0].clone();
    assert_eq!(exit.order, g);
    assert_px(exit.ref_px, 10.50, "target ref");
    assert_eq!(exit.slippage_bps, 0.0);
    assert_eq!(exit.fees, fill_fees(OrderSide::Sell, 10.50, 100, &cfg));
    // Stop: reference is the stop; a fill below it is positive slippage.
    let mut br = broker(cfg);
    submit_bracket(&mut br, 100, OrderKind::Market);
    step(&mut br, 1, neutral(10_000.0));
    let stop = fills(&step(&mut br, 2, bar(10.0, 10.05, 9.75, 9.90, 10_000.0)))[0].clone();
    assert_px(stop.ref_px, 9.80, "stop ref");
    assert!((stop.slippage_bps - (9.80 - stop.px) / 9.80 * 1e4).abs() < 1e-9);
    assert!(stop.slippage_bps > 0.0);
}

#[test]
fn impact_and_fee_rounding_against_hand_values() {
    let mut liq = LiquidityTable::default();
    liq.set(SYM, 0.03, 400_000.0);
    let mut br = PaperBroker::new(ExecConfig::default());
    br.on_minute(t(0), &[], &[(SYM, quote(20.0, HALF))], &liq, &mut Vec::new());
    br.submit(
        intent(1, OrderSide::Buy, 1000, OrderKind::Market, OrderRole::Entry),
        t(0),
    );
    let mut out = Vec::new();
    let b = bar(20.0, 20.20, 19.90, 20.10, 20_000.0);
    br.on_minute(t(1), &[(SYM, b)], &[(SYM, quote(20.1, HALF))], &liq, &mut out);
    // imp = 0.7 × 0.03 × √(1000 / 400 000) × 20 = 0.021; 20.031 rounded up to the tick for a buy.
    assert_px(fills(&out)[0].px, 20.04, "impact");
    // Fee of selling 333 at 10.01: 27.80 × 3333.33 / 1e6 = 0.092666574, TAF 0.055278 → 0.147945 rounded up.
    let mut br = broker(ExecConfig::default());
    br.set_position(SYM, 333);
    br.submit(
        intent(
            1,
            OrderSide::Sell,
            333,
            OrderKind::Limit { px: 10.01 },
            OrderRole::Exit,
        ),
        t(0),
    );
    let f = fills(&step(&mut br, 1, bar(10.0, 10.05, 9.95, 10.0, 10_000.0)));
    assert_px(f[0].px, 10.01, "sell limit");
    assert_eq!(f[0].fees, Money(147_945));
}
