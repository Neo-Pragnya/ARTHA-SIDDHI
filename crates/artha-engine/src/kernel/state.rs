//! The kernel's run state, grouped by the stage that owns it. Every collection that reaches an
//! output is a `Vec` indexed by `SymbolId` or a `BTreeMap` (docs/02 §3 rule 4).

use artha_core::events::Command;
use artha_core::ids::{DecisionId, OrderId, PlanId, SymbolId};
use artha_core::inference::{DayTypePosterior, InferenceResult, MarketRegime, VolForecast};
use artha_core::ledger::PortfolioSnapshot;
use artha_core::market::{CatalystItem, Quote, Universe};
use artha_core::money::Money;
use artha_core::order::OrderIntent;
use artha_core::plan::TradePlan;
use artha_core::run::RunConfig;
use artha_core::screener::{PumpRisk, ScreenerCandidate};
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::{ExitReason, PlanResolution, Trade};
use artha_eval::{DayTypeSnapshot, InferenceRecord, RunCounts};
use artha_exec::{LiquidityTable, PaperBroker, ShadowTracker};
use artha_portfolio::Portfolio;
use artha_risk::GateState;
use artha_strategy::Registry;
use siddhi_features::SymbolState;
use siddhi_models::{CalCase, Calibrator, RegimeModel, VolModel};
use siddhi_patterns::DayTypeFilter;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Configuration and the universe; fixed for the run except the strategy switches.
#[derive(Debug)]
pub(crate) struct Inputs {
    /// The run configuration.
    pub cfg: RunConfig,
    /// The run's symbols (`symbols[i].id == SymbolId(i)`).
    pub universe: Universe,
    /// Strategies and their enabled flags.
    pub registry: Registry,
}

impl Inputs {
    /// Number of symbols, benchmark included.
    pub fn n(&self) -> usize {
        self.universe.len()
    }
}

/// The latest market data released to the kernel, per symbol.
#[derive(Debug, Clone)]
pub(crate) struct MarketMemory {
    /// Latest quote.
    pub quotes: Vec<Option<Quote>>,
    /// Currently halted.
    pub halted: Vec<bool>,
    /// Catalyst items since the previous session's open.
    pub catalysts: Vec<Vec<CatalystItem>>,
    /// Last valid close of any session, dollars.
    pub last_close: Vec<Option<f64>>,
    /// Today's regular-session open price.
    pub reg_open: Vec<Option<f64>>,
    /// Last regular close today (for the squared minute returns).
    pub reg_last: Vec<Option<f64>>,
    /// The previous session's regular close.
    pub prev_reg_close: Vec<Option<f64>>,
    /// Today's squared one-minute log returns of the regular session, by minute (0 when missing).
    pub sq_returns: Vec<Vec<f64>>,
    /// Today's realised variance so far (sum of `sq_returns`).
    pub rv_today: Vec<f64>,
    /// Today's regular-session volume, shares.
    pub volume_today: Vec<f64>,
    /// Regular minutes with a bar today.
    pub minutes_today: Vec<u32>,
}

impl MarketMemory {
    /// Empty memory for `n` symbols.
    pub fn new(n: usize) -> Self {
        Self {
            quotes: vec![None; n],
            halted: vec![false; n],
            catalysts: vec![Vec::new(); n],
            last_close: vec![None; n],
            reg_open: vec![None; n],
            reg_last: vec![None; n],
            prev_reg_close: vec![None; n],
            sq_returns: vec![Vec::new(); n],
            rv_today: vec![0.0; n],
            volume_today: vec![0.0; n],
            minutes_today: vec![0; n],
        }
    }

    /// Records a catalyst item (unknown symbols are ignored).
    pub fn add_catalyst(&mut self, item: CatalystItem) {
        if let Some(v) = self.catalysts.get_mut(item.symbol.index()) {
            v.push(item);
        }
    }

    /// Records the quotes of a minute close.
    pub fn on_quotes(&mut self, quotes: &[(SymbolId, Quote)]) {
        for (s, q) in quotes {
            if let Some(slot) = self.quotes.get_mut(s.index()) {
                *slot = Some(*q);
            }
        }
    }

    /// Clears today's per-session values and forgets catalysts published before `since`.
    pub fn start_day(&mut self, since: Ts, session_len: usize) {
        for v in &mut self.catalysts {
            v.retain(|c| c.ts >= since);
        }
        for s in 0..self.quotes.len() {
            self.reg_open[s] = None;
            self.reg_last[s] = None;
            self.sq_returns[s].clear();
            self.sq_returns[s].resize(session_len, 0.0);
            self.rv_today[s] = 0.0;
            self.volume_today[s] = 0.0;
            self.minutes_today[s] = 0;
        }
    }
}

/// Features and inference state.
#[derive(Debug, Clone)]
pub(crate) struct Models {
    /// Per-symbol feature state.
    pub features: Vec<SymbolState>,
    /// Volatility model (indexed by `SymbolId.0`).
    pub vol: VolModel,
    /// Market regime model of the benchmark.
    pub regime: RegimeModel,
    /// Calibration maps and the day-type temperature, fitted at each session open.
    pub calibrator: Calibrator,
    /// Per-symbol day-type filter.
    pub filters: Vec<DayTypeFilter>,
    /// σ_day forecast at today's open, per symbol.
    pub sigma_open: Vec<Option<f64>>,
    /// `U_t` for t in 0..390, rebuilt each open.
    pub cum_share: Vec<f64>,
    /// Day-type prior of today (`PatternKind::INTRADAY` order).
    pub prior: [f64; 5],
    /// Retrospective label counts of the last `day_prior_sessions` sessions, newest last.
    pub label_ring: VecDeque<[u32; 5]>,
    /// Labelled 11:00 filter states of earlier sessions for the temperature fit, newest last.
    pub temp_cases: VecDeque<Vec<(DayTypeFilter, usize, [f64; 5])>>,
    /// Today's 11:00 filter states with the prior used, waiting for the label at the close.
    pub pending_11: Vec<Option<(DayTypeFilter, [f64; 5])>>,
    /// Sessions the volatility model has seen (its `on_session_open` counter).
    pub vol_days: u32,
    /// Sessions the regime model has seen.
    pub regime_days: u32,
    /// Today's day-type snapshots per symbol at the checkpoints reached.
    pub snapshots: Vec<Vec<DayTypeSnapshot>>,
    /// The filtered regime after the last close.
    pub regime_close: MarketRegime,
}

/// What the latest scan produced, per symbol; read by later stages and by position management.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScanCache {
    /// The latest scan's output, as emitted.
    pub candidates: Vec<ScreenerCandidate>,
    /// The latest candidate of each symbol (from the latest scan that listed it).
    pub by_symbol: Vec<Option<ScreenerCandidate>>,
    /// Latest inference per symbol.
    pub inference: Vec<Option<InferenceResult>>,
    /// Latest day-type posterior per symbol.
    pub posterior: Vec<Option<DayTypePosterior>>,
    /// Latest pump-pattern risk per symbol.
    pub pump: Vec<Option<PumpRisk>>,
    /// Latest volatility forecast per symbol.
    pub vol: Vec<Option<VolForecast>>,
    /// Latest regime nowcast.
    pub regime: Option<MarketRegime>,
    /// Time of the latest scan.
    pub last_scan: Option<Ts>,
    /// Set by a scan; position management checks invalidation on the next minute and clears it.
    pub invalidation_due: bool,
}

impl ScanCache {
    /// An empty cache for `n` symbols.
    pub fn new(n: usize) -> Self {
        Self {
            by_symbol: vec![None; n],
            inference: vec![None; n],
            posterior: vec![None; n],
            pump: vec![None; n],
            vol: vec![None; n],
            ..Self::default()
        }
    }
}

/// A plan the kernel still follows (not yet in a terminal status).
#[derive(Debug, Clone)]
pub(crate) struct PlanRec {
    /// The plan with its current status.
    pub plan: TradePlan,
    /// The entry order, once submitted.
    pub entry: Option<OrderId>,
    /// The protective stop child.
    pub stop: Option<OrderId>,
    /// The take-profit child.
    pub target: Option<OrderId>,
    /// The entry has filled at least once.
    pub entered: bool,
}

/// An order the kernel submitted, with what it needs to book its fills.
#[derive(Debug, Clone)]
pub(crate) struct OrderRec {
    /// The intent behind the order.
    pub intent: OrderIntent,
    /// Exit reason to report when this sell closes the position.
    pub exit_reason: Option<ExitReason>,
}

/// Portfolio, broker, gate, plans and orders.
#[derive(Debug, Clone)]
pub(crate) struct Book {
    /// Ledger, positions and buckets.
    pub portfolio: Portfolio,
    /// The paper broker.
    pub broker: PaperBroker,
    /// Shadow resolution of every proposed plan.
    pub shadow: ShadowTracker,
    /// Kill switch, order rate, idempotency keys, daily block.
    pub gate: GateState,
    /// `σ_day` and `adv20` per symbol for the impact law, set at each open.
    pub liq: LiquidityTable,
    /// Plans not yet terminal.
    pub plans: BTreeMap<PlanId, PlanRec>,
    /// Plans, real and shadow, awaiting their shadow resolution, with the session they were proposed in.
    pub tracked: BTreeMap<PlanId, (TradePlan, TradingDay)>,
    /// Time the last shadow plan of each (strategy, symbol) resolved (the shadow cool-down).
    pub shadow_cooldown: BTreeMap<(String, SymbolId), Ts>,
    /// Every order submitted.
    pub orders: BTreeMap<OrderId, OrderRec>,
    /// The working exit order per symbol.
    pub exits: BTreeMap<SymbolId, OrderId>,
    /// Next plan id.
    pub next_plan: u64,
    /// Next intent id.
    pub next_intent: u64,
    /// Next exit key number.
    pub next_exit: u64,
    /// Next manual key number.
    pub next_manual: u64,
    /// Most recent stop-out per symbol today.
    pub last_stop_out: Vec<Option<Ts>>,
    /// The latest portfolio snapshot emitted.
    pub last_snapshot: Option<PortfolioSnapshot>,
    /// Approved risk decisions.
    pub approved: BTreeSet<DecisionId>,
    /// Commands applied (for the view).
    pub commands: u64,
    /// Invariant failures detected (debug builds).
    pub invariant_failures: Vec<String>,
    /// The last command applied.
    pub last_command: Option<Command>,
}

/// Counters, trades, equity series and the inference record (stage 11 and the backtest report).
#[derive(Debug, Clone)]
pub(crate) struct Evaluation {
    /// Run counters for `summarize`.
    pub counts: RunCounts,
    /// Closed trades.
    pub trades: Vec<Trade>,
    /// Session-close equity `E_1..E_D`.
    pub equity_daily: Vec<(TradingDay, Money)>,
    /// Equity at every 5-minute boundary of the regular session.
    pub equity_intraday: Vec<(Ts, Money)>,
    /// Every resolved plan with its shadow resolution.
    pub resolutions: Vec<(TradePlan, PlanResolution)>,
    /// Resolved, entered plans for the calibration maps.
    pub cal_cases: Vec<CalCase>,
    /// What inference said each session.
    pub record: InferenceRecord,
    /// The latest session summary.
    pub summary: Option<artha_core::eval::EvalSummary>,
}
