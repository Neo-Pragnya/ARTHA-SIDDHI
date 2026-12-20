//! Builders shared by the integration tests.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

use artha_core::prelude::*;
use artha_core::samples;
use artha_exec::BrokerEvent;

/// The symbol every test trades.
pub const SYM: SymbolId = SymbolId(1);

/// Minute close number `n` of the test session.
pub fn t(n: i64) -> Ts {
    samples::ts().plus_minutes(n)
}

/// A valid bar with `n = 10` trades.
pub fn bar(o: f64, h: f64, l: f64, c: f64, v: f64) -> Bar {
    let vwap = f64::midpoint(h, l);
    Bar {
        o,
        h,
        l,
        c,
        v,
        vwap,
        n: 10,
        ..samples::bar()
    }
}

/// A quote with half-spread `half` around `mid`.
pub fn quote(mid: f64, half: f64) -> Quote {
    Quote {
        bid: mid - half,
        ask: mid + half,
        ..samples::quote()
    }
}

/// An intent with no parent and no OCO group.
pub fn intent(id: u64, side: OrderSide, qty: i64, kind: OrderKind, role: OrderRole) -> OrderIntent {
    OrderIntent {
        id: IntentId(id),
        key: format!("run_aaaaaaaaaaab:m:{id}"),
        plan: None,
        decision: DecisionId(id),
        symbol: SYM,
        side,
        qty,
        kind,
        tif: Tif::Day,
        role,
        parent: None,
        oco: None,
        env: Environment::Paper,
        created: t(0),
        client_ref: None,
    }
}

/// The three intents of a long bracket: entry (id `base`), stop and target children sharing OCO group `base`.
pub fn bracket(base: u64, qty: i64, entry: OrderKind, stop: f64, target: f64) -> [OrderIntent; 3] {
    let e = intent(base, OrderSide::Buy, qty, entry, OrderRole::Entry);
    let mut s = intent(
        base + 1,
        OrderSide::Sell,
        qty,
        OrderKind::Stop { px: stop },
        OrderRole::StopLoss,
    );
    let mut g = intent(
        base + 2,
        OrderSide::Sell,
        qty,
        OrderKind::Limit { px: target },
        OrderRole::TakeProfit,
    );
    for c in [&mut s, &mut g] {
        c.parent = Some(IntentId(base));
        c.oco = Some(base);
    }
    [e, s, g]
}

/// The fills in a list of events.
pub fn fills(ev: &[BrokerEvent]) -> Vec<Fill> {
    ev.iter()
        .filter_map(|e| match e {
            BrokerEvent::Filled(f) => Some(f.clone()),
            BrokerEvent::Updated(_) => None,
        })
        .collect()
}

/// Asserts two prices agree to 1e-9 dollars.
pub fn assert_px(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-9, "{what}: got {got}, want {want}");
}
