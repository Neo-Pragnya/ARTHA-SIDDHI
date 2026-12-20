//! Backtest aggregation (docs/11 §4.3–4.4, §9): independent of seed order, spreads by hand, trials and DSR.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use artha_core::eval::{SYNTHETIC_NOTICE, SeedResult};
use artha_core::ids::RunId;
use artha_core::money::Money;
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::ShadowOutcome;
use artha_eval::{BacktestMeta, InferenceRecord, RunCounts, SeedRun, aggregate, psr, summarize};
use common::{day, resolved, trade_strategy};

/// One seed: `n` sessions, two trades a session, final equity `start × (1 + ret)` reached linearly
/// with a wobble so daily returns vary.
fn seed_run(seed: u64, ret: f64, n: usize) -> SeedRun {
    let start = 100_000.0;
    let equity: Vec<(TradingDay, Money)> = (0..n)
        .map(|i| {
            let f = (i + 1) as f64 / n as f64;
            let wobble = if i % 3 == 1 { -400.0 } else { 150.0 } * (seed as f64 + 1.0);
            let last = i + 1 == n;
            (
                day(i),
                Money::from_dollars(start * (1.0 + ret * f) + if last { 0.0 } else { wobble }),
            )
        })
        .collect();
    let trades: Vec<_> = (0..2 * n)
        .map(|k| {
            let win = !(k + seed as usize).is_multiple_of(3);
            let id = if k % 2 == 0 { "orb_long" } else { "vwap_reclaim" };
            trade_strategy(
                day(k / 2),
                if win { 120.0 } else { -80.0 },
                if win { 1.5 } else { -1.0 },
                id,
            )
        })
        .collect();
    let resolutions: Vec<_> = (0..20)
        .map(|k| {
            let o = if k % 2 == 0 {
                ShadowOutcome::Target
            } else {
                ShadowOutcome::Stop
            };
            resolved("orb_long", 0.4 + 0.01 * seed as f64, o)
        })
        .collect();
    let counts = RunCounts::new(Ts::from_millis(1_000 * seed as i64), Money::from_dollars(start));
    let summary = summarize(&trades, &equity, &[], &counts, seed);
    SeedRun {
        result: SeedResult {
            seed,
            run_id: RunId::from_u64(seed),
            summary,
            output_hash: format!("hash{seed}"),
        },
        trades,
        equity_daily: equity,
        resolutions,
        truth: Vec::new(),
        record: InferenceRecord::default(),
    }
}

fn meta(others: Vec<f64>) -> BacktestMeta {
    BacktestMeta {
        report_id: "bt-1".into(),
        label: Some("test".into()),
        config_hash: "abc".into(),
        market_model_version: 1,
        status: "completed".into(),
        other_trial_sharpes: others,
        extra_trials: 0,
        seed: 9,
        exercise: false,
        null_market: false,
    }
}

#[test]
fn independent_of_seed_order() {
    let runs = vec![
        seed_run(1, 0.10, 15),
        seed_run(2, -0.05, 15),
        seed_run(3, 0.02, 15),
    ];
    let a = aggregate(runs.clone(), &meta(vec![0.5, 1.2]));
    let mut rev = runs.clone();
    rev.reverse();
    let b = aggregate(rev, &meta(vec![0.5, 1.2]));
    let c = aggregate(
        vec![runs[1].clone(), runs[2].clone(), runs[0].clone()],
        &meta(vec![0.5, 1.2]),
    );
    assert_eq!(a, b);
    assert_eq!(a, c);
    let seeds: Vec<u64> = a.seeds.iter().map(|s| s.seed).collect();
    assert_eq!(seeds, [1, 2, 3]);
}

#[test]
fn spreads_and_pooled_figures() {
    let runs = vec![
        seed_run(1, 0.10, 15),
        seed_run(2, -0.05, 15),
        seed_run(3, 0.02, 15),
    ];
    let r = aggregate(runs, &meta(vec![]));
    // Net returns −0.05, 0.02, 0.10: median 0.02; p05 = −0.05 + 0.1·0.07; p95 = 0.02 + 0.9·0.08.
    assert!((r.net_return.median - 0.02).abs() < 1e-9);
    assert!((r.net_return.p05 - (-0.05 + 0.1 * 0.07)).abs() < 1e-9);
    assert!((r.net_return.p95 - (0.02 + 0.9 * 0.08)).abs() < 1e-9);
    assert!((r.positive_share - 2.0 / 3.0).abs() < 1e-12);
    assert!(r.synthetic);
    assert_eq!(r.notice, SYNTHETIC_NOTICE);
    assert_eq!(r.trials, 1);
    let mut ex = meta(vec![]);
    ex.exercise = true;
    let e = aggregate(vec![seed_run(1, 0.10, 15)], &ex);
    assert!(e.notice.starts_with(SYNTHETIC_NOTICE));
    assert!(e.notice.ends_with(artha_core::eval::EXERCISE_NOTICE));
    // Pooled: 90 trades over 45 sessions; equity summed.
    assert_eq!(r.pooled.overall.trades, 90);
    assert_eq!(r.pooled.sessions, 45);
    assert_eq!(r.pooled.start_equity, Money::from_dollars(300_000.0));
    assert!((r.pooled.net_return - 0.07 / 3.0).abs() < 1e-9);
    assert!(r.pooled.overall.expectancy_ci.is_some());
    // With one trial the DSR is PSR(0) of the pooled returns.
    assert_eq!(r.dsr, r.pooled.psr);
    // Groups: every key present; two strategies.
    let by: Vec<&str> = r.groups.iter().map(|g| g.by.as_str()).collect();
    assert_eq!(
        by,
        ["strategy", "bucket", "regime", "thesis", "exit_reason", "session"]
    );
    assert_eq!(r.groups[0].stats.len(), 2);
    assert_eq!(r.groups[0].stats.iter().map(|g| g.trades).sum::<u32>(), 90);
    // Calibration pools the 60 entered resolutions.
    assert_eq!(r.calibration.n, 60);
    assert!((r.calibration.base_rate - 0.5).abs() < 1e-12);
    assert_eq!(
        r.pooled.max_drawdown,
        r.seeds.iter().map(|s| s.summary.max_drawdown).fold(0.0, f64::max)
    );
}

#[test]
fn deflation_with_several_trials() {
    let runs = vec![
        seed_run(1, 0.10, 15),
        seed_run(2, 0.08, 15),
        seed_run(3, 0.12, 15),
    ];
    let one = aggregate(runs.clone(), &meta(vec![]));
    let many = aggregate(runs, &meta(vec![0.3, 2.5, -1.0, 1.8]));
    assert_eq!(many.trials, 5);
    let (d, p) = (many.dsr.unwrap(), one.pooled.psr.unwrap());
    assert!(d <= p, "DSR {d} must not exceed PSR(0) {p}");
    assert!(d < p);
    assert_eq!(psr(&[0.0; 3], 0.0), None);
}

#[test]
fn empty_backtest() {
    let r = aggregate(Vec::new(), &meta(vec![]));
    assert_eq!(r.seeds.len(), 0);
    assert_eq!(r.positive_share, 0.0);
    assert_eq!(r.pooled.overall.trades, 0);
    assert!(r.dsr.is_none());
    assert_eq!(r.net_return.median, 0.0);
    // No seed has an expectancy or a Sharpe: the spreads are absent, not zeros.
    assert_eq!(r.expectancy_r, None);
    assert_eq!(r.sharpe, None);
}

#[test]
fn spreads_cover_only_seeds_with_a_value() {
    // 15 sessions give 30 trades per seed: each seed has an expectancy.
    let r = aggregate(vec![seed_run(1, 0.10, 15), seed_run(2, -0.05, 15)], &meta(vec![]));
    assert!(r.expectancy_r.is_some());
    // 5 sessions give 10 trades: below the 30-trade gate, so no seed has one and the spread is None.
    let few = aggregate(vec![seed_run(1, 0.10, 5), seed_run(2, -0.05, 5)], &meta(vec![]));
    assert!(few.seeds.iter().all(|s| s.summary.overall.expectancy_r.is_none()));
    assert_eq!(few.expectancy_r, None);
}

/// WP-33 item 12: one band point per reported session, of session-close equity ÷ starting cash, across
/// the seeds that have the session.
#[test]
fn equity_band_per_session() {
    let seeds = vec![seed_run(1, 0.10, 4), seed_run(2, 0.20, 4), seed_run(3, -0.10, 3)];
    let r = aggregate(seeds.clone(), &meta(vec![]));
    assert_eq!(r.equity_band, artha_eval::equity_band(&seeds));
    assert_eq!(r.equity_band.len(), 4);
    for (i, p) in r.equity_band.iter().enumerate() {
        assert_eq!(p.day_index as usize, i);
        assert!(p.p05 <= p.p50 && p.p50 <= p.p95, "{p:?}");
    }
    // The last session exists in seeds 1 and 2 only (final equity 1.10 and 1.20 of the start).
    let last = r.equity_band[3];
    assert!((last.p50 - 1.15).abs() < 1e-9, "{last:?}");
    assert!(last.p05 >= 1.10 - 1e-9 && last.p95 <= 1.20 + 1e-9, "{last:?}");
    // Seed 3's final session (index 2) closes at 0.90 of its start.
    assert!(r.equity_band[2].p05 < 1.0);
    assert_eq!(aggregate(Vec::new(), &meta(vec![])).equity_band, vec![]);
}
