//! Truth report: inference scored against the synthetic market's hidden labels (docs/11 §5).

use crate::metrics::MIN_TRADES;
use crate::record::{Checkpoint, InferenceRecord, SessionInference, SymbolInference};
use crate::stats::{argmax, clip_p, correlation};
use artha_core::eval::{Confusion, FirstConfidentAt, PlansByDayType, TimedScore, TruthReport};
use artha_core::ids::SymbolId;
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::time::TradingDay;
use artha_core::truth::{TruthSession, TruthSymbolDay};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Number of sessions whose day type first exceeded 0.5 at one checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointCount {
    /// Checkpoint.
    pub at: Checkpoint,
    /// Symbol-days.
    pub count: u32,
}

/// Distribution of the earliest checkpoint at which the true day type's probability exceeded 0.5.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstConfident {
    /// Per checkpoint, in clock order.
    pub by_checkpoint: Vec<CheckpointCount>,
    /// Symbol-days with snapshots where it never did.
    pub never: u32,
}

#[derive(Debug, Clone, Copy)]
struct ClassScore<const K: usize> {
    n: u32,
    hits: u32,
    ll: f64,
    brier: f64,
    counts: [u32; K],
}

impl<const K: usize> Default for ClassScore<K> {
    fn default() -> Self {
        Self {
            n: 0,
            hits: 0,
            ll: 0.0,
            brier: 0.0,
            counts: [0; K],
        }
    }
}

impl<const K: usize> ClassScore<K> {
    fn add(&mut self, probs: &[f64; K], truth: usize) {
        self.n += 1;
        self.ll -= clip_p(probs[truth]).ln();
        self.brier += probs
            .iter()
            .enumerate()
            .map(|(i, p)| (p - f64::from(u8::from(i == truth))).powi(2))
            .sum::<f64>();
        if argmax(probs) == Some(truth) {
            self.hits += 1;
        }
        self.counts[truth] += 1;
    }
    fn log_loss(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.ll / f64::from(self.n)
        }
    }
    fn top1(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            f64::from(self.hits) / f64::from(self.n)
        }
    }
    fn uniform(&self) -> f64 {
        if self.n == 0 { 0.0 } else { (K as f64).ln() }
    }
    /// Multi-class Brier score `mean Σ_c (p_c − y_c)²`.
    fn brier(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.brier / f64::from(self.n)
        }
    }
    /// Brier score of the uniform forecast, `1 − 1/K`.
    fn brier_uniform(&self) -> f64 {
        if self.n == 0 { 0.0 } else { 1.0 - 1.0 / K as f64 }
    }
    /// Brier score of the in-sample class frequencies (climatology), `1 − Σ f_c²`.
    fn brier_freq(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        let n = f64::from(self.n);
        1.0 - self
            .counts
            .iter()
            .map(|&c| (f64::from(c) / n).powi(2))
            .sum::<f64>()
    }
    /// Accuracy of always naming the most frequent class of the scored cases (climatology).
    fn top1_freq(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        f64::from(self.counts.iter().copied().max().unwrap_or(0)) / f64::from(self.n)
    }
    /// Log loss of the in-sample class frequencies: `−Σ n_c ln(n_c / n) / n`.
    fn freq(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        let n = f64::from(self.n);
        -self
            .counts
            .iter()
            .filter(|c| **c > 0)
            .map(|&c| f64::from(c) * (f64::from(c) / n).ln())
            .sum::<f64>()
            / n
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PlanAcc {
    plans: u32,
    entered: u32,
    targets: u32,
    r_sum: f64,
}

/// Accumulates truth scores over one or more runs (seeds) before producing a `TruthReport`.
#[derive(Debug, Clone, Default)]
pub(crate) struct TruthTally {
    sessions: u32,
    regime: ClassScore<4>,
    persist_n: u32,
    persist_hits: u32,
    delay_sum: f64,
    delay_n: u32,
    confusion: [[u32; 5]; 5],
    day_type: [ClassScore<5>; 4],
    episode: ClassScore<6>,
    vol: Vec<(f64, f64)>,
    plans: BTreeMap<(String, PatternKind), PlanAcc>,
    first: [u32; 4],
    never: u32,
}

fn intraday_index(k: PatternKind) -> Option<usize> {
    PatternKind::INTRADAY.iter().position(|x| *x == k)
}

fn multiday_index(k: PatternKind) -> Option<usize> {
    PatternKind::MULTIDAY.iter().position(|x| *x == k)
}

fn regime_index(r: RegimeState) -> usize {
    RegimeState::ALL.iter().position(|x| *x == r).unwrap_or(0)
}

impl TruthTally {
    /// Adds one run: its truth sessions and its inference record (matched by day and symbol).
    pub(crate) fn add(&mut self, truth: &[TruthSession], record: &InferenceRecord) {
        let rec: BTreeMap<TradingDay, &SessionInference> =
            record.sessions.iter().map(|s| (s.day, s)).collect();
        let mut sessions: Vec<&TruthSession> = truth.iter().collect();
        sessions.sort_by_key(|s| s.day);

        let mut seq: Vec<(usize, Option<usize>)> = Vec::with_capacity(sessions.len());
        let mut prev_fit: Option<usize> = None;
        for ts in &sessions {
            let truth_r = regime_index(ts.regime);
            let Some(si) = rec.get(&ts.day) else {
                seq.push((truth_r, None));
                prev_fit = None;
                continue;
            };
            self.sessions += 1;
            let fit = si.regime.and_then(|p| {
                self.regime.add(&p, truth_r);
                argmax(&p)
            });
            if let Some(y) = prev_fit {
                self.persist_n += 1;
                self.persist_hits += u32::from(y == truth_r);
            }
            prev_fit = fit;
            seq.push((truth_r, fit));

            let syms: BTreeMap<SymbolId, &SymbolInference> =
                si.symbols.iter().map(|s| (s.symbol, s)).collect();
            for t in &ts.symbols {
                if let Some(inf) = syms.get(&t.symbol) {
                    self.add_symbol(t, inf);
                }
            }
        }
        self.add_delays(&seq);

        let truth_days: BTreeMap<(TradingDay, SymbolId), PatternKind> = sessions
            .iter()
            .flat_map(|s| s.symbols.iter().map(|t| ((t.day, t.symbol), t.day_type)))
            .collect();
        for p in &record.plans {
            let Some(&tt) = truth_days.get(&(p.day, p.symbol)) else {
                continue;
            };
            let a = self.plans.entry((p.strategy.clone(), tt)).or_default();
            a.plans += 1;
            if p.entered {
                a.entered += 1;
                a.targets += u32::from(p.target);
                a.r_sum += p.r;
            }
        }
    }

    /// Delay in sessions from each true regime change to the first arg-max equal to the new state,
    /// searched until the next true change; changes never followed are not counted.
    fn add_delays(&mut self, seq: &[(usize, Option<usize>)]) {
        for k in 1..seq.len() {
            if seq[k].0 == seq[k - 1].0 {
                continue;
            }
            let new = seq[k].0;
            for (j, step) in seq.iter().enumerate().skip(k) {
                if step.0 != new {
                    break;
                }
                if step.1 == Some(new) {
                    self.delay_sum += (j - k) as f64;
                    self.delay_n += 1;
                    break;
                }
            }
        }
    }

    fn add_symbol(&mut self, t: &TruthSymbolDay, inf: &SymbolInference) {
        let ti = intraday_index(t.day_type);
        if let (Some(ti), Some(li)) = (ti, inf.label.and_then(intraday_index)) {
            self.confusion[ti][li] += 1;
        }
        if let Some(ti) = ti {
            let mut snaps = inf.day_type.clone();
            snaps.sort_by_key(|s| s.at);
            for s in &snaps {
                self.day_type[s.at.index()].add(&s.probs, ti);
            }
            if !snaps.is_empty() {
                match snaps.iter().find(|s| s.probs[ti] > 0.5) {
                    Some(s) => self.first[s.at.index()] += 1,
                    None => self.never += 1,
                }
            }
        }
        if let (Some(p), Some(ei)) = (inf.episode, multiday_index(t.episode)) {
            self.episode.add(&p, ei);
        }
        if let Some(f) = inf.sigma_day
            && f.is_finite()
            && f > 0.0
            && t.sigma_day.is_finite()
            && t.sigma_day > 0.0
        {
            self.vol.push((f, t.sigma_day));
        }
    }

    /// The report of everything added so far.
    pub(crate) fn report(&self) -> TruthReport {
        let labelled: u32 = self.confusion.iter().flatten().sum();
        let correct: u32 = (0..5).map(|i| self.confusion[i][i]).sum();
        let nv = self.vol.len() as f64;
        TruthReport {
            sessions: self.sessions,
            regime_accuracy: self.regime.top1(),
            regime_log_loss: self.regime.log_loss(),
            regime_log_loss_uniform: self.regime.uniform(),
            regime_log_loss_climatology: self.regime.freq(),
            regime_accuracy_climatology: self.regime.top1_freq(),
            regime_brier: self.regime.brier(),
            regime_brier_uniform: self.regime.brier_uniform(),
            regime_brier_climatology: self.regime.brier_freq(),
            regime_persistence_accuracy: if self.persist_n == 0 {
                0.0
            } else {
                f64::from(self.persist_hits) / f64::from(self.persist_n)
            },
            regime_mean_delay: (self.delay_n > 0).then(|| self.delay_sum / f64::from(self.delay_n)),
            labeller: Confusion {
                labels: PatternKind::INTRADAY.to_vec(),
                counts: self.confusion.iter().map(|r| r.to_vec()).collect(),
            },
            labeller_accuracy: if labelled == 0 {
                0.0
            } else {
                f64::from(correct) / f64::from(labelled)
            },
            day_type: Checkpoint::ALL
                .iter()
                .map(|c| {
                    let s = &self.day_type[c.index()];
                    TimedScore {
                        at: c.label().to_owned(),
                        n: s.n,
                        log_loss: s.log_loss(),
                        log_loss_uniform: s.uniform(),
                        log_loss_freq: s.freq(),
                        top1: s.top1(),
                        top1_climatology: s.top1_freq(),
                    }
                })
                .collect(),
            episode_top1: self.episode.top1(),
            episode_log_loss: self.episode.log_loss(),
            episode_log_loss_freq: self.episode.freq(),
            vol_corr: correlation(&self.vol).unwrap_or(0.0),
            vol_ratio: if nv > 0.0 {
                self.vol.iter().map(|(f, t)| f / t).sum::<f64>() / nv
            } else {
                0.0
            },
            vol_mape: if nv > 0.0 {
                self.vol.iter().map(|(f, t)| (f - t).abs() / t).sum::<f64>() / nv
            } else {
                0.0
            },
            day_type_first_confident: artha_core::eval::FirstConfident {
                by_checkpoint: Checkpoint::ALL
                    .iter()
                    .map(|c| FirstConfidentAt {
                        at: c.label().to_owned(),
                        count: self.first[c.index()],
                    })
                    .collect(),
                never: self.never,
            },
            plans_by_true_day_type: self
                .plans
                .iter()
                .map(|((strategy, tt), a)| {
                    let enough = a.entered >= MIN_TRADES;
                    PlansByDayType {
                        strategy: strategy.clone(),
                        true_type: *tt,
                        plans: a.plans,
                        entered: a.entered,
                        target_rate: enough.then(|| f64::from(a.targets) / f64::from(a.entered)),
                        mean_r: enough.then(|| a.r_sum / f64::from(a.entered)),
                    }
                })
                .collect(),
        }
    }

    /// Distribution of the first confident checkpoint.
    pub(crate) fn first_confident(&self) -> FirstConfident {
        FirstConfident {
            by_checkpoint: Checkpoint::ALL
                .iter()
                .map(|c| CheckpointCount {
                    at: *c,
                    count: self.first[c.index()],
                })
                .collect(),
            never: self.never,
        }
    }
}

/// Scores the inference record of a finished run against the generator's truth (synthetic runs only).
///
/// Sessions are matched by day and symbols by id; a truth session without a record is not scored.
/// Baselines: uniform (`ln K`) and the in-sample class frequencies of the scored cases (climatology: its log
/// loss, accuracy and, for the regime, Brier score); the regime persistence baseline predicts yesterday's fitted
/// arg-max. The regime Brier score is the multi-class `mean Σ_l (p_l − y_l)²`. Rates of `plans_by_true_day_type` need
/// `MIN_TRADES` entered plans. Every score is 0 when nothing was scored.
pub fn truth_report(truth: &[TruthSession], record: &InferenceRecord) -> TruthReport {
    let mut t = TruthTally::default();
    t.add(truth, record);
    t.report()
}

/// The earliest checkpoint at which the true day type's probability exceeded 0.5, as a distribution
/// over symbol-days (docs/11 §5), with typed checkpoints; `TruthReport.day_type_first_confident` holds the same counts.
pub fn day_type_first_confident(truth: &[TruthSession], record: &InferenceRecord) -> FirstConfident {
    let mut t = TruthTally::default();
    t.add(truth, record);
    t.first_confident()
}
