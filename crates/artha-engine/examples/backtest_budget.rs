//! Times one backtest of `SYMBOLS × SESSIONS` (default 200 × 60) against the docs/02 §10 budget
//! (≤ 20 s). Run with `cargo run --release -p artha-engine --example backtest_budget [symbols sessions]`;
//! measure memory with `/usr/bin/time -l`. Results are on a synthetic market.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, missing_docs)]

use artha_core::ids::RunId;
use std::time::Instant;

fn main() {
    let args: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let symbols = args.first().copied().unwrap_or(200);
    let sessions = args.get(1).copied().unwrap_or(60);
    let mut cfg = artha_core::samples::run_config();
    cfg.id = RunId::from_u64(7);
    cfg.seed = 7;
    cfg.market.universe_size = symbols;
    cfg.sessions = sessions;
    let cfg = cfg.with_hash().unwrap();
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
