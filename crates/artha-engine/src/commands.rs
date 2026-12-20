//! Console commands, applied as input events at a step boundary (docs/02 §6, docs/03 §8).

use crate::kernel::Kernel;
use crate::stages::orders::IntentSpec;
use artha_core::events::{Command, OutputBody, OutputEvent};
use artha_core::ids::{OrderId, SymbolId};
use artha_core::order::{OrderKind, OrderRole, OrderSide};
use artha_core::time::{BucketId, Ts};
use artha_core::trade::ExitReason;
use artha_exec::{Broker, BrokerEvent};
use artha_portfolio::{EntryMeta, reservation_amount};
use artha_risk::{ExitOrder, GateSubject, ManualEntry, engage_kill};

/// The fields of a `Command::ManualOrder`.
struct ManualOrder {
    symbol: SymbolId,
    side: OrderSide,
    qty: i64,
    kind: OrderKind,
    stop_px: Option<f64>,
    client_ref: Option<String>,
}

impl Kernel {
    /// Applies one command.
    pub(crate) fn on_command(&mut self, ts: Ts, cmd: &Command, out: &mut Vec<OutputEvent>) {
        self.book.commands += 1;
        self.book.last_command = Some(cmd.clone());
        match cmd {
            Command::ManualOrder {
                symbol,
                side,
                qty,
                kind,
                stop_px,
                client_ref,
            } => {
                let order = ManualOrder {
                    symbol: *symbol,
                    side: *side,
                    qty: *qty,
                    kind: *kind,
                    stop_px: *stop_px,
                    client_ref: client_ref.clone(),
                };
                self.manual_order(ts, order, out);
            }
            Command::CancelOrder { order } => self.cancel_order(ts, *order, out),
            Command::ClosePosition { symbol } => {
                if self.book.portfolio.positions().get(*symbol).is_some() {
                    self.exit_position(ts, *symbol, ExitReason::Manual, out);
                } else {
                    self.refuse(ts, Some(*symbol), "no position to close".into(), out);
                }
            }
            Command::KillSwitch { engage, reason } => {
                if *engage {
                    let actions = engage_kill(&mut self.book.gate, reason, ts, &self.inputs.cfg.policy);
                    self.carry_out(ts, actions, out);
                } else if self.book.gate.disarm() {
                    let kill = self.book.gate.kill().clone();
                    self.emit.push(out, ts, OutputBody::KillSwitchChanged { kill });
                    self.pf_dirty = true;
                }
            }
            Command::SetStrategyEnabled { id, enabled } => {
                if let Err(e) = self.inputs.registry.set_enabled(id, *enabled) {
                    self.refuse(ts, None, e.to_string(), out);
                }
            }
        }
    }

    /// A refused command is reported as a `DataFault` with code `command_refused`.
    fn refuse(&mut self, ts: Ts, symbol: Option<SymbolId>, detail: String, out: &mut Vec<OutputEvent>) {
        self.fault(out, ts, symbol, "command_refused", detail);
    }

    fn cancel_order(&mut self, ts: Ts, order: OrderId, out: &mut Vec<OutputEvent>) {
        let mut evs = Vec::new();
        let Some(o) = self.book.broker.cancel(order, "cancelled by command", ts) else {
            self.refuse(ts, None, format!("order {} is unknown or finished", order.0), out);
            return;
        };
        evs.push(BrokerEvent::Updated(o));
        self.book.broker.take_events(&mut evs);
        self.apply_broker_events(ts, evs, out);
    }

    fn manual_order(&mut self, ts: Ts, order: ManualOrder, out: &mut Vec<OutputEvent>) {
        let ManualOrder {
            symbol,
            side,
            qty,
            kind,
            stop_px,
            client_ref,
        } = order;
        let cref = client_ref.as_deref();
        if self.in_burn_in() {
            self.refuse(
                ts,
                Some(symbol),
                "manual orders are refused during burn-in".into(),
                out,
            );
            return;
        }
        if symbol.index() >= self.inputs.n() {
            self.refuse(ts, Some(symbol), "unknown symbol".into(), out);
            return;
        }
        let held = self.book.portfolio.positions().get(symbol).map_or(0, |p| p.qty);
        let run = self.inputs.cfg.id.as_str().to_owned();
        let n = self.book.next_manual;
        self.book.next_manual += 1;
        if side == OrderSide::Sell && held > 0 {
            // A sell that reduces a position is an exit (docs/09 §5).
            let key = format!("{run}:m:exit:{n}");
            let d = self.gate_ref(
                ts,
                &key,
                GateSubject::Exit(ExitOrder { symbol, side, qty }),
                cref,
                out,
            );
            if d.approved {
                let spec = IntentSpec {
                    key,
                    plan: None,
                    decision: d.id,
                    symbol,
                    side,
                    qty,
                    kind,
                    role: OrderRole::Exit,
                    parent: None,
                    oco: None,
                    client_ref: client_ref.clone(),
                };
                let intent = self.intent(ts, spec);
                let mut evs = Vec::new();
                self.submit(ts, intent, Some(ExitReason::Manual), &mut evs, out);
                self.book.broker.take_events(&mut evs);
                self.apply_broker_events(ts, evs, out);
            }
            return;
        }
        let key = format!("{run}:m:entry:{n}");
        let entry = ManualEntry {
            symbol,
            side,
            qty,
            kind,
            stop_px,
            bucket: None,
        };
        let d = self.gate_ref(ts, &key, GateSubject::Manual(entry), cref, out);
        if !d.approved {
            return;
        }
        let ask = self.ask(symbol);
        let bucket = self.clock.bucket.unwrap_or(BucketId::Open);
        let regime = self
            .scan
            .regime
            .as_ref()
            .unwrap_or(&self.models.regime_close)
            .state;
        let Some(reserve) = reservation_amount(&kind, qty, ask, &self.inputs.cfg.policy) else {
            self.refuse(ts, Some(symbol), "no reservation price".into(), out);
            return;
        };
        let spec = IntentSpec {
            key: key.clone(),
            plan: None,
            decision: d.id,
            symbol,
            side,
            qty,
            kind,
            role: OrderRole::Entry,
            parent: None,
            oco: None,
            client_ref: client_ref.clone(),
        };
        let intent = self.intent(ts, spec);
        let meta = EntryMeta::manual(bucket, stop_px, regime);
        if let Err(e) = self.book.portfolio.accept_entry(&intent, meta, reserve, ts) {
            self.refuse(ts, Some(symbol), e.to_string(), out);
            return;
        }
        self.emit_ledger(ts, out);
        self.pf_dirty = true;
        let entry_id = intent.id;
        let mut evs = Vec::new();
        self.submit(ts, intent, None, &mut evs, out);
        if let Some(px) = stop_px {
            let spec = IntentSpec {
                key: format!("{run}:m:stop:{n}"),
                plan: None,
                decision: d.id,
                symbol,
                side: OrderSide::Sell,
                qty,
                kind: OrderKind::Stop { px },
                role: OrderRole::StopLoss,
                parent: Some(entry_id),
                oco: None,
                client_ref: client_ref.clone(),
            };
            let stop = self.intent(ts, spec);
            self.submit(ts, stop, None, &mut evs, out);
        }
        self.book.broker.take_events(&mut evs);
        self.apply_broker_events(ts, evs, out);
    }
}
