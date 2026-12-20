//! WP-17 acceptance for the day-type filter: simulated template paths plus Brownian noise, the
//! zero-drift path, validity at every step, and bar-by-bar versus replay equality.
#![allow(clippy::float_cmp)]

use std::fmt::Write as _;

use artha_core::inference::{DayTypePosterior, PatternKind};
use artha_core::time::Ts;
use proptest::prelude::*;
use siddhi_patterns::templates::{DELTA, STEPS};
use siddhi_patterns::{BANK, DayTypeFilter};

const NU: f64 = 0.85;
const T: f64 = 1.5;
const SIGMA: f64 = 0.02;
const OPEN: f64 = 50.0;
const UNIFORM: [f64; 5] = [0.2; 5];
const MID: usize = STEPS / 2;
const PATHS_PER_CLASS: usize = 360;

/// SplitMix64 with Box–Muller normals; seeded, so every run sees the same paths.
struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.uniform(), self.uniform());
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

/// 78 `(minute, close)` pairs: `x_j = m(τ_j) + ν·W(τ_j)`, price `= open·exp(σ·x)`.
fn simulate(template: usize, rng: &mut Rng) -> Vec<(u16, f64)> {
    let path = &BANK.templates[template].path;
    let mut w = 0.0;
    (1..=STEPS)
        .map(|j| {
            w += DELTA.sqrt() * rng.normal();
            let x = path[j] + NU * w;
            ((j * 5) as u16, OPEN * (SIGMA * x).exp())
        })
        .collect()
}

fn assert_valid(p: &DayTypePosterior, step: usize) {
    let sum: f64 = p.probs.iter().map(|q| q.p).sum();
    assert!((sum - 1.0).abs() < 1e-9, "sum {sum} at step {step}");
    for q in &p.probs {
        assert!(q.p.is_finite() && (0.0..=1.0).contains(&q.p), "p {q:?}");
        assert!(
            q.lo <= q.p && q.p <= q.hi && q.lo >= 0.0 && q.hi <= 1.0,
            "interval {q:?}"
        );
        assert_eq!(q.p, q.raw);
    }
    assert_eq!(p.drift_path.len(), STEPS - step);
    assert!(p.drift_path.iter().all(|d| d.is_finite()));
    assert_eq!(p.best.len(), 5);
}

#[test]
fn true_class_wins_on_average_by_mid_session_and_beats_uniform_log_loss() {
    let mut rng = Rng(0x5EED_0017);
    let uniform_loss = 5f64.ln();
    let mut report = String::new();
    for (true_k, range) in BANK.ranges.iter().enumerate() {
        let mut mean_mid = [0.0; 5];
        let mut loss_mid = 0.0;
        let mut loss_close = 0.0;
        let mut drift_sum_mid = 0.0;
        let n = PATHS_PER_CLASS;
        for i in 0..n {
            let template = range.start + i % range.len();
            let closes = simulate(template, &mut rng);
            let mut f = DayTypeFilter::new(NU);
            f.reset(SIGMA, OPEN);
            for (j, &(minute, close)) in closes.iter().enumerate() {
                assert!(f.on_bar_5m(close, minute));
                let step = j + 1;
                let p = f.posterior(&UNIFORM, T, Ts(0));
                assert_valid(&p, step);
                if step == MID {
                    for k in 0..5 {
                        mean_mid[k] += p.probs[k].p / n as f64;
                    }
                    loss_mid -= p.probs[true_k].p.max(1e-300).ln() / n as f64;
                    drift_sum_mid += p.drift_path.iter().sum::<f64>() / n as f64;
                }
                if step == STEPS {
                    loss_close -= p.probs[true_k].p.max(1e-300).ln() / n as f64;
                }
            }
        }
        let kind = PatternKind::INTRADAY[true_k];
        writeln!(
            report,
            "{kind:?}: mean posterior at mid-session {mean_mid:.3?}; log loss mid {loss_mid:.3}, close {loss_close:.3} (uniform {uniform_loss:.3}); mean remaining drift at mid {drift_sum_mid:+.3}"
        )
        .unwrap();
        for k in 0..5 {
            if k != true_k {
                assert!(
                    mean_mid[true_k] > mean_mid[k],
                    "{kind:?}: true class {:.3} vs {:?} {:.3}",
                    mean_mid[true_k],
                    PatternKind::INTRADAY[k],
                    mean_mid[k]
                );
            }
        }
        assert!(loss_mid < uniform_loss, "{kind:?}: mid log loss {loss_mid}");
        assert!(loss_close < uniform_loss, "{kind:?}: close log loss {loss_close}");
        match kind {
            PatternKind::TrendUp => assert!(drift_sum_mid > 0.0),
            PatternKind::TrendDown => assert!(drift_sum_mid < 0.0),
            _ => {}
        }
    }
    println!("{report}");
}

#[test]
fn zero_drift_path_favours_range() {
    let mut f = DayTypeFilter::new(NU);
    f.reset(SIGMA, OPEN);
    for j in 1..=STEPS {
        f.on_bar_5m(OPEN, (j * 5) as u16);
        let p = f.posterior(&UNIFORM, T, Ts(0));
        assert_valid(&p, j);
        let best = (0..5)
            .max_by(|&a, &b| p.probs[a].p.total_cmp(&p.probs[b].p))
            .unwrap();
        assert_eq!(PatternKind::INTRADAY[best], PatternKind::Range, "step {j}");
        assert!(p.drift_path.iter().sum::<f64>().abs() < 0.1);
    }
    // Pure noise (no drift) favours Range on average too.
    let mut rng = Rng(42);
    let range_idx = BANK.ranges[4].start;
    let mut mean = [0.0; 5];
    for _ in 0..400 {
        let closes = simulate(range_idx, &mut rng);
        let f = DayTypeFilter::replay(NU, SIGMA, OPEN, &closes[..MID]);
        let p = f.posterior(&UNIFORM, T, Ts(0));
        for k in 0..5 {
            mean[k] += p.probs[k].p / 400.0;
        }
    }
    assert!((0..4).all(|k| mean[4] > mean[k]), "{mean:?}");
}

#[test]
fn bar_by_bar_equals_replay_at_every_step() {
    let mut rng = Rng(7);
    for template in [0, 37, 40, 60, 80] {
        let closes = simulate(template, &mut rng);
        let mut live = DayTypeFilter::new(NU);
        live.reset(SIGMA, OPEN);
        for (j, &(minute, close)) in closes.iter().enumerate() {
            live.on_bar_5m(close, minute);
            let replayed = DayTypeFilter::replay(NU, SIGMA, OPEN, &closes[..=j]);
            assert_eq!(live, replayed);
            let as_of = Ts::from_millis(1_000 * j as i64);
            assert_eq!(
                live.posterior(&UNIFORM, T, as_of),
                replayed.posterior(&UNIFORM, T, as_of)
            );
        }
        // A reset after a full day returns to the opening state.
        let mut again = live.clone();
        again.reset(SIGMA, OPEN);
        assert_eq!(again, DayTypeFilter::replay(NU, SIGMA, OPEN, &[]));
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn probabilities_valid_for_any_path(
        rets in prop::collection::vec((-0.4f64..0.4, 1u16..4), 1..60),
        prior in prop::array::uniform5(0.0f64..10.0),
        temperature in 0.3f64..8.0,
        sigma in 0.002f64..0.2,
    ) {
        let mut f = DayTypeFilter::new(NU);
        f.reset(sigma, OPEN);
        let (mut px, mut minute) = (OPEN, 0u16);
        for (r, gap) in rets {
            px *= r.exp();
            minute = minute.saturating_add(5 * gap);
            f.on_bar_5m(px, minute);
            let p = f.posterior(&prior, temperature, Ts(0));
            assert_valid(&p, f.step());
        }
    }
}
