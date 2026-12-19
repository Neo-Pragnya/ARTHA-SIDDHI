//! `artha` — command-line entry of ARTHA SIDDHI: serve, backtest, gen, report, openapi.
//!
//! Phase 1 skeleton: every subcommand reports which work package will provide it and exits non-zero.

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// ARTHA SIDDHI: research and paper trading on a synthetic market. No live trading.
#[derive(Debug, Parser)]
#[command(name = "artha", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

/// Subcommands.
#[derive(Debug, Subcommand)]
enum Cmd {
    /// Start the API server and the console.
    Serve,
    /// Run a headless backtest over seeds and sessions.
    Backtest,
    /// Generate a synthetic market day and print it.
    Gen,
    /// Print a stored backtest or run report.
    Report,
    /// Print the OpenAPI document.
    Openapi,
}

impl Cmd {
    /// Which part of the plan provides the subcommand.
    fn provider(&self) -> &'static str {
        match self {
            Self::Serve | Self::Openapi => "the API work package (artha-api)",
            Self::Backtest => "the engine work package (artha-engine)",
            Self::Gen => "the synthetic market work package (artha-market)",
            Self::Report => "the evaluation work package (artha-eval)",
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    eprintln!(
        "artha {:?}: not implemented yet (provided by {})",
        cli.command,
        cli.command.provider()
    );
    ExitCode::from(2)
}
