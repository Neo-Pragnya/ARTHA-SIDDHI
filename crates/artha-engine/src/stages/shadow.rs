//! Shadow plans (docs/08 §3, docs/07 §7.1, ADR 015): well-formed setups kept only so that calibration
//! learns from the whole range of `p_raw`. A shadow plan is tracked and resolved like any plan; it is
//! never ranked, sized, gated or ordered, and reserves no cash, bucket budget or slot.
//!
//! Limits: one tracked case per (strategy, symbol); a real plan supersedes a live shadow plan of the
//! same strategy and symbol that has not entered; a cool-down after a shadow plan resolves; at most
//! `max_shadow_per_scan` new ones per scan (not during burn-in), highest `p_raw` first, ties by input
//! position; none while `max_live_shadow` are live.

use crate::kernel::{Kernel, PlanRec};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::{PlanId, SymbolId};
use artha_core::inference::OutcomeEstimate;
use artha_core::plan::{AbstainCode, PlanStatus, Side, TradePlan};
use artha_core::time::Ts;
use artha_strategy::PlanDraft;
use std::collections::BTreeSet;

/// A well-formed setup that may become a shadow plan.
pub(crate) struct ShadowCand {
    draft: PlanDraft,
    outcome: OutcomeEstimate,
    /// Input position in the scan (tie-break).
    pos: usize,
    /// The abstention code it comes from (`BurnIn` during burn-in).
    reason: AbstainCode,
}

impl ShadowCand {
    /// A candidate from a draft, its outcome estimate, its input position and the reason.
    pub(crate) fn new(draft: PlanDraft, outcome: OutcomeEstimate, pos: usize, reason: AbstainCode) -> Self {
        Self {
            draft,
            outcome,
            pos,
            reason,
        }
    }

    fn key(&self) -> (String, SymbolId) {
        (self.draft.strategy.id.clone(), self.draft.symbol)
    }
}

impl Kernel {
    /// Shadow plans tracked and not yet resolved.
    pub(crate) fn live_shadow(&self) -> usize {
        self.book
            .tracked
            .values()
            .filter(|(p, _)| p.status == PlanStatus::Shadow)
            .count()
    }

    /// Chooses which candidates become shadow plans and gives them ids: `(candidate index, plan id)`, in id
    /// order. `new_real` are the (strategy, symbol) keys of the real plans proposed at this scan.
    pub(crate) fn choose_shadow(
        &mut self,
        ts: Ts,
        cands: &[ShadowCand],
        new_real: &[(String, SymbolId)],
        burn_in: bool,
    ) -> Vec<(usize, PlanId)> {
        if cands.is_empty() {
            return Vec::new();
        }
        let cfg = &self.inputs.cfg.strategies;
        let mut live: BTreeSet<(String, SymbolId)> = self
            .book
            .tracked
            .values()
            .map(|(p, _)| (p.strategy.id.clone(), p.symbol))
            .collect();
        live.extend(new_real.iter().cloned());
        let mut order: Vec<usize> = (0..cands.len()).collect();
        let p_raw =
            |i: usize| artha_core::num::finite(cands[i].outcome.p_target.raw).unwrap_or(f64::NEG_INFINITY);
        order.sort_by(|&a, &b| {
            p_raw(b)
                .total_cmp(&p_raw(a))
                .then(cands[a].pos.cmp(&cands[b].pos))
        });
        let per_scan = if burn_in {
            usize::MAX
        } else {
            cfg.max_shadow_per_scan as usize
        };
        let max_live = cfg.max_live_shadow as usize;
        let cooldown = i64::from(cfg.shadow_cooldown_min);
        let mut n_live = self.live_shadow();
        let mut chosen = Vec::new();
        for i in order {
            if chosen.len() >= per_scan || n_live >= max_live {
                break;
            }
            let c = &cands[i];
            let key = c.key();
            let cooling = self
                .book
                .shadow_cooldown
                .get(&key)
                .is_some_and(|t| ts.minutes_since(*t) < cooldown);
            // The shadow tracker follows long plans with a target only.
            let trackable = c.draft.side == Side::Long && !c.draft.targets.is_empty();
            if live.contains(&key) || cooling || !trackable {
                continue;
            }
            live.insert(key);
            n_live += 1;
            let id = PlanId(self.book.next_plan);
            self.book.next_plan += 1;
            chosen.push((i, id));
        }
        chosen
    }

    /// Emits and tracks the chosen shadow plans (status `Shadow`), in id order.
    pub(crate) fn add_shadow_plans(
        &mut self,
        ts: Ts,
        cands: Vec<ShadowCand>,
        chosen: &[(usize, PlanId)],
        out: &mut Vec<OutputEvent>,
    ) {
        if chosen.is_empty() {
            return;
        }
        let mut cands: Vec<Option<ShadowCand>> = cands.into_iter().map(Some).collect();
        for &(i, id) in chosen {
            let Some(c) = cands.get_mut(i).and_then(Option::take) else {
                continue;
            };
            let mut plan = c.draft.into_plan(id, c.outcome);
            plan.status = PlanStatus::Shadow;
            plan.shadow_reason = Some(c.reason);
            if c.reason == AbstainCode::BurnIn {
                self.burn_in.plans += 1;
            }
            self.emit.push(out, ts, OutputBody::PlanProposed(plan.clone()));
            if self.book.shadow.track(&plan, ts)
                && let Some(d) = self.clock.day
            {
                self.book.tracked.insert(id, (plan, d));
            }
        }
    }

    /// Records a real plan: supersedes a not-entered shadow plan of the same strategy and symbol, is
    /// emitted, followed by the shadow tracker and kept until it ends.
    pub(crate) fn add_real_plan(&mut self, ts: Ts, plan: &TradePlan, out: &mut Vec<OutputEvent>) {
        debug_assert_eq!(plan.status, PlanStatus::Proposed);
        self.supersede_shadow(ts, plan, out);
        self.emit.push(out, ts, OutputBody::PlanProposed(plan.clone()));
        self.eval.counts.plans_proposed += 1;
        if self.book.shadow.track(plan, ts)
            && let Some(d) = self.clock.day
        {
            self.book.tracked.insert(plan.id, (plan.clone(), d));
        }
        self.book.plans.insert(
            plan.id,
            PlanRec {
                plan: plan.clone(),
                entry: None,
                stop: None,
                target: None,
                entered: false,
            },
        );
    }

    /// A real plan takes the place of a live shadow plan of its strategy and symbol that has not entered:
    /// that shadow plan becomes `Superseded` and is not resolved. One that has entered runs on.
    fn supersede_shadow(&mut self, ts: Ts, real: &TradePlan, out: &mut Vec<OutputEvent>) {
        let ids: Vec<PlanId> = self
            .book
            .tracked
            .iter()
            .filter(|(id, (p, _))| {
                p.status == PlanStatus::Shadow
                    && p.symbol == real.symbol
                    && p.strategy.id == real.strategy.id
                    && !self.book.shadow.is_entered(**id)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.book.shadow.untrack(id);
            self.book.tracked.remove(&id);
            self.emit.push(
                out,
                ts,
                OutputBody::PlanStatusChanged {
                    plan: id,
                    status: PlanStatus::Superseded,
                    reason: Some(format!("superseded by plan {}", real.id.0)),
                },
            );
        }
    }
}

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod tests;
