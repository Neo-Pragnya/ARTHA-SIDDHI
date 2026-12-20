//! Property tests of docs/10 §8 over random bars and orders.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    clippy::type_complexity
)]

mod common;

use artha_core::money::tick_size;
use artha_core::prelude::*;
use artha_exec::{Broker, BrokerEvent, NoImpact, PaperBroker, rules::PX_EPS};
use common::{bar, intent, quote, t};
use proptest::prelude::*;
use std::collections::BTreeMap;

const SYMS: [SymbolId; 2] = [SymbolId(1), SymbolId(2)];

fn cents(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// A bar from `(open, close move, up wick, down wick, volume, empty)`.
fn make_bar(prev: f64, g: (f64, f64, f64, f64, f64, bool)) -> Bar {
    let (gap, mv, up, dn, v, empty) = g;
    let o = cents((prev + gap).max(1.0));
    if empty {
        return Bar {
            v: 0.0,
            n: 0,
            ..bar(o, o, o, o, 0.0)
        };
    }
    let c = cents((o + mv).max(1.0));
    let h = cents(o.max(c) + up);
    let l = cents((o.min(c) - dn).max(0.5));
    bar(o, h, l, c, v)
}

fn bar_gen() -> impl Strategy<Value = (f64, f64, f64, f64, f64, bool)> {
    (
        -0.3..0.3f64,
        -0.3..0.3f64,
        0.0..0.3f64,
        0.0..0.3f64,
        0.0..20_000.0f64,
        prop::bool::weighted(0.1),
    )
}

/// `(symbol index, side buy?, kind selector, price offset in cents, qty, bracket?, ioc?)`.
type OrderGen = (usize, bool, u8, i32, i64, bool, bool);

fn order_gen() -> impl Strategy<Value = OrderGen> {
    (
        0..2usize,
        prop::bool::ANY,
        0..3u8,
        -40..40i32,
        1..3000i64,
        prop::bool::weighted(0.4),
        prop::bool::weighted(0.1),
    )
}

fn build(id: u64, last: f64, g: OrderGen) -> Vec<OrderIntent> {
    let (s, buy, k, off, qty, is_bracket, ioc) = g;
    let px = cents((last + f64::from(off) / 100.0).max(1.0));
    let side = if buy { OrderSide::Buy } else { OrderSide::Sell };
    let kind = match (buy, k) {
        (_, 0) => OrderKind::Market,
        (_, 1) => OrderKind::Limit { px },
        (true, _) => OrderKind::StopLimit {
            stop: px,
            limit: cents(px + 0.05),
        },
        (false, _) => OrderKind::Stop { px },
    };
    let role = if buy { OrderRole::Entry } else { OrderRole::Exit };
    let mut e = intent(id, side, qty, kind, role);
    e.symbol = SYMS[s];
    if ioc {
        e.tif = Tif::Ioc;
    }
    if !(buy && is_bracket) {
        return vec![e];
    }
    let mut st = intent(
        id + 1,
        OrderSide::Sell,
        qty,
        OrderKind::Stop {
            px: cents((last - 0.2).max(1.0)),
        },
        OrderRole::StopLoss,
    );
    let mut tp = intent(
        id + 2,
        OrderSide::Sell,
        qty,
        OrderKind::Limit {
            px: cents(last + 0.2),
        },
        OrderRole::TakeProfit,
    );
    for c in [&mut st, &mut tp] {
        c.symbol = SYMS[s];
        c.parent = Some(IntentId(id));
        c.oco = Some(id);
    }
    vec![e, st, tp]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, ..ProptestConfig::default() })]

    #[test]
    fn fills_respect_the_rules(
        steps in prop::collection::vec((prop::collection::vec(bar_gen(), 2), prop::collection::vec(order_gen(), 0..3)), 1..40),
        same_bar_stop in prop::bool::ANY,
    ) {
        let cfg = ExecConfig { same_bar_stop, ..ExecConfig::default() };
        let mut br = PaperBroker::new(cfg.clone());
        for s in SYMS {
            br.set_position(s, 2_000);
        }
        let mut last = [10.0, 10.0];
        let mut next_intent = 1u64;
        let mut bars_at: BTreeMap<(Ts, SymbolId), Bar> = BTreeMap::new();
        let mut filled: BTreeMap<OrderId, i64> = BTreeMap::new();
        let mut all_fills = Vec::new();
        let mut out = Vec::new();
        br.on_minute(t(0), &[], &[(SYMS[0], quote(10.0, 0.01)), (SYMS[1], quote(10.0, 0.01))], &NoImpact, &mut out);
        for (n, (bgs, ogs)) in steps.into_iter().enumerate() {
            let now = t(n as i64);
            for g in ogs {
                let i = g.0;
                for it in build(next_intent, last[i], g) {
                    br.submit(it, now);
                }
                next_intent += 3;
            }
            br.take_events(&mut Vec::new());
            let ts = t(n as i64 + 1);
            let mut bars = Vec::new();
            let mut quotes = Vec::new();
            for (k, s) in SYMS.iter().enumerate() {
                let b = make_bar(last[k], bgs[k]);
                last[k] = b.c;
                bars_at.insert((ts, *s), b);
                bars.push((*s, b));
                quotes.push((*s, quote(b.c, 0.01)));
            }
            out.clear();
            br.on_minute(ts, &bars, &quotes, &NoImpact, &mut out);
            let ids: Vec<OrderId> = out.iter().map(BrokerEvent::order_id).collect();
            prop_assert!(ids.windows(2).all(|w| w[0] <= w[1]), "order: {:?}", ids);
            let mut per_sym: BTreeMap<SymbolId, i64> = BTreeMap::new();
            for e in &out {
                let BrokerEvent::Filled(f) = e else { continue };
                let o = br.order(f.order).unwrap();
                let b = bars_at[&(f.ts, f.symbol)];
                prop_assert!(f.ts > o.created, "fill in the creation step");
                prop_assert!(f.qty > 0);
                let ticks = f.px / tick_size(f.px);
                prop_assert!((ticks - ticks.round()).abs() < 1e-6, "fill {} off the tick", f.px);
                *per_sym.entry(f.symbol).or_insert(0) += f.qty;
                *filled.entry(f.order).or_insert(0) += f.qty;
                prop_assert!(filled[&f.order] <= o.intent.qty, "overfilled {:?}", o);
                match (f.side, o.intent.kind) {
                    (OrderSide::Buy, kind) => {
                        prop_assert!(f.px >= b.l - PX_EPS && f.px <= b.h + PX_EPS, "buy {} outside [{}, {}]", f.px, b.l, b.h);
                        if let OrderKind::Limit { px } | OrderKind::StopLimit { limit: px, .. } = kind {
                            prop_assert!(f.px <= px + PX_EPS, "buy {} above limit {}", f.px, px);
                        }
                    }
                    (OrderSide::Sell, OrderKind::Stop { px }) => {
                        // Above the stop only as the market remainder of a stop triggered earlier.
                        let earlier = bars_at
                            .range((o.created, f.symbol)..(f.ts, f.symbol))
                            .any(|((bt, s), eb)| *bt > o.created && *s == f.symbol && eb.n > 0 && eb.l <= px + PX_EPS);
                        prop_assert!(f.px <= px + PX_EPS || earlier, "stop {} above {}", f.px, px);
                        prop_assert!(f.px >= b.l - PX_EPS && f.px <= b.h + PX_EPS);
                    }
                    (OrderSide::Sell, OrderKind::Limit { px }) => prop_assert!(f.px >= px - PX_EPS),
                    (OrderSide::Sell, _) => prop_assert!(f.px >= b.l - PX_EPS && f.px <= b.h + PX_EPS),
                }
                all_fills.push(f.clone());
            }
            for (s, q) in per_sym {
                let cap = (cfg.max_participation * bars_at[&(ts, s)].v).floor() as i64;
                prop_assert!(q <= cap, "symbol {} filled {} over cap {}", s, q, cap);
            }
        }
        // Total filled over an order's life equals its final filled_qty.
        for (id, q) in &filled {
            prop_assert_eq!(br.order(*id).unwrap().filled_qty, *q);
        }
        for o in br.working().iter().chain(br.finished()) {
            prop_assert_eq!(o.filled_qty, filled.get(&o.id).copied().unwrap_or(0));
        }
        // Fill ids are consecutive from 1.
        for (k, f) in all_fills.iter().enumerate() {
            prop_assert_eq!(f.id, FillId(k as u64 + 1));
        }
    }
}
