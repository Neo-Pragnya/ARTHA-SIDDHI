//! A finished case run and the rows each expectation kind is matched against.
//!
//! Every row is a JSON object: the output event's own fields (snake_case, as the API serves them)
//! plus joined and derived fields, and the time fields every row carries: `ts` (milliseconds),
//! `day_offset` (reported session, 0 = first; −1 outside the reported sessions), `minute` (minutes
//! since that day's 09:30 open, negative before it) and `time` (`HH:MM` ET). The kinds and their
//! extra fields are listed in docs/11 §10.

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::eval::EvalSummary;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::{OrderId, PlanId};
use artha_core::order::Order;
use artha_core::plan::TradePlan;
use artha_core::run::{RunConfig, RunStatus};
use artha_core::time::{MINUTE_MS, TradingDay, Ts};
use artha_core::truth::TruthSession;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A JSON object row.
pub type Row = Map<String, Value>;

/// Every row kind an expectation may name.
pub const KINDS: [&str; 24] = [
    "run",
    "bar",
    "truth_report",
    "plan",
    "abstention",
    "allocation",
    "decision",
    "order",
    "fill",
    "trade",
    "ledger",
    "portfolio",
    "position",
    "resolution",
    "regime",
    "day_type",
    "calibration",
    "summary",
    "burn_in",
    "kill",
    "bucket",
    "fault",
    "truth",
    "event",
];

/// Everything one case run produced.
#[derive(Debug, Clone)]
pub struct RunRecord {
    /// The configuration that ran.
    pub config: RunConfig,
    /// Every output event of the reported sessions.
    pub events: Vec<OutputEvent>,
    /// Truth of the reported sessions (never seen by the kernel).
    pub truth: Vec<TruthSession>,
    /// Hex SHA-256 of the output stream.
    pub output_hash: String,
    /// Final status (`completed` unless the kill switch or an invariant halted it).
    pub status: RunStatus,
    /// Invariant failures (debug builds).
    pub invariant_failures: Vec<String>,
    /// The reported trading days.
    pub days: Vec<TradingDay>,
    /// Summary at the last session close.
    pub summary: Option<EvalSummary>,
    /// Minute bars of the symbols the case names in its scripts and commands (`bar` rows).
    pub bars: Vec<(u32, artha_core::market::Bar)>,
    /// The truth report of the run (`GET /runs/{id}/truth/report`), one `truth_report` row.
    pub truth_report: Option<Value>,
}

impl RunRecord {
    /// Reported session index of `ts`, or −1.
    pub fn day_offset(&self, ts: Ts) -> i64 {
        let d = UsEquityCalendar.trading_day_of(ts);
        self.days.iter().position(|x| *x == d).map_or(-1, |i| i as i64)
    }

    /// Minutes since the 09:30 open of `ts`'s day (negative before it).
    pub fn minute(ts: Ts) -> i64 {
        let d = UsEquityCalendar.trading_day_of(ts);
        ts.ms_since(UsEquityCalendar.session_bounds(d).open)
            .div_euclid(MINUTE_MS)
    }

    /// The instant of `minute` (since 09:30) on reported session `day_offset`.
    pub fn at(&self, day_offset: usize, minute: i64) -> Option<Ts> {
        self.days.get(day_offset).map(|d| {
            UsEquityCalendar
                .session_bounds(*d)
                .open
                .plus_ms(minute * MINUTE_MS)
        })
    }

    fn stamp(&self, row: &mut Row, ts: Ts) {
        let m = Self::minute(ts);
        let wall = 570 + m;
        row.insert("ts".into(), json!(ts.0));
        row.insert("day_offset".into(), json!(self.day_offset(ts)));
        row.insert("minute".into(), json!(m));
        row.insert(
            "time".into(),
            json!(format!("{:02}:{:02}", wall.div_euclid(60), wall.rem_euclid(60))),
        );
    }

    fn row_of<T: serde::Serialize>(&self, v: &T, ts: Ts) -> Row {
        let mut row = match serde_json::to_value(v) {
            Ok(Value::Object(m)) => m,
            Ok(other) => {
                let mut m = Map::new();
                m.insert("value".into(), other);
                m
            }
            Err(_) => Map::new(),
        };
        self.stamp(&mut row, ts);
        row
    }

    /// Plans by id, with the status history from the stream.
    fn plans(&self) -> BTreeMap<u64, (TradePlan, Vec<String>, Option<String>)> {
        let mut out = BTreeMap::new();
        for e in &self.events {
            match &e.body {
                OutputBody::PlanProposed(p) => {
                    out.insert(p.id.0, (p.clone(), vec![wire(&p.status)], None));
                }
                OutputBody::PlanStatusChanged { plan, status, reason } => {
                    if let Some(x) = out.get_mut(&plan.0) {
                        x.1.push(wire(status));
                        x.2.clone_from(reason);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Final state of every order, with its status history.
    fn orders(&self) -> BTreeMap<u64, (Order, Vec<String>)> {
        let mut out: BTreeMap<u64, (Order, Vec<String>)> = BTreeMap::new();
        for e in &self.events {
            if let OutputBody::OrderUpdated(o) = &e.body {
                let st = wire(&o.status);
                match out.get_mut(&o.id.0) {
                    Some(x) => {
                        if x.1.last() != Some(&st) {
                            x.1.push(st);
                        }
                        x.0 = o.clone();
                    }
                    None => {
                        out.insert(o.id.0, (o.clone(), vec![st]));
                    }
                }
            }
        }
        out
    }

    /// The rows of `kind`; `None` for an unknown kind.
    pub fn rows(&self, kind: &str) -> Option<Vec<Row>> {
        let plans = self.plans();
        let strategy_of = |id: PlanId| plans.get(&id.0).map(|p| p.0.strategy.id.clone());
        let symbol_of = |id: PlanId| plans.get(&id.0).map(|p| p.0.symbol.0);
        let mut rows = Vec::new();
        match kind {
            "run" => {
                let mut r = Row::new();
                r.insert("status".into(), json!(wire(&self.status)));
                r.insert("events".into(), json!(self.events.len()));
                r.insert("sessions".into(), json!(self.days.len()));
                r.insert("invariant_failures".into(), json!(self.invariant_failures.len()));
                r.insert("output_hash".into(), json!(self.output_hash));
                r.insert("config_hash".into(), json!(self.config.config_hash));
                rows.push(r);
            }
            "plan" => {
                let res = self.resolutions();
                for (p, statuses, reason) in plans.values() {
                    let mut r = self.row_of(p, p.created);
                    r.insert("strategy".into(), json!(p.strategy.id));
                    r.insert("status".into(), json!(statuses.last()));
                    r.insert("statuses".into(), json!(statuses));
                    r.insert("reason".into(), json!(reason));
                    r.insert("entry_kind".into(), entry_kind(&r));
                    r.insert("target_px".into(), json!(p.targets.first().map(|t| t.px)));
                    r.insert("p_target".into(), json!(p.outcome.p_target.p));
                    r.insert("calibration".into(), json!(wire(&p.outcome.p_target.status)));
                    r.insert("shadow".into(), json!(p.shadow_reason.is_some()));
                    r.insert("evidence".into(), evidence_map(&p.evidence));
                    if let Some(x) = res.get(&p.id.0) {
                        r.insert("resolution".into(), x.clone());
                    }
                    rows.push(r);
                }
            }
            "calibration" => {
                let mut seen = std::collections::BTreeSet::new();
                for (p, _, _) in plans.values() {
                    let d = self.day_offset(p.created);
                    if seen.insert((p.strategy.id.clone(), d)) {
                        let pt = &p.outcome.p_target;
                        let mut r = self.row_of(pt, p.created);
                        r.insert("strategy".into(), json!(p.strategy.id));
                        r.insert("plan".into(), json!(p.id.0));
                        r.insert("symbol".into(), json!(p.symbol.0));
                        rows.push(r);
                    }
                }
            }
            "resolution" => {
                for e in &self.events {
                    if let OutputBody::PlanResolved(x) = &e.body {
                        let mut r = self.row_of(x, e.ts);
                        if let Some((p, _, _)) = plans.get(&x.plan.0) {
                            r.insert("strategy".into(), json!(p.strategy.id));
                            r.insert("symbol".into(), json!(p.symbol.0));
                            r.insert("shadow".into(), json!(p.shadow_reason.is_some()));
                            r.insert("shadow_reason".into(), json!(p.shadow_reason));
                        }
                        rows.push(r);
                    }
                }
            }
            "order" => {
                for (o, statuses) in self.orders().values() {
                    let mut r = self.row_of(o, o.created);
                    flatten_intent(&mut r, o);
                    r.insert("statuses".into(), json!(statuses));
                    if let Some(p) = o.intent.plan {
                        r.insert("strategy".into(), json!(strategy_of(p)));
                    }
                    rows.push(r);
                }
            }
            "fill" => {
                let orders = self.orders();
                for e in &self.events {
                    if let OutputBody::Filled(f) = &e.body {
                        let mut r = self.row_of(f, f.ts);
                        if let Some((o, _)) = orders.get(&f.order.0) {
                            r.insert("role".into(), json!(wire(&o.intent.role)));
                            r.insert("kind".into(), order_kind(o));
                            r.insert("order_kind".into(), order_kind(o));
                            r.insert("plan".into(), json!(o.intent.plan.map(|p| p.0)));
                            r.insert(
                                "after_order_min".into(),
                                json!(f.ts.ms_since(o.created) as f64 / MINUTE_MS as f64),
                            );
                            r.insert("order_created_minute".into(), json!(Self::minute(o.created)));
                        }
                        rows.push(r);
                    }
                }
            }
            "trade" => {
                for e in &self.events {
                    if let OutputBody::TradeClosed(t) = &e.body {
                        let mut r = self.row_of(t, t.exit_ts);
                        r.insert(
                            "strategy".into(),
                            json!(t.strategy.as_ref().map(|s| s.id.clone())),
                        );
                        r.insert("exit".into(), json!(wire(&t.exit_reason)));
                        r.insert("entry_minute".into(), json!(Self::minute(t.entry_ts)));
                        rows.push(r);
                    }
                }
            }
            "abstention" => {
                for e in &self.events {
                    if let OutputBody::Abstained(a) = &e.body {
                        let mut r = self.row_of(a, a.as_of);
                        r.insert("strategy".into(), json!(a.strategy.id));
                        r.insert("evidence".into(), evidence_map(&a.detail));
                        r.insert("failed".into(), json!(failed_keys(&a.detail)));
                        rows.push(r);
                    }
                }
            }
            "allocation" => {
                for e in &self.events {
                    if let OutputBody::AllocationDecided(a) = &e.body {
                        let mut r = self.row_of(a, a.as_of);
                        r.insert("symbol".into(), json!(symbol_of(a.plan)));
                        r.insert("strategy".into(), json!(strategy_of(a.plan)));
                        rows.push(r);
                    }
                }
            }
            "decision" => {
                for e in &self.events {
                    if let OutputBody::RiskDecided(d) = &e.body {
                        let mut r = self.row_of(d, d.as_of);
                        decision_fields(&mut r, d, &symbol_of, &strategy_of);
                        rows.push(r);
                    }
                }
            }
            _ => return self.simple_rows(kind),
        }
        Some(rows)
    }

    fn simple_rows(&self, kind: &str) -> Option<Vec<Row>> {
        let mut rows = Vec::new();
        match kind {
            "ledger" => self.each(&mut rows, |e| match &e.body {
                OutputBody::Ledger(l) => {
                    // `kind` names the row kind in an expectation, so the entry kind is also `ledger_kind`.
                    let mut v = serde_json::to_value(l).ok()?;
                    if let Value::Object(m) = &mut v {
                        m.insert("ledger_kind".into(), json!(wire(&l.kind)));
                    }
                    Some((v, l.ts))
                }
                _ => None,
            }),
            "portfolio" => self.each(&mut rows, |e| match &e.body {
                OutputBody::Portfolio(p) => Some((serde_json::to_value(p).ok()?, p.as_of)),
                _ => None,
            }),
            "position" => self.each(&mut rows, |e| match &e.body {
                OutputBody::PositionUpdated(p) => Some((serde_json::to_value(p).ok()?, e.ts)),
                _ => None,
            }),
            "burn_in" => self.each(&mut rows, |e| match &e.body {
                OutputBody::BurnInDone(b) => Some((serde_json::to_value(b).ok()?, e.ts)),
                _ => None,
            }),
            "kill" => self.each(&mut rows, |e| match &e.body {
                OutputBody::KillSwitchChanged { kill } => Some((serde_json::to_value(kill).ok()?, e.ts)),
                _ => None,
            }),
            "bucket" => self.each(&mut rows, |e| match &e.body {
                OutputBody::BucketChanged { from, to } => Some((json!({ "from": from, "to": to }), e.ts)),
                _ => None,
            }),
            "fault" => self.each(&mut rows, |e| match &e.body {
                OutputBody::DataFault { symbol, code, detail } => Some((
                    json!({ "symbol": symbol.map(|s| s.0), "code": code, "detail": detail }),
                    e.ts,
                )),
                _ => None,
            }),
            "summary" => self.each(&mut rows, |e| match &e.body {
                OutputBody::SessionSummary { day, summary } => {
                    let mut v = serde_json::to_value(summary).ok()?;
                    if let Value::Object(m) = &mut v {
                        m.insert("day".into(), json!(day));
                    }
                    Some((v, e.ts))
                }
                _ => None,
            }),
            "event" => self.each(&mut rows, |e| {
                let mut v = serde_json::to_value(&e.body).ok()?;
                if !v.is_object() {
                    v = json!({ "type": e.body.kind() });
                }
                Some((v, e.ts))
            }),
            "truth_report" => {
                if let Some(Value::Object(m)) = &self.truth_report {
                    rows.push(m.clone());
                }
            }
            "bar" => {
                for (sym, b) in &self.bars {
                    let mut r = self.row_of(b, b.ts);
                    r.insert("symbol".into(), json!(sym));
                    if r.get("day_offset")
                        .and_then(Value::as_i64)
                        .is_some_and(|d| d >= 0)
                    {
                        rows.push(r);
                    }
                }
            }
            "regime" => {
                for e in &self.events {
                    if let OutputBody::RegimeUpdated(m) = &e.body {
                        let mut r = self.row_of(m, m.as_of);
                        r.insert("p".into(), regime_probs(&m.probs));
                        r.insert("truth".into(), json!(self.truth_regime(m.as_of)));
                        rows.push(r);
                    }
                }
            }
            "day_type" => {
                for e in &self.events {
                    if let OutputBody::InferenceUpdated(inf) = &e.body {
                        let mut r = Row::new();
                        let mut p = Map::new();
                        for h in &inf.intraday {
                            p.insert(wire(&h.kind), json!(h.prob.p));
                        }
                        r.insert("symbol".into(), json!(inf.symbol.0));
                        r.insert("p".into(), Value::Object(p));
                        r.insert("abstain".into(), json!(inf.abstain));
                        if let Some(t) = self.truth_symbol(inf.as_of, inf.symbol.0) {
                            r.insert("truth".into(), json!(t.0));
                            r.insert("scripted".into(), json!(t.1));
                        }
                        self.stamp(&mut r, inf.as_of);
                        rows.push(r);
                    }
                }
            }
            "truth" => {
                for t in &self.truth {
                    let at = UsEquityCalendar.session_bounds(t.day).open;
                    for s in &t.symbols {
                        let mut r = self.row_of(s, at);
                        r.insert("regime".into(), json!(t.regime));
                        rows.push(r);
                    }
                }
            }
            _ => return None,
        }
        Some(rows)
    }

    fn each(&self, rows: &mut Vec<Row>, mut f: impl FnMut(&OutputEvent) -> Option<(Value, Ts)>) {
        for e in &self.events {
            if let Some((v, ts)) = f(e) {
                let mut r = match v {
                    Value::Object(m) => m,
                    other => {
                        let mut m = Map::new();
                        m.insert("value".into(), other);
                        m
                    }
                };
                r.insert("type".into(), json!(e.body.kind()));
                self.stamp(&mut r, ts);
                rows.push(r);
            }
        }
    }

    fn resolutions(&self) -> BTreeMap<u64, Value> {
        let mut out = BTreeMap::new();
        for e in &self.events {
            if let OutputBody::PlanResolved(x) = &e.body
                && let Ok(v) = serde_json::to_value(x)
            {
                out.insert(x.plan.0, v);
            }
        }
        out
    }

    fn truth_regime(&self, ts: Ts) -> Option<String> {
        let d = UsEquityCalendar.trading_day_of(ts);
        self.truth.iter().find(|t| t.day == d).map(|t| wire(&t.regime))
    }

    fn truth_symbol(&self, ts: Ts, sym: u32) -> Option<(String, bool)> {
        let d = UsEquityCalendar.trading_day_of(ts);
        let t = self.truth.iter().find(|t| t.day == d)?;
        let s = t.symbols.iter().find(|s| s.symbol.0 == sym)?;
        Some((wire(&s.day_type), s.scripted))
    }

    /// An order by id (final state).
    pub fn order(&self, id: OrderId) -> Option<Order> {
        self.orders().remove(&id.0).map(|x| x.0)
    }
}

/// The snake_case wire name of a unit enum value.
pub fn wire<T: serde::Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

fn entry_kind(plan_row: &Row) -> Value {
    plan_row
        .get("entry")
        .and_then(|e| e.get("type"))
        .cloned()
        .unwrap_or(Value::Null)
}

fn order_kind(o: &Order) -> Value {
    serde_json::to_value(o.intent.kind)
        .ok()
        .and_then(|v| v.get("type").cloned())
        .unwrap_or(Value::Null)
}

fn flatten_intent(r: &mut Row, o: &Order) {
    let i = &o.intent;
    r.insert("symbol".into(), json!(i.symbol.0));
    r.insert("side".into(), json!(wire(&i.side)));
    r.insert("qty".into(), json!(i.qty));
    r.insert("role".into(), json!(wire(&i.role)));
    r.insert("tif".into(), json!(wire(&i.tif)));
    r.insert("plan".into(), json!(i.plan.map(|p| p.0)));
    r.insert("parent".into(), json!(i.parent.map(|p| p.0)));
    r.insert("oco".into(), json!(i.oco));
    if let Ok(Value::Object(k)) = serde_json::to_value(i.kind) {
        for (key, v) in k {
            if key == "type" {
                // `kind` names the row kind in an expectation, so the order kind is also `order_kind`.
                r.insert("order_kind".into(), v.clone());
                r.insert("kind".into(), v);
            } else {
                r.insert(key, v);
            }
        }
    }
}

fn decision_fields(
    r: &mut Row,
    d: &artha_core::risk::RiskDecision,
    symbol_of: &dyn Fn(PlanId) -> Option<u32>,
    strategy_of: &dyn Fn(PlanId) -> Option<String>,
) {
    use artha_core::risk::RiskSubject;
    let (subject, symbol, plan) = match d.subject {
        RiskSubject::Plan { plan } => ("plan", symbol_of(plan), Some(plan)),
        RiskSubject::Manual { symbol } => ("manual", Some(symbol.0), None),
        RiskSubject::Exit { symbol } => ("exit", Some(symbol.0), None),
    };
    r.insert("subject_kind".into(), json!(subject));
    r.insert("symbol".into(), json!(symbol));
    r.insert("plan".into(), json!(plan.map(|p| p.0)));
    r.insert("strategy".into(), json!(plan.and_then(strategy_of)));
    let failed: Vec<String> = d
        .checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| wire(&c.code))
        .collect();
    r.insert("failed".into(), json!(failed));
    let mut checks = Map::new();
    for c in &d.checks {
        checks.insert(wire(&c.code), serde_json::to_value(c).unwrap_or(Value::Null));
    }
    r.insert("check".into(), Value::Object(checks));
}

fn evidence_map(ev: &[artha_core::screener::Evidence]) -> Value {
    let mut m = Map::new();
    for e in ev {
        m.insert(e.key.clone(), serde_json::to_value(e).unwrap_or(Value::Null));
    }
    Value::Object(m)
}

/// Evidence keys whose note ends in `: fail` or `: missing` (the playbook check format), each once.
pub fn failed_keys(ev: &[artha_core::screener::Evidence]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in ev {
        let failed = e
            .note
            .as_deref()
            .is_some_and(|n| n.ends_with(": fail") || n.ends_with(": missing"));
        if failed && !out.contains(&e.key) {
            out.push(e.key.clone());
        }
    }
    out
}

fn regime_probs(p: &[f64; 4]) -> Value {
    json!({ "bull": p[0], "chop": p[1], "bear": p[2], "stress": p[3] })
}
