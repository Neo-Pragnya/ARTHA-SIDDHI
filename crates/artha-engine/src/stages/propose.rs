//! Stage 7 — strategies (docs/08 §1, §3): every eligible strategy on every eligible candidate;
//! `propose` → `pre_checks` → outcome estimate → calibration → `common_rules` → `cap_per_scan`.
//! Well-formed setups (rows 1–6) that fail row 7 or row 8, and every well-formed setup during burn-in,
//! are offered to the shadow-plan selection of [`super::shadow`] (docs/08 §3, ADR 015).

use crate::kernel::Kernel;
use crate::stages::shadow::ShadowCand;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::{PlanId, SymbolId};
use artha_core::inference::{
    CalibrationStatus, DayTypePosterior, InferenceResult, OutcomeEntryModel, OutcomeEstimate, OutcomeMethod,
};
use artha_core::plan::{AbstainCode, Abstention, EntrySpec, StrategyRef, TradePlan};
use artha_core::screener::{Evidence, ScreenerCandidate};
use artha_core::time::Ts;
use artha_strategy::{
    PlanDraft, Proposal, StrategyContext, Verdict, cap_per_scan, common_rules, data_rejection, plan_checks,
    pre_checks,
};
use siddhi_models::{
    DriftInput, EntryKind, EntryStage, OutcomeRequest, RngKey, Shocks, VolInput, estimate_outcome,
    finish_estimate, hash_tag,
};

/// A plan that passed rows 1–7 and waits for the per-scan cap; `pos` is its input position in the scan.
struct Passing {
    draft: PlanDraft,
    outcome: OutcomeEstimate,
    pos: usize,
}

/// An abstention and the index of the shadow candidate made from the same setup, if any.
struct Abstained {
    abstention: Abstention,
    shadow: Option<usize>,
}

/// What a passing plan became after the per-scan cap, in input order.
enum Tail {
    /// Kept: a real plan.
    Real(Box<TradePlan>),
    /// Beyond the cap: an abstention (and maybe a shadow candidate).
    Capped(Abstained),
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
        // Row 3 counts real plans only: a live shadow plan never blocks a real one.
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

    /// The outcome estimate of a draft: simulation (or closed form), calibration, costs; and the evidence the
    /// estimate adds to the plan (the level correction of an `Uncalibrated` probability, docs/07 §7.2).
    fn outcome(
        &self,
        ctx: &StrategyContext<'_>,
        draft: &PlanDraft,
        strategy: &StrategyRef,
    ) -> Result<(OutcomeEstimate, Vec<Evidence>), String> {
        let cfg = &self.inputs.cfg.siddhi;
        let s = ctx.symbol.id;
        let entry = draft.entry_px();
        let target = draft.targets.first().map(|t| t.px).ok_or("no target")?;
        let sigma_open = self.models.sigma_open[s.index()].ok_or("no sigma at the open")?;
        let risk = (entry - draft.stop_px).abs();
        let slip = draft.stop_px * self.inputs.cfg.policy.exec.stop_slippage_bps / 1e4;
        // The conditional entry model (docs/07 §6.2): paths start at the last close and must reach the entry
        // before it expires; one day type per antithetic pair, in proportion to the posterior.
        let entry_stage = (cfg.outcome_entry_model == OutcomeEntryModel::Conditional
            && cfg.outcome_method == OutcomeMethod::MonteCarlo)
            .then(|| EntryStage {
                last_px: draft.ref_px,
                kind: match draft.entry {
                    EntrySpec::Market => EntryKind::AtMarket,
                    EntrySpec::Limit { .. } => EntryKind::Fall,
                    EntrySpec::StopLimit { .. } => EntryKind::Rise,
                },
                window_min: draft.expiry.minutes_since(draft.created).max(0) as u32,
                weights: ctx.day_type.probs.map(|p| p.p),
                type_paths: &ctx.day_type.type_drift_paths,
            });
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
            entry_stage,
        };
        let tag = hash_tag(&format!("{}@{}", strategy.id, strategy.version));
        let key = RngKey::outcome(self.inputs.cfg.seed, s, ctx.as_of, tag);
        let raw = estimate_outcome(&req, cfg.outcome_method, &key).map_err(|e| e.to_string())?;
        let p = self.models.calibrator.calibrate(&strategy.id, raw.p_target);
        let mut evidence = Vec::new();
        if p.status == CalibrationStatus::Uncalibrated
            && let Some(l) = self.models.calibrator.level()
        {
            let note = "level correction below 20 pooled cases: p = p_raw + w0·δ0";
            evidence.push(Evidence::info("calibration.level_delta", Some(l.delta)).with_note(note));
            evidence.push(Evidence::info("calibration.level_weight", Some(l.weight)));
            evidence.push(Evidence::info("calibration.level_n", Some(f64::from(l.n))));
        }
        if raw.low_entry_support {
            let note = "fewer than 256 simulated paths entered: the estimate is the immediate one";
            evidence.push(Evidence::info("outcome.low_entry_support", raw.p_entry).with_note(note));
        }
        let est = finish_estimate(&raw, p, draft.est_cost_per_share, draft.r_per_share);
        Ok((est, evidence))
    }

    /// Runs every eligible strategy on every eligible candidate: setups that passed rows 1–7, the
    /// abstentions in input order, and the shadow candidates (well-formed setups that failed row 7, or
    /// every well-formed setup during burn-in).
    fn evaluate_setups(&self, ts: Ts) -> (Vec<Passing>, Vec<Abstained>, Vec<ShadowCand>) {
        let burn_in = self.in_burn_in();
        let cfg = &self.inputs.cfg.strategies;
        let shadow_on = burn_in || cfg.shadow_enabled;
        let mut passing: Vec<Passing> = Vec::new();
        let mut abstained: Vec<Abstained> = Vec::new();
        let mut cands: Vec<ShadowCand> = Vec::new();
        let mut pos = 0usize;
        for cand in &self.scan.candidates {
            // Row 1 of docs/08 §3 for an ineligible candidate: a data rejection (not warm, stale,
            // halted) is an abstention of every playbook of the bucket; any other rejection is a skip.
            if !cand.eligible {
                if let Some((code, detail)) = data_rejection(cand) {
                    for strat in self.inputs.registry.eligible(self.clock.bucket) {
                        abstained.push(Abstained {
                            abstention: Abstention {
                                symbol: cand.symbol,
                                as_of: ts,
                                strategy: strat.reference(),
                                code,
                                detail: detail.clone(),
                                plan: None,
                            },
                            shadow: None,
                        });
                    }
                }
                continue;
            }
            let s = cand.symbol.index();
            let (Some(inf), Some(post)) = (&self.scan.inference[s], &self.scan.posterior[s]) else {
                continue;
            };
            for strat in self.inputs.registry.eligible(self.clock.bucket) {
                let Some(ctx) = self.context(s, ts, cand, inf, post, strat.id()) else {
                    continue;
                };
                let sref = strat.reference();
                let abstention = |code: AbstainCode, detail: Vec<Evidence>| Abstention {
                    symbol: cand.symbol,
                    as_of: ts,
                    strategy: sref.clone(),
                    code,
                    detail,
                    plan: None,
                };
                let setup = match strat.propose(&ctx) {
                    Proposal::Skip => continue,
                    Proposal::Abstain(code, ev) => match pre_checks(cfg, &ctx) {
                        Verdict::Skip => continue,
                        Verdict::Abstain(c, e) => Err(abstention(c, e)),
                        Verdict::Pass => Err(abstention(code, ev)),
                    },
                    Proposal::Plan(draft) => match pre_checks(cfg, &ctx) {
                        Verdict::Skip => continue,
                        Verdict::Abstain(c, e) => Err(abstention(c, e)),
                        Verdict::Pass => match self.outcome(&ctx, &draft, &sref) {
                            Err(e) => Err(abstention(
                                AbstainCode::NoSetup,
                                vec![Evidence::info("outcome.error", None).with_note(e)],
                            )),
                            Ok((outcome, evidence)) => {
                                let mut draft = draft;
                                draft.evidence.extend(evidence);
                                Ok((draft, outcome))
                            }
                        },
                    },
                };
                let (draft, outcome) = match setup {
                    Err(a) => {
                        abstained.push(Abstained {
                            abstention: a,
                            shadow: None,
                        });
                        continue;
                    }
                    Ok(x) => x,
                };
                pos += 1;
                match common_rules(cfg, &ctx, &draft, &outcome) {
                    Verdict::Pass if burn_in => {
                        cands.push(ShadowCand::new(draft, outcome, pos, AbstainCode::BurnIn));
                        let detail = vec![Evidence::info("burn_in", Some(1.0)).with_note("learning only")];
                        abstained.push(Abstained {
                            abstention: abstention(AbstainCode::BurnIn, detail),
                            shadow: Some(cands.len() - 1),
                        });
                    }
                    Verdict::Pass => passing.push(Passing { draft, outcome, pos }),
                    Verdict::Abstain(c, e) => {
                        // Rows 1–4 passed (pre_checks); a well-formed setup failed row 7, the edge rule.
                        let shadow = (shadow_on && matches!(plan_checks(cfg, &ctx, &draft), Verdict::Pass))
                            .then(|| {
                                let reason = if burn_in { AbstainCode::BurnIn } else { c };
                                cands.push(ShadowCand::new(draft, outcome, pos, reason));
                                cands.len() - 1
                            });
                        abstained.push(Abstained {
                            abstention: abstention(c, e),
                            shadow,
                        });
                    }
                    Verdict::Skip => {}
                }
            }
        }
        (passing, abstained, cands)
    }

    /// Stage 7: returns the real plans proposed at this scan (status `Proposed`). Shadow plans are
    /// emitted and tracked here but never returned: allocation, the gate and orders do not see them.
    pub(crate) fn stage_propose(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) -> Vec<TradePlan> {
        let burn_in = self.in_burn_in();
        let (passing, abstained, mut cands) = self.evaluate_setups(ts);
        let shadow_enabled = self.inputs.cfg.strategies.shadow_enabled;
        let keep = cap_per_scan(
            &self.inputs.cfg.strategies,
            &passing.iter().map(|p| p.outcome.exp_r_net_lo).collect::<Vec<_>>(),
        );
        // Real plans take their ids first, in input order; the shadow plans are chosen after them.
        let mut tails = Vec::with_capacity(passing.len());
        for (p, kept) in passing.into_iter().zip(keep) {
            if kept {
                let id = PlanId(self.book.next_plan);
                self.book.next_plan += 1;
                tails.push(Tail::Real(Box::new(p.draft.into_plan(id, p.outcome))));
                continue;
            }
            let abstention = Abstention {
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
                plan: None,
            };
            let shadow = shadow_enabled.then(|| {
                cands.push(ShadowCand::new(
                    p.draft,
                    p.outcome,
                    p.pos,
                    AbstainCode::LowConfidence,
                ));
                cands.len() - 1
            });
            tails.push(Tail::Capped(Abstained { abstention, shadow }));
        }
        let new_real: Vec<(String, SymbolId)> = tails
            .iter()
            .filter_map(|t| match t {
                Tail::Real(p) => Some((p.strategy.id.clone(), p.symbol)),
                Tail::Capped(_) => None,
            })
            .collect();
        let chosen = self.choose_shadow(ts, &cands, &new_real, burn_in);
        let plan_of = |i: Option<usize>| i.and_then(|i| chosen.iter().find(|c| c.0 == i).map(|c| c.1));
        for a in abstained {
            self.emit_abstention(ts, a.abstention, plan_of(a.shadow), out);
        }
        let mut plans = Vec::new();
        for t in tails {
            match t {
                Tail::Real(plan) => {
                    self.add_real_plan(ts, &plan, out);
                    plans.push(*plan);
                }
                Tail::Capped(a) => self.emit_abstention(ts, a.abstention, plan_of(a.shadow), out),
            }
        }
        self.add_shadow_plans(ts, cands, &chosen, out);
        plans
    }

    /// Counts and emits an abstention, naming the shadow plan made from it.
    fn emit_abstention(
        &mut self,
        ts: Ts,
        mut a: Abstention,
        plan: Option<PlanId>,
        out: &mut Vec<OutputEvent>,
    ) {
        a.plan = plan;
        self.eval.counts.record_abstention(a.code);
        self.emit.push(out, ts, OutputBody::Abstained(a));
    }
}
