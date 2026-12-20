//! The paper broker: order state machine, brackets, OCO, expiry and the fill model (docs/10 §2–4).
//!
//! Orders live in two vectors ordered by `OrderId`: `live` (non-terminal) and `done` (terminal).
//! Every output is produced in `OrderId` order. `OrderId` and `FillId` come from the broker's own
//! counters, starting at 1.

mod step;
mod validate;

pub(crate) use step::half_spread;

use crate::broker::{Broker, BrokerEvent, LiquidityLookup};
use crate::halts::HaltBook;
use artha_core::cost::ExecConfig;
use artha_core::ids::{IntentId, OrderId, SymbolId};
use artha_core::market::{Bar, Halt, Quote};
use artha_core::order::{Order, OrderIntent, OrderRole, OrderStatus, Tif};
use artha_core::time::Ts;
use std::collections::BTreeMap;

/// Broker-side state of a live order that is not part of the `Order` contract type.
#[derive(Debug, Clone, Default, PartialEq)]
struct Meta {
    /// Step from which the order may fill (creation, or activation of a held child).
    active_since: Ts,
    /// A stop has triggered (remainder trades at market) or a stop-limit rests as a limit.
    triggered: bool,
    /// Plan expiry, if set.
    expiry: Option<Ts>,
    /// Mid of the last quote at submission, dollars.
    ref_mid: Option<f64>,
    /// The parent order of a bracket child.
    parent: Option<OrderId>,
    /// §3.5 rule 2: this child stop acts in the bar its parent filled.
    same_bar_stop: bool,
}

/// The Phase 1 simulator behind the [`Broker`] trait; pure and deterministic.
#[derive(Debug, Clone)]
pub struct PaperBroker {
    cfg: ExecConfig,
    live: Vec<Order>,
    meta: Vec<Meta>,
    done: Vec<Order>,
    by_key: BTreeMap<String, OrderId>,
    by_intent: BTreeMap<IntentId, OrderId>,
    positions: BTreeMap<SymbolId, i64>,
    quotes: BTreeMap<SymbolId, Quote>,
    halts: HaltBook,
    pending: Vec<(OrderId, BrokerEvent)>,
    next_order: u64,
    next_fill: u64,
}

impl PaperBroker {
    /// Working orders whose stop has already triggered (docs/10 §3.3): their remainder now sells at market at
    /// the following bars' prices, which may lie above the stop (§3.6). Ascending by id.
    pub fn triggered_stops(&self) -> Vec<OrderId> {
        let mut v: Vec<OrderId> = self
            .live
            .iter()
            .zip(&self.meta)
            .filter(|(o, m)| m.triggered && !o.status.is_terminal())
            .map(|(o, _)| o.id)
            .collect();
        v.sort_unstable();
        v
    }

    /// An empty broker with the given fill and cost parameters.
    pub fn new(cfg: ExecConfig) -> Self {
        Self {
            cfg,
            live: Vec::new(),
            meta: Vec::new(),
            done: Vec::new(),
            by_key: BTreeMap::new(),
            by_intent: BTreeMap::new(),
            positions: BTreeMap::new(),
            quotes: BTreeMap::new(),
            halts: HaltBook::default(),
            pending: Vec::new(),
            next_order: 1,
            next_fill: 1,
        }
    }

    /// The fill and cost parameters.
    pub fn config(&self) -> &ExecConfig {
        &self.cfg
    }

    /// Net shares held in `symbol` according to this broker's fills (and [`Self::set_position`]).
    pub fn position(&self, symbol: SymbolId) -> i64 {
        self.positions.get(&symbol).copied().unwrap_or(0)
    }

    /// Sets the shares held in `symbol` (a position carried in from an earlier session); used by
    /// the sell-quantity check at submission.
    pub fn set_position(&mut self, symbol: SymbolId, qty: i64) {
        self.positions.insert(symbol, qty);
    }

    /// Terminal orders in `OrderId` order.
    pub fn finished(&self) -> &[Order] {
        &self.done
    }

    fn live_idx(&self, id: OrderId) -> Option<usize> {
        self.live.binary_search_by_key(&id, |o| o.id).ok()
    }

    /// Mid of the last known quote of `symbol`.
    fn last_mid(&self, symbol: SymbolId) -> Option<f64> {
        let q = self.quotes.get(&symbol)?;
        let mid = q.mid();
        (q.bid > 0.0 && q.ask >= q.bid && mid.is_finite()).then_some(mid)
    }

    /// Ends live order `i` with `status` (`Cancelled` or `Expired`) and cancels its held children
    /// if it never filled. Events go to `ev`.
    fn end_order(
        &mut self,
        i: usize,
        status: OrderStatus,
        reason: &str,
        ts: Ts,
        ev: &mut Vec<(OrderId, BrokerEvent)>,
    ) {
        let o = &mut self.live[i];
        if o.status.is_terminal() {
            return;
        }
        o.status = status;
        o.reason = Some(reason.to_owned());
        o.updated = ts;
        let (id, filled) = (o.id, o.filled_qty);
        ev.push((id, BrokerEvent::Updated(o.clone())));
        if filled > 0 {
            return; // the filled part keeps its children
        }
        let why = match status {
            OrderStatus::Expired => "parent expired",
            _ => "parent cancelled",
        };
        for j in 0..self.live.len() {
            if self.meta[j].parent == Some(id) && !self.live[j].status.is_terminal() {
                self.end_order(j, OrderStatus::Cancelled, why, ts, ev);
            }
        }
    }

    /// Moves terminal orders from `live` to `done`, keeping both in `OrderId` order.
    fn retire(&mut self) {
        let mut i = 0;
        while i < self.live.len() {
            if self.live[i].status.is_terminal() {
                let o = self.live.remove(i);
                self.meta.remove(i);
                let at = self.done.partition_point(|d| d.id < o.id);
                self.done.insert(at, o);
            } else {
                i += 1;
            }
        }
    }

    /// Sorts collected events by `OrderId` (stable) and appends them to `out`.
    fn flush(mut ev: Vec<(OrderId, BrokerEvent)>, out: &mut Vec<BrokerEvent>) {
        ev.sort_by_key(|(id, _)| *id);
        out.extend(ev.into_iter().map(|(_, e)| e));
    }
}

impl Broker for PaperBroker {
    fn submit(&mut self, intent: OrderIntent, now: Ts) -> Order {
        if let Some(existing) = self.by_key.get(&intent.key).and_then(|id| self.order(*id)) {
            return existing.clone();
        }
        let id = OrderId(self.next_order);
        self.next_order += 1;
        let mut meta = Meta {
            active_since: now,
            ref_mid: self.last_mid(intent.symbol),
            ..Meta::default()
        };
        let mut order = Order {
            id,
            intent,
            status: OrderStatus::New,
            filled_qty: 0,
            avg_px: 0.0,
            created: now,
            updated: now,
            reason: None,
        };
        let verdict = self.admit(&order.intent);
        match verdict {
            validate::Admit::Reject(reason) => {
                order.status = OrderStatus::Rejected;
                order.reason = Some(reason);
            }
            validate::Admit::Child {
                parent,
                filled,
                terminal,
            } => {
                meta.parent = Some(parent);
                if filled > 0 {
                    order.intent.qty = filled;
                } else if let Some(st) = terminal {
                    order.status = OrderStatus::Cancelled;
                    order.reason = Some(format!("parent {st:?}").to_lowercase());
                } else {
                    order.status = OrderStatus::Held;
                }
            }
            validate::Admit::Accept => {}
        }
        self.by_key.insert(order.intent.key.clone(), id);
        self.by_intent.insert(order.intent.id, id);
        if order.status.is_terminal() {
            self.done.push(order.clone());
        } else {
            self.live.push(order.clone());
            self.meta.push(meta);
        }
        order
    }

    fn cancel(&mut self, order: OrderId, reason: &str, now: Ts) -> Option<Order> {
        let i = self.live_idx(order)?;
        if self.live[i].status.is_terminal() {
            return None;
        }
        let mut ev = Vec::new();
        self.end_order(i, OrderStatus::Cancelled, reason, now, &mut ev);
        let result = self.live[i].clone();
        self.pending.extend(ev.into_iter().filter(|(id, _)| *id != order));
        self.retire();
        Some(result)
    }

    fn set_expiry(&mut self, order: OrderId, at: Ts) -> bool {
        match self.live_idx(order) {
            Some(i) if !self.live[i].status.is_terminal() => {
                self.meta[i].expiry = Some(at);
                true
            }
            _ => false,
        }
    }

    fn on_minute(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        quotes: &[(SymbolId, Quote)],
        liq: &dyn LiquidityLookup,
        out: &mut Vec<BrokerEvent>,
    ) {
        let mut ev = std::mem::take(&mut self.pending);
        self.step(ts, bars, quotes, liq, &mut ev);
        self.retire();
        Self::flush(ev, out);
    }

    fn on_halt(&mut self, halt: &Halt) {
        self.halts.record(halt);
    }

    fn on_session_close(&mut self, ts: Ts, out: &mut Vec<BrokerEvent>) {
        let mut ev = std::mem::take(&mut self.pending);
        for i in 0..self.live.len() {
            let o = &self.live[i];
            let carried = o.intent.role == OrderRole::StopLoss
                && matches!(o.status, OrderStatus::New | OrderStatus::PartiallyFilled);
            if o.intent.tif == Tif::Day && !carried {
                self.end_order(i, OrderStatus::Expired, "session close", ts, &mut ev);
            }
        }
        self.retire();
        Self::flush(ev, out);
    }

    fn take_events(&mut self, out: &mut Vec<BrokerEvent>) {
        let ev = std::mem::take(&mut self.pending);
        Self::flush(ev, out);
    }

    fn working(&self) -> &[Order] {
        &self.live
    }

    fn order(&self, id: OrderId) -> Option<&Order> {
        if let Some(i) = self.live_idx(id) {
            return Some(&self.live[i]);
        }
        self.done
            .binary_search_by_key(&id, |o| o.id)
            .ok()
            .map(|i| &self.done[i])
    }
}
