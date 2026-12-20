//! Stage 10 — order manager: approved plans become brackets (entry, stop child, target child,
//! plan expiry); exits cancel the bracket's remaining orders and sell at market (docs/08 §5, 10 §2).

use crate::kernel::{Kernel, OrderRec};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::{DecisionId, IntentId, OrderId, PlanId, SymbolId};
use artha_core::order::{Order, OrderIntent, OrderKind, OrderRole, OrderSide, Tif};
use artha_core::plan::{PlanStatus, TradePlan};
use artha_core::risk::AllocationDecision;
use artha_core::time::Ts;
use artha_core::trade::ExitReason;
use artha_exec::{Broker, BrokerEvent};
use artha_portfolio::{EntryMeta, entry_kind, reservation_amount};
use artha_risk::{ExitOrder, GateSubject};

/// What an intent is built from, besides the ids the kernel assigns.
pub(crate) struct IntentSpec {
    pub key: String,
    pub plan: Option<PlanId>,
    pub decision: DecisionId,
    pub symbol: SymbolId,
    pub side: OrderSide,
    pub qty: i64,
    pub kind: OrderKind,
    pub role: OrderRole,
    pub parent: Option<IntentId>,
    pub oco: Option<u64>,
    pub client_ref: Option<String>,
}

impl Kernel {
    /// A new intent with the next `IntentId`.
    pub(crate) fn intent(&mut self, ts: Ts, spec: IntentSpec) -> OrderIntent {
        let id = IntentId(self.book.next_intent);
        self.book.next_intent += 1;
        OrderIntent {
            id,
            key: spec.key,
            plan: spec.plan,
            decision: spec.decision,
            symbol: spec.symbol,
            side: spec.side,
            qty: spec.qty,
            kind: spec.kind,
            tif: Tif::Day,
            role: spec.role,
            parent: spec.parent,
            oco: spec.oco,
            env: self.inputs.cfg.env,
            created: ts,
            client_ref: spec.client_ref,
        }
    }

    /// Emits `IntentCreated`, submits the intent and records the order; returns it.
    pub(crate) fn submit(
        &mut self,
        ts: Ts,
        intent: OrderIntent,
        exit_reason: Option<ExitReason>,
        evs: &mut Vec<BrokerEvent>,
        out: &mut Vec<OutputEvent>,
    ) -> Order {
        if cfg!(debug_assertions) {
            self.check_new_intent(&intent, out);
        }
        self.emit.push(out, ts, OutputBody::IntentCreated(intent.clone()));
        let order = self.book.broker.submit(intent.clone(), ts);
        if order.intent.id == intent.id {
            self.book
                .orders
                .insert(order.id, OrderRec { intent, exit_reason });
            evs.push(BrokerEvent::Updated(order.clone()));
        } else if cfg!(debug_assertions) {
            self.report_invariant(
                ts,
                &format!("idempotency key {} created a second order", intent.key),
                out,
            );
        }
        order
    }

    /// The bracket of an approved plan: entry, stop child, target child, then the plan expiry.
    pub(crate) fn submit_bracket(
        &mut self,
        ts: Ts,
        plan: &TradePlan,
        alloc: &AllocationDecision,
        decision: DecisionId,
        key: &str,
        out: &mut Vec<OutputEvent>,
    ) {
        let policy = &self.inputs.cfg.policy;
        let kind = entry_kind(&plan.entry);
        let Some(reserve) = reservation_amount(&kind, alloc.qty, self.ask(plan.symbol), policy) else {
            let why = Some("no reservation price".to_owned());
            self.set_plan_status(ts, plan.id, PlanStatus::Cancelled, why, out);
            return;
        };
        let regime = self
            .scan
            .regime
            .as_ref()
            .unwrap_or(&self.models.regime_close)
            .state;
        let entry = self.intent(
            ts,
            IntentSpec {
                key: key.to_owned(),
                plan: Some(plan.id),
                decision,
                symbol: plan.symbol,
                side: OrderSide::Buy,
                qty: alloc.qty,
                kind,
                role: OrderRole::Entry,
                parent: None,
                oco: None,
                client_ref: None,
            },
        );
        let meta = EntryMeta::from_plan(plan, regime);
        if let Err(e) = self.book.portfolio.accept_entry(&entry, meta, reserve, ts) {
            self.set_plan_status(ts, plan.id, PlanStatus::Cancelled, Some(e.to_string()), out);
            return;
        }
        self.emit_ledger(ts, out);
        self.pf_dirty = true;
        let run = self.inputs.cfg.id.as_str().to_owned();
        let child = |role: OrderRole, kind: OrderKind, name: &str| IntentSpec {
            key: format!("{run}:{}:{name}:1", plan.id.0),
            plan: Some(plan.id),
            decision,
            symbol: plan.symbol,
            side: OrderSide::Sell,
            qty: alloc.qty,
            kind,
            role,
            parent: Some(entry.id),
            oco: Some(plan.id.0),
            client_ref: None,
        };
        let stop_spec = child(OrderRole::StopLoss, OrderKind::Stop { px: plan.stop_px }, "stop");
        let target_px = plan.targets.first().map_or(plan.ref_px, |t| t.px);
        let target_spec = child(
            OrderRole::TakeProfit,
            OrderKind::Limit { px: target_px },
            "target",
        );
        let stop = self.intent(ts, stop_spec);
        let target = self.intent(ts, target_spec);
        let mut evs = Vec::new();
        let e = self.submit(ts, entry, None, &mut evs, out);
        let s = self.submit(ts, stop, None, &mut evs, out);
        let t = self.submit(ts, target, None, &mut evs, out);
        self.book.broker.set_expiry(e.id, plan.expiry);
        self.book.broker.take_events(&mut evs);
        self.eval.counts.entry_qty_submitted += alloc.qty;
        if let Some(rec) = self.book.plans.get_mut(&plan.id) {
            rec.entry = Some(e.id);
            rec.stop = Some(s.id);
            rec.target = Some(t.id);
        }
        self.set_plan_status(ts, plan.id, PlanStatus::Working, None, out);
        self.apply_broker_events(ts, evs, out);
    }

    /// Exits the whole position in `sym` at market: cancels its working bracket orders and entries,
    /// passes the exit through the gate, submits it.
    pub(crate) fn exit_position(
        &mut self,
        ts: Ts,
        sym: SymbolId,
        reason: ExitReason,
        out: &mut Vec<OutputEvent>,
    ) {
        if self.book.exits.contains_key(&sym) {
            return;
        }
        let why = format!("exit: {reason:?}");
        let ids: Vec<OrderId> = self
            .book
            .broker
            .working()
            .iter()
            .filter(|o| o.intent.symbol == sym && o.intent.role != OrderRole::Exit)
            .map(|o| o.id)
            .collect();
        let mut evs = Vec::new();
        for id in ids {
            if let Some(o) = self.book.broker.cancel(id, &why, ts) {
                evs.push(BrokerEvent::Updated(o));
            }
            self.book.broker.take_events(&mut evs);
        }
        self.apply_broker_events(ts, evs, out);
        let Some(pos) = self.book.portfolio.positions().get(sym).cloned() else {
            return;
        };
        let run = self.inputs.cfg.id.as_str().to_owned();
        let plan_part = pos.plan.map_or_else(|| "m".to_owned(), |p| p.0.to_string());
        let key = format!("{run}:{plan_part}:exit:{}", self.book.next_exit);
        self.book.next_exit += 1;
        let subject = GateSubject::Exit(ExitOrder {
            symbol: sym,
            side: OrderSide::Sell,
            qty: pos.qty,
        });
        let decision = self.gate(ts, &key, subject, out);
        if !decision.approved {
            return;
        }
        let intent = self.intent(
            ts,
            IntentSpec {
                key,
                plan: pos.plan,
                decision: decision.id,
                symbol: sym,
                side: OrderSide::Sell,
                qty: pos.qty,
                kind: OrderKind::Market,
                role: OrderRole::Exit,
                parent: None,
                oco: None,
                client_ref: None,
            },
        );
        let mut evs = Vec::new();
        let order = self.submit(ts, intent, Some(reason), &mut evs, out);
        if !order.status.is_terminal() {
            self.book.exits.insert(sym, order.id);
        }
        self.book.broker.take_events(&mut evs);
        self.apply_broker_events(ts, evs, out);
    }
}
