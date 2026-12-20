//! The blocking backtest driver: one run of the synthetic market through the kernel, unpaced.

use crate::hasher::OutputHasher;
use crate::kernel::Kernel;
use artha_core::calendar::UsEquityCalendar;
use artha_core::error::CoreError;
use artha_core::eval::{EvalSummary, SeedResult};
use artha_core::events::OutputEvent;
use artha_core::ids::RunId;
use artha_core::money::Money;
use artha_core::plan::TradePlan;
use artha_core::run::{RunConfig, RunStatus};
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::{PlanResolution, Trade};
use artha_core::truth::TruthSession;
use artha_eval::{InferenceRecord, SeedRun};
use artha_market::{MarketProvider, SyntheticMarket};

/// Everything one finished run produced, for reports and stores. Truth was kept beside the kernel.
#[derive(Debug, Clone)]
pub struct RunOutcome {
    /// Run id.
    pub run_id: RunId,
    /// Seed.
    pub seed: u64,
    /// `Completed`, or `Halted` after an invariant failure.
    pub status: RunStatus,
    /// Hex SHA-256 of the output-event stream.
    pub output_hash: String,
    /// Output events emitted.
    pub events: u64,
    /// Output events that could not be serialised (should be 0).
    pub serialisation_errors: u64,
    /// Sessions run.
    pub sessions: u32,
    /// Summary at the last session close.
    pub summary: EvalSummary,
    /// Closed trades.
    pub trades: Vec<Trade>,
    /// Session-close equity `E_1..E_D`.
    pub equity_daily: Vec<(TradingDay, Money)>,
    /// Every resolved plan with its shadow resolution.
    pub resolutions: Vec<(TradePlan, PlanResolution)>,
    /// The generator's truth, never seen by the kernel.
    pub truth: Vec<TruthSession>,
    /// What inference said.
    pub record: InferenceRecord,
    /// Invariant failures (debug builds).
    pub invariant_failures: Vec<String>,
}

impl RunOutcome {
    /// The per-seed input of `artha_eval::aggregate`.
    pub fn into_seed_run(self) -> SeedRun {
        SeedRun {
            result: SeedResult {
                seed: self.seed,
                run_id: self.run_id,
                summary: self.summary,
                output_hash: self.output_hash,
            },
            trades: self.trades,
            equity_daily: self.equity_daily,
            resolutions: self.resolutions,
            truth: self.truth,
            record: self.record,
        }
    }
}

/// Expected peak memory of one backtest worker in MB (10⁶ bytes), for a universe of `symbols`
/// symbols with the streamed warm-up: about 60 MB plus 0.8 MB per symbol (feature retention, model
/// state, one session of minute bars at a time). An estimate fitted to the macOS peak memory
/// footprint measured in WP-44 (50 → 101 MB, 100 → 146, 200 → 195, 400 → 355); maximum RSS runs
/// about 1.3 times higher. Workers run whole seeds side by side, so a backtest with `w` workers
/// needs about `w` times this.
pub fn expected_worker_memory_mb(symbols: u32) -> u32 {
    60 + symbols * 4 / 5
}

/// Builds the synthetic market of a run configuration: `burn_in_sessions` sessions before
/// `start_day`, then `sessions` reported sessions.
pub fn market_for(cfg: &RunConfig) -> Result<SyntheticMarket, CoreError> {
    SyntheticMarket::with_burn_in(
        &cfg.market,
        cfg.seed,
        cfg.start_day,
        cfg.burn_in_sessions,
        cfg.sessions,
        &UsEquityCalendar,
    )
}

/// Builds the kernel on `market`'s warm-up and steps the burn-in sessions through it at full speed
/// (docs/11 §8). Their outputs are dropped (not hashed, stored or broadcast) and their truth is not
/// kept; the next session `market` yields is the first reported one.
pub fn start_kernel(cfg: &RunConfig, market: &mut SyntheticMarket) -> Result<Kernel, CoreError> {
    if market.burn_in_sessions() != cfg.burn_in_sessions {
        return Err(CoreError::InvalidConfig(format!(
            "the market has {} burn-in sessions, the run {}",
            market.burn_in_sessions(),
            cfg.burn_in_sessions
        )));
    }
    let universe = market.universe().clone();
    // The warm-up is streamed: each session's minute bars are fed to the models and dropped
    // before the next session is generated (docs/02 §10, WP-44).
    let mut kernel =
        Kernel::from_streamed_warmup(cfg.clone(), universe, |sink| market.warmup_streamed(sink))?;
    let mut buf = Vec::new();
    for _ in 0..cfg.burn_in_sessions {
        let Some(session) = market.next_session() else {
            break;
        };
        for ev in &session.events {
            buf.clear();
            kernel.step(ev, &mut buf);
        }
    }
    Ok(kernel)
}

/// Runs `cfg` to the end on its synthetic market (blocking, unpaced).
pub fn run_backtest(cfg: &RunConfig) -> Result<RunOutcome, CoreError> {
    run_market(cfg, market_for(cfg)?, |_| {})
}

/// Runs `cfg` to the end and hands the output events of every step to `sink` (e.g. a store writer).
pub fn run_backtest_with(cfg: &RunConfig, sink: impl FnMut(&[OutputEvent])) -> Result<RunOutcome, CoreError> {
    run_market(cfg, market_for(cfg)?, sink)
}

/// Runs `cfg` on a given market (tests switch its truth off or splice its future).
pub fn run_market(
    cfg: &RunConfig,
    mut market: SyntheticMarket,
    mut sink: impl FnMut(&[OutputEvent]),
) -> Result<RunOutcome, CoreError> {
    let mut kernel = start_kernel(cfg, &mut market)?;
    let mut hasher = OutputHasher::new();
    let mut truth = Vec::new();
    let mut buf = Vec::new();
    while let Some(session) = market.next_session() {
        truth.push(session.truth);
        for ev in &session.events {
            buf.clear();
            kernel.step(ev, &mut buf);
            hasher.update_all(&buf);
            sink(&buf);
        }
    }
    let v = kernel.view();
    let status = match v.status() {
        RunStatus::Running => RunStatus::Completed,
        s => s,
    };
    let as_of = v.clock().unwrap_or(Ts::EPOCH);
    Ok(RunOutcome {
        run_id: cfg.id.clone(),
        seed: cfg.seed,
        status,
        output_hash: hasher.hex(),
        events: hasher.count(),
        serialisation_errors: hasher.errors(),
        sessions: v.sessions_done(),
        summary: v
            .summary()
            .cloned()
            .unwrap_or_else(|| EvalSummary::empty(as_of, cfg.starting_cash)),
        trades: v.trades().to_vec(),
        equity_daily: v.equity_daily().to_vec(),
        resolutions: v.resolutions().to_vec(),
        truth,
        record: v.inference_record().clone(),
        invariant_failures: v.invariant_failures().to_vec(),
    })
}
