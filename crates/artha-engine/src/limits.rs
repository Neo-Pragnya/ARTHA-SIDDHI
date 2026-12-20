//! Loss limits and the kill switch after every step (docs/09 §5), and the invariant checks of
//! docs/13 §2 that run after every step in debug builds.

use crate::kernel::Kernel;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::market::Bar;
use artha_core::order::{OrderIntent, OrderKind, OrderRole, OrderSide};
use artha_core::run::RunStatus;
use artha_core::time::Ts;
use artha_core::trade::ExitReason;
use artha_exec::BrokerEvent;
use artha_risk::{LimitAction, check_limits, invariant_failed};

/// Price tolerance of the fill-rule checks, dollars.
const PX_EPS: f64 = 1e-9;

impl Kernel {
    /// Runs `check_limits` on the current portfolio and carries out what it asks.
    pub(crate) fn apply_limits(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        let Some(day) = self.clock.day else { return };
        let actions = check_limits(
            &self.book.portfolio.view(ts),
            &self.inputs.cfg.policy,
            day,
            ts,
            &mut self.book.gate,
        );
        self.carry_out(ts, actions, out);
    }

    /// Carries out limit actions: kill switch event, cancel working entries, flatten.
    pub(crate) fn carry_out(&mut self, ts: Ts, actions: Vec<LimitAction>, out: &mut Vec<OutputEvent>) {
        for a in actions {
            match a {
                LimitAction::KillEngaged { .. } => {
                    let kill = self.book.gate.kill().clone();
                    self.emit.push(out, ts, OutputBody::KillSwitchChanged { kill });
                    self.pf_dirty = true;
                }
                LimitAction::EntriesBlocked { .. } => {}
                LimitAction::CancelWorkingEntries => {
                    self.cancel_working(
                        ts,
                        |r| r == OrderRole::Entry,
                        "limit: cancel working entries",
                        out,
                    );
                }
                LimitAction::FlattenAll => {
                    let syms: Vec<SymbolId> = self
                        .book
                        .portfolio
                        .positions()
                        .all()
                        .iter()
                        .map(|p| p.symbol)
                        .collect();
                    for s in syms {
                        self.exit_position(ts, s, ExitReason::Kill, out);
                    }
                }
            }
        }
    }

    /// Records an invariant failure: the kill switch engages, working entries are cancelled and
    /// the run status becomes `Halted` (docs/02 §11).
    pub(crate) fn report_invariant(&mut self, ts: Ts, detail: &str, out: &mut Vec<OutputEvent>) {
        if self.book.invariant_failures.last().is_some_and(|d| d == detail) {
            return;
        }
        self.book.invariant_failures.push(detail.to_owned());
        self.status = RunStatus::Halted;
        let actions = invariant_failed(&mut self.book.gate, detail, ts);
        self.carry_out(ts, actions, out);
    }

    /// Invariants 1–4 and 8 (ledger and positions) after a step.
    pub(crate) fn check_invariants(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        if let Err(e) = self.book.portfolio.check_invariants() {
            self.report_invariant(ts, &format!("ledger: {e}"), out);
        }
    }

    /// Invariants 6 and 7 for an intent about to be submitted.
    pub(crate) fn check_new_intent(&mut self, intent: &OrderIntent, out: &mut Vec<OutputEvent>) {
        let ts = intent.created;
        if !self.book.approved.contains(&intent.decision) {
            self.report_invariant(
                ts,
                &format!("intent {} without an approved decision", intent.id.0),
                out,
            );
        }
        if intent.role == OrderRole::Entry && self.book.gate.kill().is_engaged() {
            self.report_invariant(
                ts,
                &format!("entry intent {} with the kill switch engaged", intent.id.0),
                out,
            );
        }
    }

    /// Invariants 9–11 on the broker events of one minute close. `triggered` lists the stops that had triggered
    /// before this bar: their remainder is a market sell (docs/10 §3.6), so only a stop's triggering bar is held to
    /// "a stop sell never fills above its stop".
    pub(crate) fn check_fill_rules(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        evs: &[BrokerEvent],
        triggered: &[artha_core::ids::OrderId],
        out: &mut Vec<OutputEvent>,
    ) {
        let mut errors = Vec::new();
        let mut per_symbol: Vec<(SymbolId, i64)> = Vec::new();
        for ev in evs {
            match ev {
                BrokerEvent::Filled(f) => {
                    let Some(rec) = self.book.orders.get(&f.order) else {
                        continue;
                    };
                    let intent = &rec.intent;
                    if intent.created >= ts {
                        errors.push(format!("order {} filled in the step it was created", f.order.0));
                    }
                    let Ok(i) = bars.binary_search_by_key(&f.symbol, |(s, _)| *s) else {
                        errors.push(format!("fill {} without a bar", f.id.0));
                        continue;
                    };
                    let bar = &bars[i].1;
                    if f.side == OrderSide::Buy && (f.px < bar.l - PX_EPS || f.px > bar.h + PX_EPS) {
                        errors.push(format!(
                            "buy fill {} at {} outside [{}, {}]",
                            f.id.0, f.px, bar.l, bar.h
                        ));
                    }
                    if (artha_exec::rules::to_tick(f.side, f.px) - f.px).abs() > PX_EPS {
                        errors.push(format!("fill {} at {} is not on the tick", f.id.0, f.px));
                    }
                    match (f.side, intent.kind) {
                        (OrderSide::Buy, OrderKind::Limit { px }) if f.px > px + PX_EPS => {
                            errors.push(format!("limit buy fill {} above its limit", f.id.0));
                        }
                        (OrderSide::Sell, OrderKind::Stop { px })
                            if f.px > px + PX_EPS && triggered.binary_search(&f.order).is_err() =>
                        {
                            errors.push(format!("stop sell fill {} above its stop", f.id.0));
                        }
                        _ => {}
                    }
                    match per_symbol.iter_mut().find(|(s, _)| *s == f.symbol) {
                        Some(e) => e.1 += f.qty,
                        None => per_symbol.push((f.symbol, f.qty)),
                    }
                }
                BrokerEvent::Updated(o) => {
                    if o.filled_qty > o.intent.qty {
                        errors.push(format!(
                            "order {} filled {} of {}",
                            o.id.0, o.filled_qty, o.intent.qty
                        ));
                    }
                }
            }
        }
        let cap = self.inputs.cfg.policy.exec.max_participation;
        for (s, q) in per_symbol {
            if let Ok(i) = bars.binary_search_by_key(&s, |(x, _)| *x) {
                let limit = (cap * bars[i].1.v).floor() as i64;
                if q > limit {
                    errors.push(format!(
                        "symbol {} filled {q} above the participation cap {limit}",
                        s.0
                    ));
                }
            }
        }
        for e in errors {
            self.report_invariant(ts, &e, out);
        }
    }
}
