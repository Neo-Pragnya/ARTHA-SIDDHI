//! Unit cases: rules the kernel cannot be brought to from configuration and scripts, worked through
//! on constructed inputs by the crate that owns the rule. Each function returns rows of worked
//! numbers that the case's `[[expect]]` (kind `unit`) are matched against; `artha case run` prints
//! them. The case file says why it is not a run (`why_unit`).

use super::rows::Row;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::config::Policy;
use artha_core::ids::{RunId, SymbolId};
use artha_core::market::Quote;
use artha_core::money::Money;
use artha_core::order::{OrderKind, OrderSide};
use artha_core::risk::RiskDecision;
use artha_core::run::{Environment, RunMode};
use artha_core::time::{BucketId, MINUTE_MS, Session, TradingDay};
use artha_portfolio::Portfolio;
use artha_risk::{GateInput, GateState, GateSubject, ManualEntry, MarketView, evaluate};
use serde_json::json;

/// A registered unit function.
pub type UnitFn = fn() -> Vec<Row>;

/// The registered functions, by name.
pub const REGISTRY: &[(&str, UnitFn)] = &[
    ("environment_refused", environment_refused),
    ("duplicate_intent", duplicate_intent),
    ("same_bar", same_bar),
    ("sizing_zero", sizing_zero),
    ("playbook_offset", playbook_offset),
    ("deflated_sharpe", deflated_sharpe),
];

/// The function registered under `name`.
pub fn lookup(name: &str) -> Option<UnitFn> {
    REGISTRY.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

fn row(v: serde_json::Value) -> Row {
    match v {
        serde_json::Value::Object(m) => m,
        _ => Row::new(),
    }
}

fn decision_row(step: &str, d: &RiskDecision) -> Row {
    let failed: Vec<String> = d.failed().iter().map(super::rows::wire).collect();
    let mut check = serde_json::Map::new();
    for c in &d.checks {
        check.insert(
            super::rows::wire(&c.code),
            json!({ "passed": c.passed, "value": c.value, "limit": c.limit }),
        );
    }
    row(json!({ "step": step, "approved": d.approved, "failed": failed, "check": check }))
}

/// The gate on a $100,000 flat account at 10:00 on 2025-01-02, a quote of $49.99 / $50.01, and a
/// manual market buy of 100 shares of symbol 3 with a stop at $49.00.
fn gate(env: Environment, key: &str, state: &mut GateState) -> RiskDecision {
    let policy = Policy::default();
    let (universe, _) = artha_market::universe::build(7, 12);
    let day = TradingDay::from_ymd(2025, 1, 2).unwrap_or_else(crate::state::default_start_day);
    let bounds = UsEquityCalendar.session_bounds(day);
    let now = bounds.open.plus_ms(30 * MINUTE_MS);
    let pf = Portfolio::open(Money::from_dollars(100_000.0), bounds.open, &policy);
    let mkt = MarketView {
        now,
        day,
        bounds,
        session: Session::Regular,
        bucket: Some(BucketId::Open),
        quote: Some(Quote {
            ts: now,
            bid: 49.99,
            ask: 50.01,
            bid_sz: 100.0,
            ask_sz: 100.0,
        }),
        features_ts: Some(now),
        halted: false,
        pump_score: Some(0.0),
        adv20: 1_000_000.0,
        catalysts: &[],
        catalysts_since: now,
        universe: &universe,
    };
    let entry = ManualEntry {
        symbol: SymbolId(3),
        side: OrderSide::Buy,
        qty: 100,
        kind: OrderKind::Market,
        stop_px: Some(49.0),
        bucket: None,
    };
    let input = GateInput {
        env,
        key,
        subject: GateSubject::Manual(entry),
    };
    evaluate(&input, &pf.view(now), &mkt, &policy, state)
}

/// `EnvironmentRefused`: a `Live` configuration is refused when the kernel is built, so no run can
/// reach the gate's check; the gate itself also fails the check for a `Live` order.
fn environment_refused() -> Vec<Row> {
    let mut out = Vec::new();
    let defaults = crate::state::RunDefaults::default();
    let o = crate::state::RunOverrides {
        market: Some(json!({ "universe_size": 6 })),
        burn_in_sessions: Some(0),
        ..Default::default()
    };
    for env in [Environment::Paper, Environment::Live] {
        let cfg = defaults
            .config(RunId::from_u64(1), RunMode::Paper, 7, 1, None, None, None, &o)
            .map(|mut c| {
                c.env = env;
                c
            });
        let built = cfg.map_err(|e| e.message).and_then(|c| {
            artha_engine::PaperSession::new(&c)
                .map(|_| ())
                .map_err(|e| e.to_string())
        });
        out.push(row(json!({
            "step": "kernel",
            "env": super::rows::wire(&env),
            "constructed": built.is_ok(),
            "error": built.err(),
        })));
    }
    let mut st = GateState::new();
    out.push(decision_row(
        "gate paper",
        &gate(Environment::Paper, "case:m:entry:1", &mut st),
    ));
    let mut st = GateState::new();
    out.push(decision_row(
        "gate live",
        &gate(Environment::Live, "case:m:entry:1", &mut st),
    ));
    out
}

/// `DuplicateIntent`: the kernel gives every intent a fresh key (`<run>:<plan>:entry:<n>`,
/// `<run>:m:entry:<n>`), so no run submits a key twice; the gate refuses a key it has approved.
fn duplicate_intent() -> Vec<Row> {
    let mut st = GateState::new();
    let first = gate(Environment::Paper, "case:m:entry:1", &mut st);
    let again = gate(Environment::Paper, "case:m:entry:1", &mut st);
    let other = gate(Environment::Paper, "case:m:entry:2", &mut st);
    vec![
        decision_row("first", &first),
        decision_row("same key", &again),
        decision_row("new key", &other),
    ]
}

/// Same-bar ambiguity (docs/10 §3.5 rule 1): a bracket's stop and target both reachable in one bar.
/// The kernel's bars come from the mock market, whose minute ranges are far narrower than a plan's
/// stop-to-target distance (a search over 600 scripted paths at the largest noise found none), so the
/// rule is worked on the paper broker itself: a bracket of 100 shares, entry at market, stop $9.80,
/// target $10.50, a quote of $9.99 / $10.01, then one bar `o 10.00 h 10.60 l 9.70 c 10.00`.
fn same_bar() -> Vec<Row> {
    use artha_core::ids::{DecisionId, IntentId};
    use artha_core::market::Bar;
    use artha_core::order::{OrderIntent, OrderRole, Tif};
    use artha_exec::{Broker, BrokerEvent, NoImpact, PaperBroker};
    let sym = SymbolId(1);
    let day = TradingDay::from_ymd(2025, 1, 2).unwrap_or_else(crate::state::default_start_day);
    let open = UsEquityCalendar.session_bounds(day).open;
    let t = |n: i64| open.plus_ms((30 + n) * MINUTE_MS);
    let quote = |mid: f64| Quote {
        ts: open,
        bid: mid - 0.01,
        ask: mid + 0.01,
        bid_sz: 100.0,
        ask_sz: 100.0,
    };
    let bar = |n: i64, o: f64, h: f64, l: f64, c: f64| Bar {
        ts: t(n - 1),
        o,
        h,
        l,
        c,
        v: 10_000.0,
        vwap: f64::midpoint(h, l),
        n: 10,
        session: Session::Regular,
    };
    let intent = |id: u64, side: OrderSide, kind: OrderKind, role: OrderRole| OrderIntent {
        id: IntentId(id),
        key: format!("case:m:{id}"),
        plan: None,
        decision: DecisionId(id),
        symbol: sym,
        side,
        qty: 100,
        kind,
        tif: Tif::Day,
        role,
        parent: (id > 1).then_some(IntentId(1)),
        oco: (id > 1).then_some(1),
        env: artha_core::run::Environment::Paper,
        created: t(0),
        client_ref: None,
    };
    let mut br = PaperBroker::new(Policy::default().exec);
    br.on_minute(t(0), &[], &[(sym, quote(10.0))], &NoImpact, &mut Vec::new());
    let ids = [
        intent(1, OrderSide::Buy, OrderKind::Market, OrderRole::Entry),
        intent(
            2,
            OrderSide::Sell,
            OrderKind::Stop { px: 9.80 },
            OrderRole::StopLoss,
        ),
        intent(
            3,
            OrderSide::Sell,
            OrderKind::Limit { px: 10.50 },
            OrderRole::TakeProfit,
        ),
    ]
    .map(|i| br.submit(i, t(0)).id);
    let mut out = Vec::new();
    for (n, b) in [
        (1, bar(1, 10.0, 10.10, 9.90, 10.05)),
        (2, bar(2, 10.0, 10.60, 9.70, 10.0)),
    ] {
        let mut ev = Vec::new();
        br.on_minute(t(n), &[(sym, b)], &[(sym, quote(b.c))], &NoImpact, &mut ev);
        for e in &ev {
            if let BrokerEvent::Filled(f) = e {
                let role = br.order(f.order).map(|o| super::rows::wire(&o.intent.role));
                out.push(row(json!({
                    "step": format!("bar {n}"), "event": "fill", "role": role, "px": f.px, "qty": f.qty,
                    "bar": { "o": b.o, "h": b.h, "l": b.l, "c": b.c },
                })));
            }
        }
    }
    for id in ids {
        if let Some(o) = br.order(id) {
            out.push(row(json!({
                "step": "final", "event": "order", "role": super::rows::wire(&o.intent.role),
                "status": super::rows::wire(&o.status), "filled_qty": o.filled_qty, "reason": o.reason,
            })));
        }
    }
    out.push(row(
        json!({ "step": "final", "event": "position", "qty": br.position(sym) }),
    ));
    out
}

/// `SizingBound::Zero`: the sample plan of `artha-core` sized as it is, with no loss per share, and as
/// a market entry with no ask, on a $100,000 flat account.
fn sizing_zero() -> Vec<Row> {
    use artha_core::plan::EntrySpec;
    use artha_portfolio::{Liquidity, size_plan};
    let policy = Policy::default();
    let base = artha_core::samples::plan();
    let pf = Portfolio::open(Money::from_dollars(100_000.0), base.created, &policy);
    let liq = |ask: Option<f64>| Liquidity {
        symbol: base.symbol,
        adv20: 1_000_000.0,
        avg_minute_volume: 2_000.0,
        ask,
    };
    let mut no_loss = base.clone();
    no_loss.r_per_share = 0.0;
    no_loss.est_cost_per_share = 0.0;
    let mut no_price = base.clone();
    no_price.entry = EntrySpec::Market;
    [
        ("normal", &base, Some(10.61)),
        ("no loss", &no_loss, Some(10.61)),
        ("no price", &no_price, None),
    ]
    .into_iter()
    .map(|(step, plan, ask)| {
        let d = size_plan(plan, &pf.view(plan.created), &liq(ask), &policy);
        row(json!({
            "step": step,
            "binding": super::rows::wire(&d.binding),
            "qty": d.qty,
            "qty_by_risk": d.qty_by_risk,
            "qty_by_cash": d.qty_by_cash,
            "qty_by_position_cap": d.qty_by_position_cap,
            "qty_by_liquidity": d.qty_by_liquidity,
            "qty_by_bucket": d.qty_by_bucket,
        }))
    })
    .collect()
}

/// Playbook offsets (docs/07 §7.2, WP-44): a strategy with a few cases of its own is moved off the
/// pooled map by an empirical-Bayes offset. 120 cases of strategy `a` (target rate close to `p_raw`)
/// and 10 of strategy `b` at `p_raw = 0.4` of which 9 hit; `c` has no case.
fn playbook_offset() -> Vec<Row> {
    use siddhi_models::calibration::{CalCase, Calibrator};
    let cfg = artha_core::config::SiddhiConfig::default();
    let mut cases = Vec::new();
    for i in 0..120u32 {
        let p_raw = 0.2 + 0.05 * f64::from(i % 10);
        let hit = f64::from((i * 7) % 10) < (p_raw * 10.0).round();
        cases.push(CalCase {
            strategy: "a".into(),
            p_raw,
            hit,
        });
    }
    for i in 0..10u32 {
        cases.push(CalCase {
            strategy: "b".into(),
            p_raw: 0.4,
            hit: i < 9,
        });
    }
    let cal = Calibrator::fit(&cfg, &cases);
    let mut out: Vec<Row> = ["a", "b", "c"]
        .iter()
        .map(|s| {
            let p = cal.calibrate(s, 0.4);
            row(json!({ "step": format!("calibrate {s}"), "strategy": s, "p": p.p, "lo": p.lo, "hi": p.hi, "n": p.n, "status": super::rows::wire(&p.status) }))
        })
        .collect();
    for (s, o) in cal.offsets() {
        out.push(row(
            json!({ "step": "offset", "strategy": s, "n": o.n, "delta": o.delta, "weight": o.weight }),
        ));
    }
    out
}

/// The deflated Sharpe ratio falling as trials are added (docs/11 §5): one fixed series of 20 daily
/// returns, judged against 1, 2, 4, 8, 16 and 32 trials whose Sharpe ratios spread around it.
fn deflated_sharpe() -> Vec<Row> {
    let returns: Vec<f64> = (0..20u32)
        .map(|i| 0.004 + 0.01 * (f64::from((i * 7) % 11) / 10.0 - 0.5))
        .collect();
    let own = artha_eval::sharpe(&returns).unwrap_or(0.0);
    let mut out = vec![row(
        json!({ "step": "series", "n_returns": returns.len(), "sharpe": own,
        "psr_0": artha_eval::psr(&returns, 0.0) }),
    )];
    for n in [1usize, 2, 4, 8, 16, 32] {
        let trials: Vec<f64> = (0..n).map(|k| own * (0.5 + k as f64 / n.max(2) as f64)).collect();
        out.push(row(json!({
            "step": format!("{n} trials"),
            "trials": n,
            "expected_max_sharpe": artha_eval::expected_max_sharpe(n, sample_var(&trials)),
            "deflated_sharpe": artha_eval::deflated_sharpe(&returns, &trials),
        })));
    }
    out
}

fn sample_var(x: &[f64]) -> f64 {
    if x.len() < 2 {
        return 0.0;
    }
    let m = x.iter().sum::<f64>() / x.len() as f64;
    x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64
}
