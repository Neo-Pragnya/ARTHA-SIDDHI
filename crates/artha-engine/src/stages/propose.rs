//! Stage 7 — strategies (docs/08 §1, §3): every eligible strategy on every eligible candidate;
//! `propose` → `pre_checks` → outcome estimate → calibration → `common_rules` → `cap_per_scan`.

use crate::kernel::{Kernel, PlanRec};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::{PlanId, SymbolId};
use artha_core::inference::{DayTypePosterior, InferenceResult, OutcomeEstimate};
use artha_core::plan::{AbstainCode, Abstention, PlanStatus, StrategyRef, TradePlan};
use artha_core::screener::{Evidence, ScreenerCandidate};
use artha_core::time::Ts;
use artha_strategy::{PlanDraft, Proposal, StrategyContext, Verdict, cap_per_scan, common_rules, pre_checks};
use siddhi_models::{
    DriftInput, OutcomeRequest, RngKey, Shocks, VolInput, estimate_outcome, finish_estimate, hash_tag,
};

/// A plan that passed rows 1–7 and waits for the per-scan cap.
struct Passing {
    draft: PlanDraft,
    outcome: OutcomeEstimate,
}

impl Kernel {
    /// The strategy context of symbol `s` at `ts` for strategy `strategy_id`; `None` before the
    /// first session.
    pub(crate) fn context<'a>(
        &'a self,
        s: usize,
        ts: Ts,
        candidate: &'a ScreenerCandidate,
        inference: &'a InferenceResult,
        day_type: &'a DayTypePosterior,
        strategy_id: &str,
    ) -> Option<StrategyContext<'a>> {
        let day = self.clock.day?;
        let session = self.clock.bounds.as_ref()?;
        let sym = SymbolId(s as u32);
        let fs = self.models.features[s].features();
        let policy = &self.inputs.cfg.policy;
        let atr = fs.intraday.atr_5m.filter(|a| *a > 0.0);
        let equity = self.book.portfolio.view(ts).equity_at_open.dollars();
        let qty_hint = atr.map_or(1.0, |a| (policy.risk_per_trade * equity / a).max(1.0));
        let has_live_plan = self
            .book
            .plans
            .values()
            .any(|r| r.plan.symbol == sym && r.plan.strategy.id == strategy_id);
        Some(StrategyContext {
            as_of: ts,
            day,
            bucket: self.clock.bucket,
            minute_of_session: self.clock.minute(ts).unwrap_or(0),
            symbol: &self.inputs.universe.symbols[s],
            features: fs,
            candidate,
            inference,
            day_type,
            session,
            cost: &policy.exec,
            flat_by: self.clock.flat_by,
            qty_hint,
            has_position: self.book.portfolio.positions().get(sym).is_some(),
            has_live_plan,
            last_stop_out: self.book.last_stop_out[s],
        })
    }

    /// The outcome estimate of a draft: simulation (or closed form), calibration, costs.
    fn outcome(
        &self,
        ctx: &StrategyContext<'_>,
        draft: &PlanDraft,
        strategy: &StrategyRef,
    ) -> Result<OutcomeEstimate, String> {
        let cfg = &self.inputs.cfg.siddhi;
        let s = ctx.symbol.id;
        let entry = draft.entry_px();
        let target = draft.targets.first().map(|t| t.px).ok_or("no target")?;
        let sigma_open = self.models.sigma_open[s.index()].ok_or("no sigma at the open")?;
        let risk = (entry - draft.stop_px).abs();
        let slip = draft.stop_px * self.inputs.cfg.policy.exec.stop_slippage_bps / 1e4;
        let req = OutcomeRequest {
            side: draft.side,
            entry,
            stop: draft.stop_px,
            target,
            horizon_min: draft.horizon_min(),
            minute: ctx.minute_of_session,
            vol: VolInput::Seasonal {
                sigma2_day: ctx.inference.vol.sigma_day.powi(2),
                seasonal: self.models.vol.seasonal(),
            },
            drift: DriftInput::Posterior {
                path_5m: &ctx.day_type.drift_path,
                sigma_day: sigma_open,
                shrink: cfg.drift_shrink,
                cap: cfg.drift_cap,
            },
            shocks: Shocks::StudentT(cfg.outcome_t_dof),
            pairs: cfg.outcome_pairs,
            stop_slip_r: if risk > 0.0 { slip / risk } else { 0.0 },
        };
        let tag = hash_tag(&format!("{}@{}", strategy.id, strategy.version));
        let key = RngKey::outcome(self.inputs.cfg.seed, s, ctx.as_of, tag);
        let raw = estimate_outcome(&req, cfg.outcome_method, &key).map_err(|e| e.to_string())?;
        let p = self.models.calibrator.calibrate(&strategy.id, raw.p_target);
        Ok(finish_estimate(
            &raw,
            p,
            draft.est_cost_per_share,
            draft.r_per_share,
        ))
    }

    /// Stage 7: returns the plans proposed at this scan (status `Proposed`).
    pub(crate) fn stage_propose(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) -> Vec<TradePlan> {
        let cfg = &self.inputs.cfg.strategies;
        let mut passing: Vec<Passing> = Vec::new();
        let mut abstained: Vec<Abstention> = Vec::new();
        for cand in self.scan.candidates.iter().filter(|c| c.eligible) {
            let s = cand.symbol.index();
            let (Some(inf), Some(post)) = (&self.scan.inference[s], &self.scan.posterior[s]) else {
                continue;
            };
            for strat in self.inputs.registry.eligible(self.clock.bucket) {
                let Some(ctx) = self.context(s, ts, cand, inf, post, strat.id()) else {
                    continue;
                };
                let sref = strat.reference();
                let mut abstain = |code: AbstainCode, detail: Vec<Evidence>| {
                    abstained.push(Abstention {
                        symbol: cand.symbol,
                        as_of: ts,
                        strategy: sref.clone(),
                        code,
                        detail,
                    });
                };
                match strat.propose(&ctx) {
                    Proposal::Skip => {}
                    Proposal::Abstain(code, ev) => match pre_checks(cfg, &ctx) {
                        Verdict::Skip => {}
                        Verdict::Abstain(c, e) => abstain(c, e),
                        Verdict::Pass => abstain(code, ev),
                    },
                    Proposal::Plan(draft) => match pre_checks(cfg, &ctx) {
                        Verdict::Skip => {}
                        Verdict::Abstain(c, e) => abstain(c, e),
                        Verdict::Pass => match self.outcome(&ctx, &draft, &strat.reference()) {
                            Err(e) => abstain(
                                AbstainCode::NoSetup,
                                vec![Evidence::info("outcome.error", None).with_note(e)],
                            ),
                            Ok(outcome) => match common_rules(cfg, &ctx, &draft, &outcome) {
                                Verdict::Pass => passing.push(Passing { draft, outcome }),
                                Verdict::Abstain(c, e) => abstain(c, e),
                                Verdict::Skip => {}
                            },
                        },
                    },
                }
            }
        }
        let keep = cap_per_scan(
            cfg,
            &passing.iter().map(|p| p.outcome.exp_r_net_lo).collect::<Vec<_>>(),
        );
        for a in abstained {
            self.eval.counts.record_abstention(a.code);
            self.emit.push(out, ts, OutputBody::Abstained(a));
        }
        let day = self.clock.day;
        let mut plans = Vec::new();
        for (p, kept) in passing.into_iter().zip(keep) {
            if !kept {
                let a = Abstention {
                    symbol: p.draft.symbol,
                    as_of: ts,
                    strategy: p.draft.strategy.clone(),
                    code: AbstainCode::LowConfidence,
                    detail: vec![
                        Evidence::info(
                            "outcome.exp_r_net_lo",
                            artha_core::num::finite(p.outcome.exp_r_net_lo),
                        )
                        .with_note("below the per-scan cap"),
                    ],
                };
                self.eval.counts.record_abstention(a.code);
                self.emit.push(out, ts, OutputBody::Abstained(a));
                continue;
            }
            let id = PlanId(self.book.next_plan);
            self.book.next_plan += 1;
            let plan = p.draft.into_plan(id, p.outcome);
            debug_assert_eq!(plan.status, PlanStatus::Proposed);
            self.emit.push(out, ts, OutputBody::PlanProposed(plan.clone()));
            self.eval.counts.plans_proposed += 1;
            if self.book.shadow.track(&plan, ts)
                && let Some(d) = day
            {
                self.book.shadow_plans.insert(id, (plan.clone(), d));
            }
            self.book.plans.insert(
                id,
                PlanRec {
                    plan: plan.clone(),
                    entry: None,
                    stop: None,
                    target: None,
                    entered: false,
                },
            );
            plans.push(plan);
        }
        plans
    }
}
