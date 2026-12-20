//! Stage 1 — broker simulation: the paper broker and the shadow tracker advance by one minute close.
//! Orders created later in the same step can fill no earlier than the next bar (docs/02 §4).

use crate::kernel::{Book, Kernel};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::market::{Bar, Halt, Quote};
use artha_core::time::Ts;
use artha_core::trade::PlanResolution;
use artha_eval::PlanOutcome;
use artha_exec::Broker;
use siddhi_models::CalCase;

impl Book {
    /// A halt starts or ends: the broker queues orders, the shadow tracker pauses the symbol.
    pub(crate) fn broker_on_halt(&mut self, halt: &Halt) {
        self.broker.on_halt(halt);
        self.shadow.on_halt(halt);
    }
}

impl Kernel {
    /// Stage 1 at a minute close, then the marks of open positions.
    pub(crate) fn stage_broker(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        quotes: &[(SymbolId, Quote)],
        out: &mut Vec<OutputEvent>,
    ) {
        let mut evs = Vec::new();
        // Stops that triggered in an earlier bar sell their remainder at market (docs/10 §3.6); the fill-rule check
        // holds only a stop's triggering bar to "never above the stop".
        let triggered = if cfg!(debug_assertions) {
            self.book.broker.triggered_stops()
        } else {
            Vec::new()
        };
        self.book
            .broker
            .on_minute(ts, bars, quotes, &self.book.liq, &mut evs);
        if cfg!(debug_assertions) {
            self.check_fill_rules(ts, bars, &evs, &triggered, out);
        }
        // 2. Ledger and positions for every fill; order updates.
        self.apply_broker_events(ts, evs, out);
        let mut res = Vec::new();
        self.book.shadow.on_minute(ts, bars, quotes, &mut res);
        self.on_resolutions(ts, res, out);
        let held: Vec<(SymbolId, f64)> = self
            .book
            .portfolio
            .positions()
            .all()
            .iter()
            .filter_map(|p| {
                bars.binary_search_by_key(&p.symbol, |(s, _)| *s)
                    .ok()
                    .map(|i| (p.symbol, bars[i].1.c))
            })
            .collect();
        if !held.is_empty() {
            self.book.portfolio.mark_all(&held);
        }
    }

    /// Stage 1 at the session close: `Day` orders expire, shadow plans resolve.
    pub(crate) fn stage_broker_close(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        let mut evs = Vec::new();
        self.book.broker.on_session_close(ts, &mut evs);
        self.apply_broker_events(ts, evs, out);
        let mut res = Vec::new();
        self.book.shadow.on_session_close(ts, &mut res);
        self.on_resolutions(ts, res, out);
    }

    /// Emits shadow resolutions and feeds them to the calibration set and the inference record.
    pub(crate) fn on_resolutions(&mut self, ts: Ts, res: Vec<PlanResolution>, out: &mut Vec<OutputEvent>) {
        for r in res {
            if let Some((plan, day)) = self.book.tracked.remove(&r.plan) {
                let outcome = PlanOutcome::new(&plan, &r, day);
                // Every entered case, real or shadow, enters the calibration set (docs/07 §7.1).
                if outcome.entered {
                    self.eval.cal_cases.push(CalCase {
                        strategy: plan.strategy.id.clone(),
                        p_raw: plan.outcome.p_target.raw,
                        hit: outcome.target,
                    });
                }
                if plan.shadow_reason.is_some() {
                    self.book
                        .shadow_cooldown
                        .insert((plan.strategy.id.clone(), plan.symbol), r.resolved);
                } else {
                    self.eval.counts.shadow.add(&plan, &r);
                    self.eval.record.plans.push(outcome);
                }
                self.eval.resolutions.push((plan, r));
            }
            self.emit.push(out, ts, OutputBody::PlanResolved(r));
        }
    }
}
