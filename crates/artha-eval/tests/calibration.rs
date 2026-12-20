//! Calibration scores (docs/07 §7.3, docs/11 §9).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use artha_core::inference::CalibrationStatus;
use artha_core::trade::ShadowOutcome;
use artha_eval::calibration;
use common::resolved;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[test]
fn hand_example() {
    let mut cases = vec![
        resolved("a", 0.2, ShadowOutcome::Stop),
        resolved("a", 0.8, ShadowOutcome::Target),
        resolved("b", 0.6, ShadowOutcome::Timeout),
        resolved("b", 0.4, ShadowOutcome::Target),
        resolved("b", 0.9, ShadowOutcome::NotEntered), // not scored
    ];
    cases[2].0.outcome.p_target.status = CalibrationStatus::Calibrated;
    let r = calibration(&cases);
    assert_eq!(r.n, 4);
    assert_eq!(r.base_rate, 0.5);
    // Brier = (0.04 + 0.04 + 0.36 + 0.36) / 4 = 0.2; baseline 0.25; skill 0.2.
    assert!((r.brier - 0.2).abs() < 1e-12);
    assert!((r.brier_baseline - 0.25).abs() < 1e-12);
    assert!((r.brier_skill - 0.2).abs() < 1e-12);
    // Log loss = −(ln 0.8 + ln 0.8 + ln 0.4 + ln 0.4) / 4; baseline ln 2.
    let ll = -(2.0 * 0.8f64.ln() + 2.0 * 0.4f64.ln()) / 4.0;
    assert!((r.log_loss - ll).abs() < 1e-12);
    assert!((r.log_loss_baseline - 2f64.ln()).abs() < 1e-9);
    // One case in each of bins 2, 4, 6, 8; ECE = (0.2 + 0.6 + 0.6 + 0.2) / 4.
    let lows: Vec<f64> = r.bins.iter().map(|b| b.lo).collect();
    assert_eq!(lows.len(), 4);
    for (got, want) in lows.iter().zip([0.2, 0.4, 0.6, 0.8]) {
        assert!((got - want).abs() < 1e-12);
    }
    assert!(r.bins.iter().all(|b| b.n == 1));
    assert_eq!(r.bins[1].observed, 1.0);
    assert!((r.ece - 0.4).abs() < 1e-12);
    // Per strategy: a has p = (0.2, 0.8) for (0, 1) → Brier 0.04; b has (0.6, 0.4) for (0, 1) → 0.36.
    assert_eq!(r.by_strategy.len(), 2);
    assert_eq!((r.by_strategy[0].id.as_str(), r.by_strategy[0].n), ("a", 2));
    assert!((r.by_strategy[0].brier - 0.04).abs() < 1e-12);
    assert!((r.by_strategy[1].brier - 0.36).abs() < 1e-12);
    assert!((r.by_strategy[1].brier_baseline - 0.25).abs() < 1e-12);
    // Status counts: all three statuses, enum order (the sample plan's probability is Shrunk).
    let st: Vec<(CalibrationStatus, u32)> = r.status_counts.iter().map(|s| (s.status, s.count)).collect();
    assert_eq!(
        st,
        [
            (CalibrationStatus::Uncalibrated, 0),
            (CalibrationStatus::Shrunk, 3),
            (CalibrationStatus::Calibrated, 1)
        ]
    );
}

#[test]
fn perfectly_calibrated_set() {
    // p ~ U(0, 1), y ~ Bernoulli(p): Brier → E[p(1−p)] = 1/6, baseline 1/4, skill → 1/3; ECE → 0.
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    let cases: Vec<_> = (0..40_000)
        .map(|_| {
            let p: f64 = rng.random();
            let y = rng.random::<f64>() < p;
            resolved(
                "s",
                p,
                if y {
                    ShadowOutcome::Target
                } else {
                    ShadowOutcome::Stop
                },
            )
        })
        .collect();
    let r = calibration(&cases);
    assert_eq!(r.n, 40_000);
    assert!((r.brier - 1.0 / 6.0).abs() < 0.005, "brier {}", r.brier);
    assert!(
        (r.brier_skill - 1.0 / 3.0).abs() < 0.02,
        "skill {}",
        r.brier_skill
    );
    assert!(r.ece < 0.015, "ece {}", r.ece);
    assert_eq!(r.bins.len(), 10);
    for b in &r.bins {
        assert!(b.ci.lo <= b.observed && b.observed <= b.ci.hi);
    }
}

#[test]
fn constant_forecast_at_base_rate_has_zero_skill() {
    let cases: Vec<_> = (0..100)
        .map(|i| {
            resolved(
                "s",
                0.3,
                if i % 10 < 3 {
                    ShadowOutcome::Target
                } else {
                    ShadowOutcome::Stop
                },
            )
        })
        .collect();
    let r = calibration(&cases);
    assert!((r.base_rate - 0.3).abs() < 1e-12);
    assert!(r.brier_skill.abs() < 1e-9, "skill {}", r.brier_skill);
    assert!((r.log_loss - r.log_loss_baseline).abs() < 1e-12);
    assert!(r.ece.abs() < 1e-12);
    assert_eq!(r.bins.len(), 1);
}

#[test]
fn empty_set() {
    let r = calibration(&[]);
    assert_eq!(r.n, 0);
    assert_eq!((r.brier, r.brier_skill, r.log_loss, r.ece), (0.0, 0.0, 0.0, 0.0));
    assert!(r.bins.is_empty() && r.by_strategy.is_empty());
    assert_eq!(r.status_counts.len(), 3);
}

#[test]
fn cases_are_counted_by_where_they_came_from() {
    use artha_core::plan::AbstainCode;
    let mut cases = vec![
        resolved("a", 0.5, ShadowOutcome::Target),
        resolved("a", 0.5, ShadowOutcome::Stop),
        resolved("a", 0.5, ShadowOutcome::Timeout),
        resolved("a", 0.5, ShadowOutcome::NotEntered), // not scored
    ];
    cases[0].0.shadow_reason = Some(AbstainCode::BurnIn);
    cases[1].0.shadow_reason = Some(AbstainCode::NegativeEdge);
    cases[3].0.shadow_reason = Some(AbstainCode::BurnIn);
    let r = calibration(&cases);
    assert_eq!((r.n, r.from_burn_in, r.from_shadow), (3, 1, 1));
}

/// WP-44: each strategy's row carries its end-of-run offset against the pooled isotonic map of `p_raw`.
#[test]
fn strategy_rows_carry_their_offsets() {
    use ShadowOutcome::{Stop, Target};
    let mut cases: Vec<_> = [("a", Target), ("a", Target), ("a", Target), ("a", Stop)]
        .into_iter()
        .chain([("b", Target), ("b", Stop), ("b", Stop), ("b", Stop)])
        .map(|(id, o)| resolved(id, 0.4, o))
        .collect();
    for c in &mut cases {
        c.0.outcome.p_target.raw = 0.3;
    }
    // a raw value above the rest, hit: its own block at 1, so it moves nothing
    cases.push(resolved("c", 0.9, Target));
    cases[8].0.outcome.p_target.raw = 0.8;
    let r = calibration(&cases);
    let row = |id: &str| r.by_strategy.iter().find(|s| s.id == id).unwrap().clone();
    // pooled map at raw 0.3: 4 of 8 → 0.5; a's rate 0.75, b's 0.25
    assert!((row("a").offset_delta - 0.25).abs() < 1e-12);
    assert!((row("b").offset_delta + 0.25).abs() < 1e-12);
    assert!((row("a").offset_weight - 4.0 / 54.0).abs() < 1e-12);
    assert!(row("c").offset_delta.abs() < 1e-12);
    assert!((row("c").offset_weight - 1.0 / 51.0).abs() < 1e-12);
}
