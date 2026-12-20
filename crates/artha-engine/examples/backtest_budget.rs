//! Times one backtest of `SYMBOLS × SESSIONS` (default 200 × 60, with the default 20 burn-in sessions)
//! against the docs/02 §10 budget (≤ 20 s), and the burn-in alone (≤ 4 s for 20 × 200): the time to a
//! ready kernel with `BURN_IN` burn-in sessions minus the time with none. Run with
//! `cargo run --release -p artha-engine --example backtest_budget [symbols sessions burn_in history_days]`;
//! measure memory with `/usr/bin/time -l` (the docs/02 §10 memory row is for 10 days of minute history). Results are on a synthetic market.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, missing_docs)]

use artha_core::ids::RunId;
use std::time::Instant;

fn main() {
    let args: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let symbols = args.first().copied().unwrap_or(200);
    let sessions = args.get(1).copied().unwrap_or(60);
    let burn_in = args
        .get(2)
        .copied()
        .unwrap_or(artha_core::run::DEFAULT_BURN_IN_SESSIONS);
    let mut cfg = artha_core::samples::run_config();
    cfg.id = RunId::from_u64(7);
    cfg.seed = 7;
    cfg.market.universe_size = symbols;
    cfg.sessions = sessions;
    cfg.burn_in_sessions = burn_in;
    if let Some(days) = args.get(3) {
        cfg.market.intraday_history_days = *days;
    }
    let cfg = cfg.with_hash().unwrap();
    let ready = |c: &artha_core::run::RunConfig| {
        let t = Instant::now();
        let mut m = artha_engine::market_for(c).unwrap();
        let k = artha_engine::start_kernel(c, &mut m).unwrap();
        drop(k);
        t.elapsed().as_secs_f64()
    };
    let mut none = cfg.clone();
    none.burn_in_sessions = 0;
    let (t0, t1) = (ready(&none), ready(&cfg));
    println!(
        "burn-in {burn_in} sessions x {symbols} symbols: {:.2} s (ready kernel {t1:.2} s, without burn-in {t0:.2} s)",
        t1 - t0
    );
    let start = Instant::now();
    let out = artha_engine::run_backtest(&cfg).unwrap();
    let secs = start.elapsed().as_secs_f64();
    println!(
        "backtest {symbols} symbols x {sessions} sessions: {secs:.2} s ({:.0} session-symbols/s), {} events, {} trades, status {:?}, hash {}",
        f64::from(symbols * sessions) / secs,
        out.events,
        out.trades.len(),
        out.status,
        out.output_hash
    );
    println!("synthetic market: a statement about the code and the generator, not any real market");
}
