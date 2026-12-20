//! Property tests: minimum samples, bounds and bootstrap behaviour on random inputs.
#![allow(clippy::unwrap_used)]

mod common;

use artha_core::money::Money;
use artha_core::time::{TradingDay, Ts};
use artha_eval::{MEAN_BLOCK, MIN_TRADES, RunCounts, stationary_bootstrap_ci, summarize};
use common::{day, trade_on};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn summary_bounds_and_minimum_sample(
        rs in prop::collection::vec(-3.0f64..5.0, 0..80),
        closes in prop::collection::vec(50_000.0f64..150_000.0, 0..30),
    ) {
        let trades: Vec<_> = rs.iter().enumerate()
            .map(|(i, r)| trade_on(day(i % 25), r * 100.0, *r, 10 + i as u32))
            .collect();
        let eq: Vec<(TradingDay, Money)> = closes.iter().enumerate()
            .map(|(i, e)| (day(i), Money::from_dollars(*e)))
            .collect();
        let c = RunCounts::new(Ts::EPOCH, Money::from_dollars(100_000.0));
        let s = summarize(&trades, &eq, &[], &c, 3);
        prop_assert!((0.0..=1.0).contains(&s.max_drawdown));
        prop_assert_eq!(s.overall.trades as usize, rs.len());
        let enough = rs.len() >= MIN_TRADES as usize;
        prop_assert_eq!(s.overall.win_rate.is_some(), enough);
        prop_assert_eq!(s.overall.expectancy_r.is_some(), enough);
        if !enough {
            prop_assert!(s.sharpe.is_none() && s.psr.is_none() && s.overall.expectancy_ci.is_none());
        }
        if let Some(p) = s.psr {
            prop_assert!((0.0..=1.0).contains(&p));
        }
        if let Some(w) = s.overall.win_rate {
            prop_assert!((0.0..=1.0).contains(&w));
        }
    }

    #[test]
    fn bootstrap_is_deterministic_and_ordered(
        sessions in prop::collection::vec(prop::collection::vec(-2.0f64..3.0, 0..4), 10..30),
        seed in 0u64..1_000,
    ) {
        prop_assume!(sessions.iter().any(|s| !s.is_empty()));
        let a = stationary_bootstrap_ci(&sessions, MEAN_BLOCK, 500, seed).unwrap();
        let b = stationary_bootstrap_ci(&sessions, MEAN_BLOCK, 500, seed).unwrap();
        prop_assert_eq!(a, b);
        prop_assert!(a.lo <= a.hi);
        let lo = sessions.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let hi = sessions.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
        prop_assert!(lo <= a.lo && a.hi <= hi);
    }
}
