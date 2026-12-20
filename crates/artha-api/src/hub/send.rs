//! What the hub sends: per-step frames (bars, ids, screener, regime, alerts, portfolio at a fill),
//! throttled frames (clock, portfolio, quotes, symbol) and the snapshot sent on subscribe.

use super::channel::Channel;
use super::{CLOCK_EVERY, Hub, PORTFOLIO_EVERY, QUOTES_EVERY, SYMBOL_EVERY};
use crate::dto::{AlertData, AlertKind, ScreenerSnapshot, SymbolLive};
use crate::rows::{RowSource, quote_row, screener_rows};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::market::Bar;
use artha_core::run::RunStatus;
use artha_core::time::{Timeframe, Ts};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// Bars sent in the snapshot of a `bars.*` channel.
const BAR_SNAPSHOT: usize = 30;

impl Hub {
    pub(super) fn on_step(&mut self, events: &[OutputEvent], bars: &[(SymbolId, Timeframe, Bar)]) {
        let run = self.active.load_full();
        if let Some(run) = &run {
            for (s, tf, bar) in bars {
                if let Some(info) = run.universe.get(*s) {
                    let ch = Channel::Bars(*tf, info.ticker.clone()).name();
                    self.broadcast(&ch, "bar", bar);
                }
            }
        }
        let mut plans = BTreeSet::new();
        let mut orders = BTreeSet::new();
        let mut decisions = BTreeSet::new();
        let mut trades = BTreeSet::new();
        let mut filled = false;
        let mut portfolio = None;
        for e in events {
            match &e.body {
                OutputBody::PlanProposed(p) => {
                    plans.insert(p.id.0);
                }
                OutputBody::PlanStatusChanged { plan, .. } => {
                    plans.insert(plan.0);
                }
                OutputBody::OrderUpdated(o) => {
                    orders.insert(o.id.0);
                }
                OutputBody::Filled(f) => {
                    orders.insert(f.order.0);
                    filled = true;
                }
                OutputBody::RiskDecided(d) => {
                    decisions.insert(d.id.0);
                }
                OutputBody::TradeClosed(t) => {
                    trades.insert(t.id.0);
                }
                OutputBody::Portfolio(p) => portfolio = Some(p.clone()),
                OutputBody::ScreenerUpdated { candidates } => {
                    if let Some(run) = &run {
                        let snap = run.snapshot();
                        let rows = run.with_bars(|b| {
                            let src = RowSource::active(&snap, Some(b));
                            screener_rows(candidates, &src)
                        });
                        let s = Arc::new(ScreenerSnapshot {
                            as_of: Some(e.ts),
                            candidates: rows,
                        });
                        self.broadcast("screener", "snapshot", &*s);
                        self.screener_latest = Some(s);
                    }
                }
                OutputBody::RegimeUpdated(r) => {
                    self.broadcast("regime", "state", r);
                    self.regime_latest = Some(r.clone());
                }
                OutputBody::KillSwitchChanged { kill } => {
                    let a = AlertData {
                        kind: AlertKind::KillSwitch,
                        message: if kill.is_engaged() {
                            "kill switch engaged"
                        } else {
                            "kill switch re-armed"
                        }
                        .into(),
                        at: Some(e.ts),
                        kill: Some(kill.clone()),
                        status: None,
                    };
                    self.broadcast("alerts", "alert", &a);
                }
                OutputBody::DataFault { code, detail, .. } => {
                    let a = AlertData {
                        kind: AlertKind::DataFault,
                        message: format!("{code}: {detail}"),
                        at: Some(e.ts),
                        kill: None,
                        status: None,
                    };
                    self.broadcast("alerts", "alert", &a);
                }
                _ => {}
            }
        }
        for (ch, ids) in [
            ("plans", plans),
            ("orders", orders),
            ("decisions", decisions),
            ("trades", trades),
        ] {
            if !ids.is_empty() {
                let ids: Vec<u64> = ids.into_iter().collect();
                self.broadcast(ch, "changed", &json!({ "ids": ids }));
            }
        }
        if filled && let Some(p) = portfolio {
            self.broadcast("portfolio", "snapshot", &p);
            self.portfolio_last = Some(p);
        }
    }

    pub(super) fn on_status(&mut self, status: RunStatus, at: Option<Ts>) {
        self.status = Some((status, at));
        let a = AlertData {
            kind: AlertKind::RunStatus,
            message: format!(
                "run status: {}",
                serde_json::to_value(status)
                    .unwrap_or_default()
                    .as_str()
                    .unwrap_or("")
            ),
            at,
            kill: None,
            status: Some(status),
        };
        self.broadcast("alerts", "alert", &a);
    }

    fn due(&self, ch: &str, every: Duration) -> bool {
        self.last_sent.get(ch).is_none_or(|t| t.elapsed() >= every)
    }

    /// Sends throttled channels whose interval has passed and whose value changed ("latest wins").
    pub(super) fn flush_throttled(&mut self) {
        let Some(run) = self.active.load_full() else {
            return;
        };
        let snap = run.snapshot();
        let now_ms = snap.clock.now.map_or(i64::MIN, |t| t.0);
        if self.wanted("clock")
            && self.due("clock", CLOCK_EVERY)
            && self.sent_mark.get("clock") != Some(&(snap.version, now_ms))
        {
            self.sent_mark.insert("clock".into(), (snap.version, now_ms));
            self.broadcast("clock", "state", &snap.clock);
        }
        if self.wanted("portfolio")
            && self.due("portfolio", PORTFOLIO_EVERY)
            && self.portfolio_last.as_ref() != Some(&snap.portfolio)
        {
            self.broadcast("portfolio", "snapshot", &snap.portfolio);
            self.portfolio_last = Some(snap.portfolio.clone());
        }
        if self.wanted("quotes") && self.due("quotes", QUOTES_EVERY) {
            if self.quotes_last.len() != snap.features.len() {
                self.quotes_last = vec![None; snap.features.len()];
            }
            let mut rows = Vec::new();
            for (i, f) in snap.features.iter().enumerate() {
                let Some(f) = f else { continue };
                let mark = (
                    f.intraday.last.or(f.daily.close).unwrap_or(f64::NAN).to_bits(),
                    f.as_of.0,
                );
                if self.quotes_last[i] != Some(mark)
                    && let Some(row) = quote_row(&snap.universe, f)
                {
                    self.quotes_last[i] = Some(mark);
                    rows.push(row);
                }
            }
            if !rows.is_empty() {
                self.broadcast("quotes", "delta", &json!({ "t": snap.clock.now, "rows": rows }));
            }
        }
        let symbol_chs: BTreeSet<String> = self
            .clients
            .values()
            .flat_map(|c| c.subs.iter().filter(|s| s.starts_with("symbol:")).cloned())
            .collect();
        for ch in symbol_chs {
            if !self.due(&ch, SYMBOL_EVERY) {
                continue;
            }
            let Some(s) = ch.strip_prefix("symbol:").and_then(|t| snap.symbol(t)) else {
                continue;
            };
            let live = symbol_live(&snap, s);
            let mark = (
                live.inference.as_ref().map_or(0, |i| i.as_of.0 as u64),
                live.features.as_ref().map_or(i64::MIN, |f| f.as_of.0),
            );
            if self.sent_mark.get(&ch) != Some(&mark) {
                self.sent_mark.insert(ch.clone(), mark);
                self.broadcast(&ch, "state", &live);
            }
        }
    }

    /// Sends one client the current state of a channel it just subscribed to.
    pub(super) fn snapshot_to(&mut self, id: u64, ch: &Channel) {
        let name = ch.name();
        if ch.is_ids() {
            self.send_channel_to(id, &name, "snapshot", &json!({ "ids": [] }));
            return;
        }
        let run = self.active.load_full();
        let Some(run) = run else {
            if *ch == Channel::Alerts {
                self.send_channel_to(id, &name, "snapshot", &json!({ "status": null, "kill": null }));
            }
            return;
        };
        let snap = run.snapshot();
        match ch {
            Channel::Clock => self.send_channel_to(id, &name, "state", &snap.clock),
            Channel::Portfolio => self.send_channel_to(id, &name, "snapshot", &snap.portfolio),
            Channel::Quotes => {
                let rows: Vec<_> = snap
                    .features
                    .iter()
                    .flatten()
                    .filter_map(|f| quote_row(&snap.universe, f))
                    .collect();
                self.send_channel_to(id, &name, "delta", &json!({ "t": snap.clock.now, "rows": rows }));
            }
            Channel::Screener => {
                let s = self.screener_latest.clone().unwrap_or_else(|| {
                    let rows = run
                        .with_bars(|b| screener_rows(&snap.candidates, &RowSource::active(&snap, Some(b))));
                    Arc::new(ScreenerSnapshot {
                        as_of: snap.last_scan,
                        candidates: rows,
                    })
                });
                self.send_channel_to(id, &name, "snapshot", &*s);
            }
            Channel::Regime => {
                let r = self.regime_latest.clone().unwrap_or_else(|| snap.regime.clone());
                self.send_channel_to(id, &name, "state", &r);
            }
            Channel::Alerts => {
                let data = json!({ "status": snap.clock.status, "kill": snap.kill });
                self.send_channel_to(id, &name, "snapshot", &data);
            }
            Channel::Symbol(t) => {
                if let Some(s) = snap.symbol(t) {
                    self.send_channel_to(id, &name, "state", &symbol_live(&snap, s));
                }
            }
            Channel::Bars(tf, t) => {
                if let Some(s) = snap.symbol(t) {
                    let bars: Vec<Bar> = run.with_bars(|b| {
                        let all = b.bars(s, *tf);
                        all[all.len().saturating_sub(BAR_SNAPSHOT)..].to_vec()
                    });
                    self.send_channel_to(id, &name, "snapshot", &json!({ "bars": bars }));
                }
            }
            Channel::Plans | Channel::Orders | Channel::Decisions | Channel::Trades => {}
        }
    }
}

fn symbol_live(snap: &crate::driver::snapshot::Snapshot, s: SymbolId) -> SymbolLive {
    SymbolLive {
        features: snap.features_of(s).cloned(),
        inference: snap.inference_of(s).cloned(),
    }
}
