//! Stage 8 — allocation and sizing (docs/09 §4): the scan's proposed plans are sized together
//! against the portfolio; one `AllocationDecision` per plan, funded or not.

use crate::kernel::Kernel;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::plan::{PlanStatus, TradePlan};
use artha_core::risk::AllocationDecision;
use artha_core::time::Ts;
use artha_portfolio::{Liquidity, allocate};

impl Kernel {
    /// Stage 8 over this scan's new plans.
    pub(crate) fn stage_allocate(
        &mut self,
        ts: Ts,
        plans: &[TradePlan],
        out: &mut Vec<OutputEvent>,
    ) -> Vec<AllocationDecision> {
        if plans.is_empty() {
            return Vec::new();
        }
        let liq: Vec<Liquidity> = plans
            .iter()
            .map(|p| {
                let s = p.symbol.index();
                let minutes = self.market.minutes_today[s];
                Liquidity {
                    symbol: p.symbol,
                    adv20: self.models.features[s].features().daily.adv20.unwrap_or(0.0),
                    avg_minute_volume: if minutes > 0 {
                        self.market.volume_today[s] / f64::from(minutes)
                    } else {
                        0.0
                    },
                    ask: self.ask(p.symbol),
                }
            })
            .collect();
        let refs: Vec<&TradePlan> = plans.iter().collect();
        let decisions = allocate(
            &refs,
            &self.book.portfolio.view(ts),
            &liq,
            &self.inputs.cfg.policy,
            ts,
        );
        for d in &decisions {
            self.emit.push(out, ts, OutputBody::AllocationDecided(d.clone()));
            if d.qty > 0 {
                self.set_plan_status(ts, d.plan, PlanStatus::Sized, None, out);
            }
        }
        decisions
    }
}
