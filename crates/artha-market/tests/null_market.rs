//! The null market (ADR 017, docs/05 §14): `drift_scale = 0` switches off every directional term
//! and leaves the rest of the generator as it is.
//!
//! The statistical test is slow: run in release with `make market-stats` (or `make null-market`):
//! `cargo test --release -p artha-market --test null_market -- --ignored --nocapture`.
//! Seeds 21–23 are development seeds (1001–1020 are held out).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

use artha_core::calendar::UsEquityCalendar;
use artha_core::config::{MarketConfig, MarketPreset};
use artha_core::events::InputEvent;
use artha_core::inference::PatternKind;
use artha_core::market::Bar;
use artha_core::time::{Session, TradingDay};
use artha_market::{MarketProvider, SyntheticMarket};
use std::collections::BTreeMap;

fn start() -> TradingDay {
    TradingDay::from_ymd(2026, 1, 5).unwrap()
}

fn market(drift_scale: f64, universe: u32, seed: u64, sessions: u32) -> SyntheticMarket {
    let cfg = MarketConfig {
        universe_size: universe,
        intraday_history_days: 0,
        drift_scale,
        ..MarketConfig::default()
    };
    SyntheticMarket::new(&cfg, seed, start(), sessions, &UsEquityCalendar).unwrap()
}

#[test]
fn drift_scale_outside_zero_to_two_is_refused() {
    for bad in [-0.1, 2.01, f64::NAN] {
        let cfg = MarketConfig {
            drift_scale: bad,
            ..MarketConfig::default()
        };
        let err = SyntheticMarket::new(&cfg, 1, start(), 1, &UsEquityCalendar).unwrap_err();
        assert!(err.to_string().contains("drift_scale"), "{err}");
    }
    assert_eq!(MarketPreset::parse("null").unwrap().drift_scale(), 0.0);
    assert_eq!(MarketPreset::parse("hard").unwrap().drift_scale(), 0.35);
    assert_eq!(MarketPreset::parse("standard").unwrap().drift_scale(), 1.0);
    assert!(MarketPreset::parse("easy").is_err());
}

#[test]
fn the_null_market_draws_the_same_states_with_no_drift() {
    // Every draw is made as on the standard market: the same regimes, episodes, day types and
    // daily volatility, with the drift profiles flat and the directional gaps gone.
    let mut std_m = market(1.0, 40, 21, 6);
    let mut null_m = market(0.0, 40, 21, 6);
    let mut flat_profiles = 0;
    while let (Some(a), Some(b)) = (std_m.next_session(), null_m.next_session()) {
        assert_eq!(a.truth.regime, b.truth.regime);
        assert_eq!(a.truth.symbols.len(), b.truth.symbols.len());
        for (x, y) in a.truth.symbols.iter().zip(&b.truth.symbols) {
            assert_eq!(
                (x.episode, x.episode_day, x.day_type),
                (y.episode, y.episode_day, y.day_type)
            );
            assert_eq!(x.sigma_day, y.sigma_day);
            assert!(y.knots.iter().all(|k| k.1 == 0.0), "null knots {:?}", y.knots);
            if x.knots.iter().any(|k| k.1 != 0.0) {
                flat_profiles += 1;
            }
            assert_eq!(x.catalyst.is_some(), y.catalyst.is_some());
        }
    }
    assert!(
        flat_profiles > 0,
        "the standard market has drift profiles to switch off"
    );
}

/// A mean with a standard error clustered by day: symbols of one day share the market and sector
/// factors, so they are not independent draws.
#[derive(Default)]
struct ClusteredMean {
    days: BTreeMap<(u64, u32), (f64, f64)>,
}

impl ClusteredMean {
    fn push(&mut self, day: (u64, u32), x: f64) {
        let e = self.days.entry(day).or_default();
        e.0 += x;
        e.1 += 1.0;
    }
    fn n(&self) -> f64 {
        self.days.values().map(|v| v.1).sum()
    }
    fn mean(&self) -> f64 {
        self.days.values().map(|v| v.0).sum::<f64>() / self.n()
    }
    /// Cluster-robust standard error of the mean: √(Σ_d (S_d − n_d·m)²) / n.
    fn se(&self) -> f64 {
        let m = self.mean();
        let g = self.days.len() as f64;
        let ss: f64 = self.days.values().map(|(s, k)| (s - k * m).powi(2)).sum();
        (ss * g / (g - 1.0)).sqrt() / self.n()
    }
    fn z(&self) -> f64 {
        self.mean() / self.se()
    }
}

/// Day types of the day-type tests.
const DAY_TYPES: [PatternKind; 5] = [
    PatternKind::TrendUp,
    PatternKind::TrendDown,
    PatternKind::SpikeFade,
    PatternKind::PlungeRecover,
    PatternKind::Range,
];

/// Per day type: open-to-close log returns, and log returns over the 30 minutes after a close that
/// is a new 30-minute high (non-overlapping within a symbol-day).
fn measure(
    drift_scale: f64,
    seeds: &[u64],
    sessions: u32,
) -> BTreeMap<PatternKind, (ClusteredMean, ClusteredMean)> {
    let mut out: BTreeMap<PatternKind, (ClusteredMean, ClusteredMean)> = BTreeMap::new();
    for &seed in seeds {
        let mut m = market(drift_scale, 200, seed, sessions);
        let n = m.universe().len();
        let bench = m.universe().benchmark.index();
        let mut bars: Vec<Vec<Bar>> = vec![Vec::with_capacity(390); n];
        let mut d = 0u32;
        while let Some(s) = m.next_session() {
            bars.iter_mut().for_each(Vec::clear);
            for e in &s.events {
                if let InputEvent::MinuteClose { bars: bs, .. } = e {
                    for (id, b) in bs {
                        if b.session == Session::Regular && b.is_valid() {
                            bars[id.index()].push(*b);
                        }
                    }
                }
            }
            for t in &s.truth.symbols {
                let i = t.symbol.index();
                if i == bench || bars[i].len() < 61 {
                    continue;
                }
                let e = out.entry(t.day_type).or_default();
                let b = &bars[i];
                e.0.push((seed, d), (b[b.len() - 1].c / b[0].o).ln());
                let c: Vec<f64> = b.iter().map(|x| x.c).collect();
                let mut k = 30;
                while k + 30 < c.len() {
                    let hi = c[k - 30..k].iter().copied().fold(f64::MIN, f64::max);
                    if c[k] > hi {
                        e.1.push((seed, d), (c[k + 30] / c[k]).ln());
                        k += 30;
                    } else {
                        k += 1;
                    }
                }
            }
            d += 1;
        }
    }
    out
}

#[test]
#[ignore = "slow: run with `make market-stats` or `make null-market` (release build)"]
fn null_market_has_no_drift_and_no_momentum_by_day_type() {
    let seeds = [21, 22, 23];
    let null = measure(0.0, &seeds, 50);
    println!("null market, seeds 21-23, 50 sessions x 200 symbols (z = mean / clustered SE)");
    println!("day type        n o-c   mean o-c      z   |  n after-high  mean after      z");
    let mut failures = Vec::new();
    for dt in DAY_TYPES {
        let (oc, ah) = &null[&dt];
        println!(
            "{:<14} {:>6} {:>+10.6} {:>+6.2}   | {:>7} {:>+12.6} {:>+6.2}",
            format!("{dt:?}"),
            oc.n(),
            oc.mean(),
            oc.z(),
            ah.n(),
            ah.mean(),
            ah.z()
        );
        if oc.n() < 2000.0 {
            failures.push(format!("{dt:?}: only {} symbol-sessions", oc.n()));
        }
        if oc.z().abs() > 3.0 {
            failures.push(format!("{dt:?}: open-to-close z {:.2}", oc.z()));
        }
        if ah.z().abs() > 3.0 {
            failures.push(format!("{dt:?}: after-high z {:.2}", ah.z()));
        }
    }
    // The same measurement has power: on the standard market the trend days are far from zero.
    let std_m = measure(1.0, &seeds[..1], 50);
    let up = &std_m[&PatternKind::TrendUp].0;
    let down = &std_m[&PatternKind::TrendDown].0;
    println!(
        "standard market (control, seed 21): TrendUp o-c z {:+.1}, TrendDown o-c z {:+.1}",
        up.z(),
        down.z()
    );
    assert!(up.z() > 3.0 && down.z() < -3.0, "the control has no power");
    assert!(failures.is_empty(), "{failures:?}");
}
