//! Phase 1 acceptance A6 (docs/13 §6): the ledger and portfolio properties 1–8 of docs/13 §2 hold over 20 seeds ×
//! 20 sessions. The kernel checks properties 1–4 and 8 after every step only in builds with debug assertions
//! (`Kernel::end_of_step`), and 5–7 and 9–11 whenever an intent or a fill is made; any failure is collected in
//! `RunOutcome::invariant_failures`. A debug build of 20 × 20 sessions takes too long for `make check`, so the test
//! is ignored there and run in an optimised build with debug assertions switched on:
//!
//! ```bash
//! CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo test --release -p artha-engine --test invariants -- --ignored --nocapture
//! ```
//!
//! The runs use the exercise preset on forced trend-up days (`common::exercise_config`), so every seed trades every
//! session and the ledger sees buys, sells, fees, reservations and T+1 settlements. Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_engine::run_backtest;

const SEEDS: u64 = 20;
const SESSIONS: u32 = 20;
const UNIVERSE: u32 = 100;

#[test]
#[ignore = "slow: 20 seeds × 20 sessions with debug assertions; see the module comment for the command"]
// `cfg!` is constant per build; the assertion stops a run in a build that would check nothing.
#[allow(clippy::assertions_on_constants)]
fn ledger_properties_hold_over_20_seeds_by_20_sessions() {
    assert!(
        cfg!(debug_assertions),
        "needs debug assertions: the kernel checks the ledger after every step only then \
         (CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo test --release …)"
    );
    let results: Vec<(u64, usize, u32, Vec<String>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (1..=SEEDS)
            .map(|seed| {
                s.spawn(move || {
                    let cfg = common::exercise_config(seed, UNIVERSE, SESSIONS, 0);
                    let out = run_backtest(&cfg).expect("run");
                    (seed, out.trades.len(), out.sessions, out.invariant_failures)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("seed thread"))
            .collect()
    });
    let mut trades = 0;
    for (seed, n, sessions, failures) in &results {
        println!(
            "seed {seed:>2}: {sessions} sessions, {n} trades, {} invariant failures",
            failures.len()
        );
        assert_eq!(*sessions, SESSIONS, "seed {seed} stopped early");
        assert_eq!(failures, &Vec::<String>::new(), "seed {seed}");
        trades += n;
    }
    println!(
        "{SEEDS} seeds × {SESSIONS} sessions × {UNIVERSE} symbols: {trades} trades, no invariant failure"
    );
    assert!(
        trades as u64 > SEEDS * u64::from(SESSIONS),
        "the runs must trade to test the ledger"
    );
}
