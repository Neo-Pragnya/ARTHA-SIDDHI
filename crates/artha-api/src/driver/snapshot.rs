//! What the run driver publishes after a step: an immutable [`Snapshot`] of the views the console
//! needs (swapped in with `ArcSwap`), and the [`BarCache`] of completed bars. Handlers read these,
//! never the kernel.

use crate::dto::ClockState;
use crate::rvpace::DayVol;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::eval::{EvalSummary, TruthReport};
use artha_core::features::FeatureSet;
use artha_core::ids::{RunId, SymbolId};
use artha_core::inference::{InferenceResult, MarketRegime};
use artha_core::ledger::{KillState, PortfolioSnapshot, Position};
use artha_core::market::{Bar, Universe};
use artha_core::order::Order;
use artha_core::run::{RunConfig, RunStatus};
use artha_core::screener::ScreenerCandidate;
use artha_core::time::{Session, Timeframe, TradingDay, Ts};
use artha_engine::KernelView;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// An immutable picture of the active run after a step.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// Run id.
    pub run_id: RunId,
    /// Run configuration.
    pub config: Arc<RunConfig>,
    /// Universe.
    pub universe: Arc<Universe>,
    /// Publication counter (increases with every published snapshot).
    pub version: u64,
    /// Clock state.
    pub clock: ClockState,
    /// Sequence number of the last output event.
    pub last_seq: u64,
    /// Time of the latest focused scan.
    pub last_scan: Option<Ts>,
    /// Portfolio.
    pub portfolio: PortfolioSnapshot,
    /// Open positions.
    pub positions: Vec<Position>,
    /// Working orders.
    pub working_orders: Vec<Order>,
    /// Latest scan's candidates.
    pub candidates: Vec<ScreenerCandidate>,
    /// Latest market regime.
    pub regime: MarketRegime,
    /// Current features by symbol index.
    pub features: Vec<Option<FeatureSet>>,
    /// Latest inference by symbol index.
    pub inference: Vec<Option<InferenceResult>>,
    /// Symbols with a live plan.
    pub plan_symbols: BTreeSet<SymbolId>,
    /// Kill switch.
    pub kill: KillState,
    /// Strategy enabled flags as the run sees them.
    pub strategies_enabled: BTreeMap<String, bool>,
    /// Evaluation of the run so far.
    pub evaluation: Arc<EvalSummary>,
    /// Truth report over the closed sessions (synthetic runs only), once a session has closed.
    pub truth_report: Option<Arc<TruthReport>>,
    /// Hidden labels of an unfinished day were revealed.
    pub truth_revealed: bool,
}

impl Snapshot {
    /// A snapshot of the kernel as `view` shows it.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        view: &KernelView<'_>,
        config: &Arc<RunConfig>,
        universe: &Arc<Universe>,
        version: u64,
        speed: u32,
        paused: bool,
        status: RunStatus,
        extras: &SnapshotExtras,
    ) -> Self {
        let n = universe.len();
        let features = (0..n)
            .map(|i| view.features(SymbolId(i as u32)).cloned())
            .collect();
        let inference = (0..n)
            .map(|i| view.inference(SymbolId(i as u32)).cloned())
            .collect();
        Self {
            run_id: config.id.clone(),
            config: Arc::clone(config),
            universe: Arc::clone(universe),
            version,
            clock: clock_state(view, config, speed, paused, status),
            last_seq: view.last_seq(),
            last_scan: view.last_scan(),
            portfolio: view.portfolio(),
            positions: view.positions().to_vec(),
            working_orders: view.working_orders().to_vec(),
            candidates: view.candidates().to_vec(),
            regime: view.regime().clone(),
            features,
            inference,
            plan_symbols: view.live_plans().map(|p| p.symbol).collect(),
            kill: view.kill().clone(),
            strategies_enabled: extras.strategies_enabled.clone(),
            evaluation: Arc::clone(&extras.evaluation),
            truth_report: extras.truth_report.clone(),
            truth_revealed: extras.truth_revealed,
        }
    }

    /// The symbol with this ticker.
    pub fn symbol(&self, ticker: &str) -> Option<SymbolId> {
        self.universe.by_ticker(ticker).map(|s| s.id)
    }

    /// Current features of a symbol.
    pub fn features_of(&self, s: SymbolId) -> Option<&FeatureSet> {
        self.features.get(s.index()).and_then(Option::as_ref)
    }

    /// Latest inference of a symbol.
    pub fn inference_of(&self, s: SymbolId) -> Option<&InferenceResult> {
        self.inference.get(s.index()).and_then(Option::as_ref)
    }

    /// True when a position is open in `s`.
    pub fn has_position(&self, s: SymbolId) -> bool {
        self.positions.iter().any(|p| p.symbol == s && p.qty != 0)
    }
}

/// Values the driver keeps beside the kernel and copies into each snapshot.
#[derive(Debug, Clone)]
pub struct SnapshotExtras {
    /// Strategy enabled flags.
    pub strategies_enabled: BTreeMap<String, bool>,
    /// Evaluation so far.
    pub evaluation: Arc<EvalSummary>,
    /// Truth report over closed sessions.
    pub truth_report: Option<Arc<TruthReport>>,
    /// Truth revealed.
    pub truth_revealed: bool,
}

/// The clock state of a kernel view.
pub fn clock_state(
    view: &KernelView<'_>,
    config: &RunConfig,
    speed: u32,
    paused: bool,
    status: RunStatus,
) -> ClockState {
    let now = view.clock();
    let cal = UsEquityCalendar;
    let session = now.map_or(Session::Closed, |t| cal.session_at(t));
    let minute_of_session = now.and_then(|t| cal.minute_of_session(t));
    ClockState {
        now,
        speed,
        paused,
        day: view.day(),
        session,
        bucket: view.bucket(),
        minute_of_session,
        sessions_done: view.sessions_done(),
        sessions: config.sessions,
        status,
    }
}

/// Sessions of volatility context kept for `rv_pace` (more than the kernel's minute-bar history).
pub const VOL_DAYS: usize = 64;

/// Completed bars of the active run by symbol and timeframe, mirrored from the kernel after each step,
/// and each session's volatility context (for the `rv_pace` series).
#[derive(Debug, Default)]
pub struct BarCache {
    bars: Vec<[Vec<Bar>; 4]>,
    vol: BTreeMap<TradingDay, DayVol>,
}

/// Index of a timeframe in [`BarCache`].
fn tf_index(tf: Timeframe) -> usize {
    match tf {
        Timeframe::M1 => 0,
        Timeframe::M5 => 1,
        Timeframe::M15 => 2,
        Timeframe::D1 => 3,
    }
}

impl BarCache {
    /// Completed bars of `s` in `tf`, oldest first.
    pub fn bars(&self, s: SymbolId, tf: Timeframe) -> &[Bar] {
        self.bars
            .get(s.index())
            .map_or(&[], |b| b[tf_index(tf)].as_slice())
    }

    /// The volatility context of each session seen since the run started, by day (at most
    /// [`VOL_DAYS`], the latest).
    pub fn vol(&self) -> &BTreeMap<TradingDay, DayVol> {
        &self.vol
    }

    /// Records the session's volatility context once per day (the kernel sets it at the open, in the
    /// same step that sets the day).
    fn capture_vol(&mut self, view: KernelView<'_>, n: usize) {
        let Some(day) = view.day() else { return };
        if self.vol.contains_key(&day) || view.cum_share().is_empty() {
            return;
        }
        let sigma = (0..n).map(|i| view.sigma_open(SymbolId(i as u32))).collect();
        self.vol.insert(
            day,
            DayVol {
                sigma,
                cum_share: view.cum_share().into(),
            },
        );
        while self.vol.len() > VOL_DAYS {
            self.vol.pop_first();
        }
    }

    /// Copies the bars the kernel completed since the last call; returns them as `(symbol, tf, bar)`.
    /// Keeps at most what the kernel retains (plus a small margin).
    pub fn update(&mut self, view: &KernelView<'_>, n: usize) -> Vec<(SymbolId, Timeframe, Bar)> {
        if self.bars.len() < n {
            self.bars.resize_with(n, Default::default);
        }
        self.capture_vol(*view, n);
        let mut fresh = Vec::new();
        for (i, per_tf) in self.bars.iter_mut().enumerate().take(n) {
            let s = SymbolId(i as u32);
            for tf in Timeframe::ALL {
                let src = view.bars(s, tf);
                let dst = &mut per_tf[tf_index(tf)];
                let last = dst.last().map(|b| b.ts);
                let start = match last {
                    None => 0,
                    Some(t) => src.partition_point(|b| b.ts <= t),
                };
                if start < src.len() {
                    let initial = last.is_none();
                    for b in &src[start..] {
                        dst.push(*b);
                        if !initial {
                            fresh.push((s, tf, *b));
                        }
                    }
                }
                let keep = src.len() + 64;
                if dst.len() > keep * 2 {
                    let cut = dst.len() - keep;
                    dst.drain(..cut);
                }
            }
        }
        fresh
    }
}
