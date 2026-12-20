//! Truth report (docs/11 §5, §9): oracle inference scores 1, uniform inference matches the uniform
//! baseline, plus delays, frequency baselines and plans by true day type.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use artha_core::ids::SymbolId;
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::samples;
use artha_core::truth::{TruthSession, TruthSymbolDay};
use artha_eval::{
    Checkpoint, DayTypeSnapshot, InferenceRecord, PlanOutcome, SessionInference, SymbolInference,
    day_type_first_confident, truth_report,
};
use common::{day, intraday, multiday};

const SESSIONS: usize = 12;
const SYMBOLS: usize = 3;

fn regime_of(i: usize) -> RegimeState {
    [RegimeState::Bull, RegimeState::Chop, RegimeState::Bear][i / 4]
}

fn truth() -> Vec<TruthSession> {
    (0..SESSIONS)
        .map(|i| TruthSession {
            day: day(i),
            regime: regime_of(i),
            factor_day_type: PatternKind::Range,
            symbols: (0..SYMBOLS)
                .map(|s| TruthSymbolDay {
                    symbol: SymbolId(s as u32),
                    day: day(i),
                    episode: multiday(i + s),
                    day_type: intraday(i * SYMBOLS + s),
                    sigma_day: 0.02 + 0.001 * s as f64 + 0.0005 * i as f64,
                    ..samples::truth_session().symbols[0].clone()
                })
                .collect(),
        })
        .collect()
}

fn one_hot<const K: usize>(i: usize) -> [f64; K] {
    let mut a = [0.0; K];
    a[i] = 1.0;
    a
}

fn idx<T: PartialEq>(all: &[T], x: &T) -> usize {
    all.iter().position(|y| y == x).unwrap()
}

/// A record built from the truth by `f(session index, truth session) -> regime probs` and per-symbol
/// probabilities from `sym`.
fn record_from(
    truth: &[TruthSession],
    regime: impl Fn(usize, &TruthSession) -> [f64; 4],
    sym: impl Fn(&TruthSymbolDay) -> SymbolInference,
) -> InferenceRecord {
    InferenceRecord {
        sessions: truth
            .iter()
            .enumerate()
            .map(|(i, t)| SessionInference {
                day: t.day,
                regime: Some(regime(i, t)),
                symbols: t.symbols.iter().map(&sym).collect(),
            })
            .collect(),
        plans: Vec::new(),
    }
}

fn oracle(truth: &[TruthSession]) -> InferenceRecord {
    record_from(
        truth,
        |_, t| one_hot(idx(&RegimeState::ALL, &t.regime)),
        |t| SymbolInference {
            day_type: Checkpoint::ALL
                .iter()
                .map(|&at| DayTypeSnapshot {
                    at,
                    probs: one_hot(idx(&PatternKind::INTRADAY, &t.day_type)),
                })
                .collect(),
            episode: Some(one_hot(idx(&PatternKind::MULTIDAY, &t.episode))),
            sigma_day: Some(t.sigma_day),
            label: Some(t.day_type),
            ..SymbolInference::new(t.symbol)
        },
    )
}

#[test]
fn oracle_inference_scores_one() {
    let truth = truth();
    let r = truth_report(&truth, &oracle(&truth));
    assert_eq!(r.sessions, 12);
    assert_eq!(r.regime_accuracy, 1.0);
    assert!(r.regime_log_loss < 1e-5);
    assert!((r.regime_log_loss_uniform - 4f64.ln()).abs() < 1e-12);
    // Persistence: 11 comparisons, wrong only on the two change days.
    assert!((r.regime_persistence_accuracy - 9.0 / 11.0).abs() < 1e-12);
    assert_eq!(r.regime_mean_delay, Some(0.0));
    assert_eq!(r.labeller_accuracy, 1.0);
    let diag: u32 = (0..5).map(|i| r.labeller.counts[i][i]).sum();
    assert_eq!(diag, 36);
    assert_eq!(r.labeller.labels, PatternKind::INTRADAY.to_vec());
    assert_eq!(r.day_type.len(), 4);
    for (ts, at) in r.day_type.iter().zip(["10:00", "11:00", "13:00", "15:00"]) {
        assert_eq!(ts.at, at);
        assert_eq!(ts.n, 36);
        assert_eq!(ts.top1, 1.0);
        assert!(ts.log_loss < 1e-5);
        assert!((ts.log_loss_uniform - 5f64.ln()).abs() < 1e-12);
    }
    assert_eq!(r.episode_top1, 1.0);
    assert!(r.episode_log_loss < 1e-5);
    assert!((r.vol_corr - 1.0).abs() < 1e-12);
    assert!((r.vol_ratio - 1.0).abs() < 1e-12);
    assert!(r.vol_mape.abs() < 1e-12);

    let fc = day_type_first_confident(&truth, &oracle(&truth));
    assert_eq!(fc.by_checkpoint[0].count, 36);
    assert_eq!(fc.never, 0);
}

#[test]
fn uniform_inference_matches_uniform_baseline() {
    let truth = truth();
    let rec = record_from(
        &truth,
        |_, _| [0.25; 4],
        |t| SymbolInference {
            day_type: Checkpoint::ALL
                .iter()
                .map(|&at| DayTypeSnapshot { at, probs: [0.2; 5] })
                .collect(),
            episode: Some([1.0 / 6.0; 6]),
            ..SymbolInference::new(t.symbol)
        },
    );
    let r = truth_report(&truth, &rec);
    assert!((r.regime_log_loss - r.regime_log_loss_uniform).abs() < 1e-12);
    for ts in &r.day_type {
        assert!((ts.log_loss - ts.log_loss_uniform).abs() < 1e-12);
    }
    assert!((r.episode_log_loss - 6f64.ln()).abs() < 1e-12);
    // Ties go to the first state (Bull): right on the four Bull sessions only.
    assert!((r.regime_accuracy - 4.0 / 12.0).abs() < 1e-12);
    assert_eq!(
        r.regime_mean_delay, None,
        "a constant arg-max never follows a change"
    );
    // Nothing labelled, no volatility forecasts.
    assert_eq!(r.labeller_accuracy, 0.0);
    assert_eq!((r.vol_corr, r.vol_ratio, r.vol_mape), (0.0, 0.0, 0.0));
    let fc = day_type_first_confident(&truth, &rec);
    assert_eq!(fc.never, 36);
}

#[test]
fn lagged_regime_has_delay_one() {
    let truth = truth();
    let rec = record_from(
        &truth,
        |i, _| one_hot(idx(&RegimeState::ALL, &regime_of(i.saturating_sub(1)))),
        |t| SymbolInference::new(t.symbol),
    );
    let r = truth_report(&truth, &rec);
    assert_eq!(r.regime_mean_delay, Some(1.0));
    assert!((r.regime_accuracy - 10.0 / 12.0).abs() < 1e-12);
}

#[test]
fn frequency_baseline_by_hand() {
    // Day types of the 36 symbol-days cycle through five kinds: counts 8, 7, 7, 7, 7.
    let truth = truth();
    let r = truth_report(&truth, &oracle(&truth));
    let n = 36.0f64;
    let expect = -(8.0 * (8.0 / n).ln() + 4.0 * 7.0 * (7.0 / n).ln()) / n;
    assert!((r.day_type[0].log_loss_freq - expect).abs() < 1e-12);
}

#[test]
fn regime_brier_and_climatology_by_hand() {
    // Truth: 4 Bull, 4 Chop, 4 Bear sessions. Climatology is (1/3, 1/3, 1/3, 0).
    let truth = truth();
    let oracle = truth_report(&truth, &oracle(&truth));
    assert!(oracle.regime_brier < 1e-12);
    assert!((oracle.regime_brier_uniform - 0.75).abs() < 1e-12);
    assert!((oracle.regime_brier_climatology - (1.0 - 3.0 / 9.0)).abs() < 1e-12);
    assert!((oracle.regime_log_loss_climatology - 3f64.ln()).abs() < 1e-12);
    assert!((oracle.regime_accuracy_climatology - 4.0 / 12.0).abs() < 1e-12);
    // The climatology forecast itself scores exactly the climatology reference.
    let clim = record_from(
        &truth,
        |_, _| [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0, 0.0],
        |t| SymbolInference::new(t.symbol),
    );
    let r = truth_report(&truth, &clim);
    assert!((r.regime_brier - r.regime_brier_climatology).abs() < 1e-12);
    assert!((r.regime_log_loss - r.regime_log_loss_climatology).abs() < 1e-12);
    // Uniform: Brier 0.75 whatever the truth.
    let uni = record_from(&truth, |_, _| [0.25; 4], |t| SymbolInference::new(t.symbol));
    assert!((truth_report(&truth, &uni).regime_brier - 0.75).abs() < 1e-12);
    // Day type: counts 8, 7, 7, 7, 7 over 36 symbol-days, so the most frequent class is right 8/36 of the time.
    assert!((oracle.day_type[0].top1_climatology - 8.0 / 36.0).abs() < 1e-12);
}

#[test]
fn sessions_without_record_are_skipped() {
    let truth = truth();
    let mut rec = oracle(&truth);
    rec.sessions.truncate(6);
    let r = truth_report(&truth, &rec);
    assert_eq!(r.sessions, 6);
    assert_eq!(r.day_type[0].n, 18);
}

#[test]
fn plans_by_true_day_type() {
    let truth = truth();
    let mut rec = oracle(&truth);
    // Symbol 0 on session 0 is SpikeFade (index 0). 40 entered plans there, 10 reaching target.
    for k in 0..40 {
        rec.plans.push(PlanOutcome {
            day: day(0),
            symbol: SymbolId(0),
            strategy: "fade".into(),
            entered: true,
            target: k < 10,
            r: if k < 10 { 2.0 } else { -1.0 },
        });
    }
    // Two plans on symbol 1 (TrendUp), one entered: below the minimum for rates.
    for entered in [true, false] {
        rec.plans.push(PlanOutcome {
            day: day(0),
            symbol: SymbolId(1),
            strategy: "fade".into(),
            entered,
            target: false,
            r: if entered { -1.0 } else { 0.0 },
        });
    }
    let r = truth_report(&truth, &rec);
    assert_eq!(r.plans_by_true_day_type.len(), 2);
    let a = &r.plans_by_true_day_type[0];
    assert_eq!(
        (a.strategy.as_str(), a.true_type, a.plans, a.entered),
        ("fade", PatternKind::SpikeFade, 40, 40)
    );
    assert_eq!(a.target_rate, Some(0.25));
    assert!((a.mean_r.unwrap() - (20.0 - 30.0) / 40.0).abs() < 1e-12);
    let b = &r.plans_by_true_day_type[1];
    assert_eq!((b.true_type, b.plans, b.entered), (PatternKind::TrendUp, 2, 1));
    assert!(b.target_rate.is_none() && b.mean_r.is_none());
}

#[test]
fn empty_inputs() {
    let r = truth_report(&[], &InferenceRecord::default());
    assert_eq!(r.sessions, 0);
    assert_eq!(r.regime_accuracy, 0.0);
    assert_eq!(r.labeller.counts.len(), 5);
    assert_eq!(r.day_type.len(), 4);
    assert_eq!(r.plans_by_true_day_type.len(), 0);
}
