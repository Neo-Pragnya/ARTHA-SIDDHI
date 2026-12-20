//! docs/10 §3 as a table: one row per rule, each checked through the paper broker.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    clippy::type_complexity
)]

mod common;

use artha_core::prelude::*;
use artha_exec::rules::to_tick;
use artha_exec::{Broker, LiquidityLookup, LiquidityTable, NoImpact, PaperBroker};
use common::{SYM, assert_px, bar, fills, intent, quote, t};

use OrderKind::{Limit, Market, Stop, StopLimit};
use OrderRole::{Entry, Exit, StopLoss, TakeProfit};
use OrderSide::{Buy, Sell};

const HALF: f64 = 0.01;
/// imp = 0.7 × 0.02 × √(100 / 1e6) × o = 0.00014 × o.
const SIGMA: f64 = 0.02;
const ADV: f64 = 1_000_000.0;

#[derive(Clone, Copy, Default)]
enum Pre {
    #[default]
    None,
    CreatedThisStep,
    Halted,
}

struct Row {
    name: &'static str,
    side: OrderSide,
    qty: i64,
    kind: OrderKind,
    role: OrderRole,
    bar: Bar,
    impact: bool,
    pre: Pre,
    /// Expected `(qty, px)` on the first bar after creation.
    want: Option<(i64, f64)>,
    /// A following bar and its expected fill (resting stop-limits).
    next: Option<(Bar, Option<(i64, f64)>)>,
}

fn row(
    name: &'static str,
    side: OrderSide,
    kind: OrderKind,
    role: OrderRole,
    bar: Bar,
    want: Option<f64>,
) -> Row {
    Row {
        name,
        side,
        qty: 100,
        kind,
        role,
        bar,
        impact: false,
        pre: Pre::None,
        want: want.map(|p| (100, p)),
        next: None,
    }
}

fn rows() -> Vec<Row> {
    let v = 10_000.0;
    let b = |o, h, l, c| bar(o, h, l, c, v);
    let lim_b = Limit { px: 10.00 };
    let lim_s = Limit { px: 10.50 };
    let stop = Stop { px: 9.80 };
    let sl = StopLimit {
        stop: 10.60,
        limit: 10.65,
    };
    let empty = Bar {
        o: 10.0,
        h: 10.0,
        l: 10.0,
        c: 10.0,
        v: 0.0,
        vwap: 10.0,
        n: 0,
        ..b(10.0, 10.0, 10.0, 10.0)
    };
    vec![
        // No fill when …
        Row {
            pre: Pre::CreatedThisStep,
            ..row(
                "none: created at this step",
                Buy,
                Market,
                Entry,
                b(10.0, 10.1, 9.9, 10.0),
                None,
            )
        },
        Row {
            pre: Pre::Halted,
            ..row(
                "none: symbol halted",
                Buy,
                Market,
                Entry,
                b(10.0, 10.1, 9.9, 10.0),
                None,
            )
        },
        row("none: bar has n = 0", Buy, Market, Entry, empty, None),
        row(
            "none: cap = 0",
            Buy,
            Market,
            Entry,
            bar(10.0, 10.1, 9.9, 10.0, 5.0),
            None,
        ),
        // §3.1 market
        row(
            "market buy: o + half",
            Buy,
            Market,
            Entry,
            b(10.0, 10.1, 9.9, 10.0),
            Some(10.01),
        ),
        Row {
            impact: true,
            ..row(
                "market buy: o + half + imp",
                Buy,
                Market,
                Entry,
                b(10.0, 10.1, 9.9, 10.0),
                Some(10.0114),
            )
        },
        row(
            "market buy: capped at h",
            Buy,
            Market,
            Entry,
            b(10.0, 10.0, 9.9, 9.95),
            Some(10.00),
        ),
        row(
            "market sell: o − half",
            Sell,
            Market,
            Exit,
            b(10.0, 10.1, 9.9, 10.0),
            Some(9.99),
        ),
        Row {
            impact: true,
            ..row(
                "market sell: o − half − imp",
                Sell,
                Market,
                Exit,
                b(10.0, 10.1, 9.9, 10.0),
                Some(9.9886),
            )
        },
        row(
            "market sell: floored at l",
            Sell,
            Market,
            Exit,
            b(10.0, 10.1, 10.0, 10.05),
            Some(10.00),
        ),
        // §3.2 limit buy at 10.00
        row(
            "limit buy: marketable at the open",
            Buy,
            lim_b,
            Entry,
            b(9.98, 10.05, 9.95, 10.0),
            Some(9.99),
        ),
        Row {
            impact: true,
            ..row(
                "limit buy: marketable, impact capped at L",
                Buy,
                lim_b,
                Entry,
                b(9.99, 10.05, 9.95, 10.0),
                Some(10.00),
            )
        },
        row(
            "limit buy: traded through",
            Buy,
            lim_b,
            Entry,
            b(10.05, 10.10, 9.99, 10.02),
            Some(10.00),
        ),
        row(
            "limit buy: touch only",
            Buy,
            lim_b,
            Entry,
            b(10.05, 10.10, 10.00, 10.02),
            None,
        ),
        row(
            "limit buy: no trade at L",
            Buy,
            lim_b,
            Entry,
            b(10.05, 10.10, 10.02, 10.04),
            None,
        ),
        // §3.2 limit sell (take-profit) at 10.50
        row(
            "limit sell: gap above",
            Sell,
            lim_s,
            TakeProfit,
            b(10.60, 10.70, 10.55, 10.65),
            Some(10.50),
        ),
        row(
            "limit sell: traded through",
            Sell,
            lim_s,
            TakeProfit,
            b(10.40, 10.51, 10.35, 10.45),
            Some(10.50),
        ),
        row(
            "limit sell: touch only",
            Sell,
            lim_s,
            TakeProfit,
            b(10.40, 10.50, 10.35, 10.45),
            None,
        ),
        // §3.3 stop-loss sell at 9.80
        row(
            "stop: gap through fills at the open",
            Sell,
            stop,
            StopLoss,
            b(9.70, 9.75, 9.60, 9.70),
            Some(9.69),
        ),
        row(
            "stop: gap through floored at l",
            Sell,
            stop,
            StopLoss,
            b(9.70, 9.80, 9.70, 9.75),
            Some(9.70),
        ),
        row(
            "stop: triggered inside the bar",
            Sell,
            stop,
            StopLoss,
            b(10.00, 10.05, 9.75, 9.90),
            Some(9.80 - 0.01 - 0.0049),
        ),
        row(
            "stop: inside, floored at l",
            Sell,
            stop,
            StopLoss,
            b(10.00, 10.05, 9.79, 9.90),
            Some(9.79),
        ),
        row(
            "stop: not reached",
            Sell,
            stop,
            StopLoss,
            b(10.00, 10.05, 9.81, 9.90),
            None,
        ),
        // §3.4 stop-limit buy, trigger 10.60, limit 10.65
        row(
            "stop-limit: opens through",
            Buy,
            sl,
            Entry,
            b(10.62, 10.70, 10.58, 10.66),
            Some(10.63),
        ),
        Row {
            next: Some((b(10.70, 10.72, 10.60, 10.62), Some((100, 10.65)))),
            ..row(
                "stop-limit: opens beyond the limit, rests at L",
                Buy,
                sl,
                Entry,
                b(10.70, 10.80, 10.66, 10.75),
                None,
            )
        },
        row(
            "stop-limit: triggered inside the bar",
            Buy,
            sl,
            Entry,
            b(10.50, 10.70, 10.45, 10.66),
            Some(10.61),
        ),
        Row {
            next: Some((b(10.62, 10.70, 10.58, 10.65), Some((100, 10.63)))),
            ..row(
                "stop-limit: inside but T + half > h, rests at L",
                Buy,
                sl,
                Entry,
                b(10.50, 10.60, 10.45, 10.58),
                None,
            )
        },
        row(
            "stop-limit: not triggered",
            Buy,
            sl,
            Entry,
            b(10.50, 10.59, 10.45, 10.55),
            None,
        ),
        // §3.6 participation
        Row {
            qty: 1500,
            want: Some((1000, 10.01)),
            ..row(
                "market buy: capped by participation",
                Buy,
                Market,
                Entry,
                b(10.0, 10.1, 9.9, 10.0),
                None,
            )
        },
    ]
}

fn run_row(r: &Row) {
    let mut liq = LiquidityTable::default();
    if r.impact {
        liq.set(SYM, SIGMA, ADV);
    }
    let liq: &dyn LiquidityLookup = if r.impact { &liq } else { &NoImpact };
    let mut br = PaperBroker::new(ExecConfig::default());
    br.set_position(SYM, 1_000);
    let mut out = Vec::new();
    br.on_minute(t(0), &[], &[(SYM, quote(10.0, HALF))], liq, &mut out);
    let created = if matches!(r.pre, Pre::CreatedThisStep) {
        t(1)
    } else {
        t(0)
    };
    if matches!(r.pre, Pre::Halted) {
        br.on_halt(&Halt {
            symbol: SYM,
            start: t(0),
            end: None,
            code: HaltCode::Volatility,
        });
    }
    let order = br.submit(intent(1, r.side, r.qty, r.kind, r.role), created);
    assert_eq!(order.status, OrderStatus::New, "{}: {:?}", r.name, order.reason);
    br.on_minute(
        t(1),
        &[(SYM, r.bar)],
        &[(SYM, quote(r.bar.c, HALF))],
        liq,
        &mut out,
    );
    check(r.name, &fills(&out), r.want);
    if let Some((next, want)) = r.next {
        out.clear();
        br.on_minute(t(2), &[(SYM, next)], &[(SYM, quote(next.c, HALF))], liq, &mut out);
        check(r.name, &fills(&out), want);
    }
}

fn check(name: &str, fills: &[Fill], want: Option<(i64, f64)>) {
    match want {
        None => assert!(fills.is_empty(), "{name}: unexpected fill {fills:?}"),
        Some((qty, px)) => {
            assert_eq!(fills.len(), 1, "{name}: {fills:?}");
            assert_eq!(fills[0].qty, qty, "{name}");
            // The table states the formula price; the fill is that price on the tick against the account.
            assert_px(fills[0].px, to_tick(fills[0].side, px), name);
        }
    }
}

#[test]
fn every_rule_of_section_3() {
    let rows = rows();
    assert!(rows.len() >= 29);
    for r in &rows {
        run_row(r);
    }
}
