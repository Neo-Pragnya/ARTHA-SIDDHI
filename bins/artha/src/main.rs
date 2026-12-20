//! `artha` — command-line entry of ARTHA SIDDHI: serve, backtest, gen, report, openapi.
//!
//! Every result is on a synthetic market. There is no live trading and no outbound network call.

mod case_cmd;
mod commands;
mod config;
mod logging;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

/// ARTHA SIDDHI: research and paper trading on a synthetic market. No live trading.
#[derive(Debug, Parser)]
#[command(name = "artha", version, about, long_about = None)]
pub struct Cli {
    /// Configuration directory (`artha.toml`, `market.toml`, `policy.toml`, …).
    #[arg(long, global = true, default_value = "config")]
    pub config: PathBuf,
    /// Data directory (database, run artefacts, logs); overrides `data_dir` of `artha.toml`.
    #[arg(long, global = true)]
    pub data_dir: Option<PathBuf>,
    /// Case library directory (`<dir>/<group>/<id>.toml`).
    #[arg(long, global = true, default_value = "cases")]
    pub cases: PathBuf,
    /// Subcommand.
    #[command(subcommand)]
    pub command: Cmd,
}

/// Subcommands.
#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Start the API server and the console (default 127.0.0.1:8787).
    Serve {
        /// Bind address; overrides `server.bind`.
        #[arg(long)]
        bind: Option<String>,
        /// Preset for every new run that names none: `exercise` (tests the machinery, not a strategy).
        #[arg(long, value_parser = ["exercise"])]
        preset: Option<String>,
        /// Market preset for every new run that names none: `standard`, `hard` (drift scale 0.35) or
        /// `null` (no directional term; nothing should find an edge).
        #[arg(long, value_parser = ["standard", "hard", "null"])]
        market_preset: Option<String>,
    },
    /// Run a headless multi-seed backtest and store its report.
    Backtest {
        /// Seeds: `1..3` (inclusive), `1,2,3` or `7`.
        #[arg(long, default_value = "1..3")]
        seeds: String,
        /// Sessions per seed.
        #[arg(long, default_value_t = 20)]
        sessions: u32,
        /// Universe size (symbols, benchmark included); overrides `market.universe_size`.
        #[arg(long)]
        universe: Option<u32>,
        /// Report label.
        #[arg(long)]
        label: Option<String>,
        /// Worker threads (default: cores − 1).
        #[arg(long)]
        workers: Option<usize>,
        /// First trading day (YYYY-MM-DD).
        #[arg(long)]
        start_day: Option<String>,
        /// Burn-in sessions before the first reported session (default 20; 0 = none).
        #[arg(long)]
        burn_in_sessions: Option<u32>,
        /// Preset: `exercise` (tests the machinery, not a strategy).
        #[arg(long, value_parser = ["exercise"])]
        preset: Option<String>,
        /// Market preset: `standard`, `hard` (drift scale 0.35) or `null` (no directional term;
        /// nothing should find an edge).
        #[arg(long, value_parser = ["standard", "hard", "null"])]
        market_preset: Option<String>,
        /// Print the whole report as JSON.
        #[arg(long)]
        json: bool,
        /// Print the wall time spent in each pipeline stage (summed over the worker threads).
        #[arg(long)]
        timing: bool,
        /// Store every event of each seed's run (plans, decisions, orders, …), not only trades and summaries.
        #[arg(long)]
        keep_events: bool,
    },
    /// Generate synthetic sessions and print a summary, or one symbol's minute bars as CSV.
    Gen {
        /// Seed.
        #[arg(long, default_value_t = 7)]
        seed: u64,
        /// Sessions.
        #[arg(long, default_value_t = 1)]
        sessions: u32,
        /// Universe size; overrides `market.universe_size`.
        #[arg(long)]
        universe: Option<u32>,
        /// Print this ticker's one-minute bars as CSV.
        #[arg(long)]
        symbol: Option<String>,
    },
    /// List stored backtest reports, or print one.
    Report {
        /// Report id; omit to list.
        id: Option<String>,
        /// Print the whole report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// The case library: list, run, check, doc, bless (docs/11 §10).
    Case {
        /// What to do.
        #[command(subcommand)]
        cmd: case_cmd::CaseCmd,
    },
    /// Print the OpenAPI document, write it, or check the committed copy.
    Openapi {
        /// Fail when the file at `--out` differs from the generated document.
        #[arg(long)]
        check: bool,
        /// File to write (or check); without it the document goes to standard output.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match commands::run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("artha: {e:#}");
            ExitCode::FAILURE
        }
    }
}
