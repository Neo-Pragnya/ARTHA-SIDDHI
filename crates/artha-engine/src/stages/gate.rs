//! Stage 9 — risk gate (docs/09 §5): every sized plan, every exit and every manual order is
//! evaluated against the portfolio and the market as released at the decision time.

use crate::kernel::Kernel;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::plan::{PlanStatus, TradePlan};
use artha_core::risk::{AllocationDecision, RiskDecision};
use artha_core::time::Ts;
use artha_risk::{GateInput, GateSubject, MarketView, evaluate};

impl Kernel {
    /// Asks the gate about `subject` (idempotency key `key`), emits the `RiskDecided` and counts
    /// its failed checks.
    pub(crate) fn gate(
        &mut self,
        ts: Ts,
        key: &str,
        subject: GateSubject<'_>,
        out: &mut Vec<OutputEvent>,
    ) -> RiskDecision {
        self.gate_ref(ts, key, subject, None, out)
    }

    /// [`Kernel::gate`] for a manual order: the decision carries the command's `client_ref`.
    pub(crate) fn gate_ref(
        &mut self,
        ts: Ts,
        key: &str,
        subject: GateSubject<'_>,
        client_ref: Option<&str>,
        out: &mut Vec<OutputEvent>,
    ) -> RiskDecision {
        let input = GateInput {
            env: self.inputs.cfg.env,
            key,
            subject,
        };
        let s = input.symbol().index();
        let cal = UsEquityCalendar;
        let day = self.clock.day.unwrap_or_else(|| cal.trading_day_of(ts));
        let bounds = self.clock.bounds.unwrap_or_else(|| cal.session_bounds(day));
        let fs = self
            .models
            .features
            .get(s)
            .map(siddhi_features::SymbolState::features);
        let mv = MarketView {
            now: ts,
            day,
            bounds,
            session: cal.session_at(ts),
            bucket: self.clock.bucket,
            quote: self.market.quotes.get(s).copied().flatten(),
            features_ts: fs.map(|f| f.as_of),
            halted: self.market.halted.get(s).copied().unwrap_or(false),
            pump_score: self.scan.pump.get(s).and_then(|p| p.as_ref().map(|p| p.score)),
            adv20: fs.and_then(|f| f.daily.adv20).unwrap_or(0.0),
            catalysts: self.market.catalysts.get(s).map_or(&[], Vec::as_slice),
            catalysts_since: self.clock.prev_open.unwrap_or(bounds.pre_open),
            universe: &self.inputs.universe,
        };
        let pv = self.book.portfolio.view(ts);
        let mut decision = evaluate(&input, &pv, &mv, &self.inputs.cfg.policy, &mut self.book.gate);
        decision.client_ref = client_ref.map(str::to_owned);
        if decision.approved {
            self.book.approved.insert(decision.id);
        } else {
            for c in decision.failed() {
                self.eval.counts.record_rejection(c);
            }
        }
        self.emit.push(out, ts, OutputBody::RiskDecided(decision.clone()));
        decision
    }

    /// Stages 9 and 10 over this scan's allocation, in allocation order: each plan is gated and,
    /// when approved, its bracket is submitted before the next plan is evaluated.
    pub(crate) fn stage_gate_and_order(
        &mut self,
        ts: Ts,
        plans: &[TradePlan],
        decisions: &[AllocationDecision],
        out: &mut Vec<OutputEvent>,
    ) {
        let run = self.inputs.cfg.id.as_str().to_owned();
        for alloc in decisions {
            let Some(plan) = plans.iter().find(|p| p.id == alloc.plan) else {
                continue;
            };
            let key = format!("{run}:{}:entry:1", plan.id.0);
            let decision = self.gate(ts, &key, GateSubject::Plan { plan, alloc }, out);
            if decision.approved {
                self.eval.counts.plans_funded += 1;
                self.set_plan_status(ts, plan.id, PlanStatus::Approved, None, out);
                self.submit_bracket(ts, plan, alloc, decision.id, &key, out);
            } else {
                let failed: Vec<String> = decision.failed().iter().map(|c| format!("{c:?}")).collect();
                self.set_plan_status(ts, plan.id, PlanStatus::Rejected, Some(failed.join(",")), out);
            }
        }
    }

    /// The symbol's latest ask, dollars.
    pub(crate) fn ask(&self, s: SymbolId) -> Option<f64> {
        self.market
            .quotes
            .get(s.index())
            .copied()
            .flatten()
            .map(|q| q.ask)
    }
}
