//! Stage 3 — position management (docs/08 §5): time stop, flat by, and invalidation after each
//! 5-minute scan. Stops and targets are the bracket's own orders at the broker.
//!
//! Reading: stage 3 runs before stage 4, so invalidation is checked on the minute after a scan,
//! against the candidate, inference and features of that scan (the completed 5-minute bar).

use crate::kernel::Kernel;
use artha_core::events::OutputEvent;
use artha_core::ids::SymbolId;
use artha_core::order::OrderRole;
use artha_core::time::Ts;
use artha_core::trade::ExitReason;
use artha_exec::Broker;

impl Kernel {
    /// Stage 3 at a minute close.
    pub(crate) fn stage_manage(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        if !self.clock.in_session {
            return;
        }
        let invalidation = std::mem::take(&mut self.scan.invalidation_due);
        let flat = ts >= self.clock.flat_by;
        if flat {
            self.cancel_working(ts, |r| r == OrderRole::Entry, "flat by", out);
        }
        let held: Vec<(SymbolId, Option<artha_core::ids::PlanId>)> = self
            .book
            .portfolio
            .positions()
            .all()
            .iter()
            .map(|p| (p.symbol, p.plan))
            .collect();
        for (sym, plan) in held {
            if self.book.exits.contains_key(&sym) {
                continue;
            }
            let rec = plan.and_then(|p| self.book.plans.get(&p));
            let reason = if flat {
                Some(ExitReason::SessionEnd)
            } else if rec.is_some_and(|r| ts >= r.plan.time_stop) {
                Some(ExitReason::TimeStop)
            } else if invalidation && plan.is_some_and(|p| self.invalidation_code(p, ts).is_some()) {
                Some(ExitReason::Invalidated)
            } else {
                None
            };
            if let Some(r) = reason {
                self.exit_position(ts, sym, r, out);
            }
        }
    }

    /// The invalidation code of an open plan's strategy at `ts`, from the latest scan's evidence.
    fn invalidation_code(&self, plan: artha_core::ids::PlanId, ts: Ts) -> Option<String> {
        let rec = self.book.plans.get(&plan)?;
        let s = rec.plan.symbol.index();
        let strategy = self.inputs.registry.get(&rec.plan.strategy.id)?;
        let cand = self.scan.by_symbol.get(s)?.as_ref()?;
        let inf = self.scan.inference.get(s)?.as_ref()?;
        let post = self.scan.posterior.get(s)?.as_ref()?;
        let ctx = self.context(s, ts, cand, inf, post, strategy.id())?;
        strategy.invalidated(&ctx, &rec.plan)
    }

    /// Cancels every working order whose role matches `pick`, then books the cascades.
    pub(crate) fn cancel_working(
        &mut self,
        ts: Ts,
        pick: impl Fn(OrderRole) -> bool,
        reason: &str,
        out: &mut Vec<OutputEvent>,
    ) {
        let ids: Vec<_> = self
            .book
            .broker
            .working()
            .iter()
            .filter(|o| pick(o.intent.role))
            .map(|o| o.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let mut evs = Vec::new();
        for id in ids {
            if let Some(o) = self.book.broker.cancel(id, reason, ts) {
                evs.push(artha_exec::BrokerEvent::Updated(o));
            }
            self.book.broker.take_events(&mut evs);
        }
        self.apply_broker_events(ts, evs, out);
    }
}
