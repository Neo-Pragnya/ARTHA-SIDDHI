//! Request and response bodies of docs/04 that are not core types. Core types are used as they are.

use crate::items::{FillItem, OrderItem, PlanItem, TradeItem};
use artha_core::config::{
    MarketConfig, MarketPreset, Policy, ScreenerConfig, SiddhiConfig, StrategiesConfig,
};
use artha_core::features::{DataQuality, FeatureSet};
use artha_core::ids::RunId;
use artha_core::inference::{InferenceResult, PatternKind, Prob};
use artha_core::ledger::KillState;
use artha_core::market::{SymbolInfo, Universe};
use artha_core::money::Money;
use artha_core::order::{OrderKind, OrderSide};
use artha_core::risk::{AllocationDecision, RiskDecision};
use artha_core::run::{Preset, RunMode, RunStatus};
use artha_core::screener::{ScreenerCandidate, Tag};
use artha_core::time::{BucketId, Session, TradingDay, Ts};
use artha_core::trade::PlanResolution;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `GET /health`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Health {
    /// Always true when the server answers.
    pub ok: bool,
    /// Build version.
    pub version: String,
}

/// Summary of the active paper run in `GET /meta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ActiveRunSummary {
    /// Run id.
    pub run_id: RunId,
    /// Status.
    pub status: RunStatus,
    /// Mode (always `paper`).
    pub mode: RunMode,
    /// Virtual clock.
    pub clock: Option<Ts>,
    /// Sessions completed.
    pub sessions_done: u32,
    /// Sessions of the run.
    pub sessions: u32,
    /// True once hidden labels of an unfinished day were revealed (`?reveal=true`).
    pub truth_revealed: bool,
}

/// Calendar bounds of the built-in trading calendar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CalendarBounds {
    /// First day of the table.
    pub first_day: TradingDay,
    /// Last day of the table.
    pub last_day: TradingDay,
}

/// `GET /meta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MetaInfo {
    /// Build version.
    pub version: String,
    /// `FEATURE_SCHEMA`.
    pub feature_schema: u32,
    /// `MARKET_MODEL_VERSION` of the synthetic market.
    pub market_model_version: u32,
    /// The active paper run, if any.
    pub active_run: Option<ActiveRunSummary>,
    /// Universe size of the active run, else of the default market configuration (benchmark included).
    pub universe_size: u32,
    /// Calendar bounds.
    pub calendar: CalendarBounds,
    /// The sentence every synthetic-market result carries (two sentences for an exercise run).
    pub notice: String,
    /// True when the active run (or, without one, the server's default preset) is an exercise run.
    pub exercise: bool,
}

/// `GET /metrics`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Metrics {
    /// Median wall duration of one driver step, milliseconds (last 4,096 steps).
    pub step_ms_p50: f64,
    /// 99th percentile of the same, milliseconds.
    pub step_ms_p99: f64,
    /// Steps taken by the active run's driver.
    pub steps: u64,
    /// Output events emitted by the active run.
    pub events: u64,
    /// Output events per wall second over the last measurement window.
    pub events_per_sec: f64,
    /// Messages waiting for the store writer.
    pub queue_depth: u64,
    /// Output events emitted but not yet committed by the store writer.
    pub store_lag_events: u64,
    /// Connected WebSocket clients.
    pub clients: u64,
    /// WebSocket clients dropped for not keeping up.
    pub clients_dropped: u64,
    /// Backtests queued or running.
    pub backtests_running: u64,
    /// Wall time per pipeline stage in this process (paper runs and backtests), in pipeline order; empty until
    /// a run has stepped (docs/02 §12).
    pub stages: Vec<crate::stage_times::StageTiming>,
}

/// `GET /config/defaults`: the configuration a new run starts from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ConfigDefaults {
    /// Synthetic market.
    pub market: MarketConfig,
    /// Policy.
    pub policy: Policy,
    /// Strategies.
    pub strategies: StrategiesConfig,
    /// Inference.
    pub siddhi: SiddhiConfig,
    /// Screener.
    pub screener: ScreenerConfig,
    /// Burn-in sessions of a run that names none (docs/11 §8).
    pub burn_in_sessions: u32,
    /// The server's preset (`artha serve --preset`), applied to a run that names none; `null` without.
    pub preset: Option<Preset>,
    /// The server's market preset (`artha serve --market-preset`), applied to a run that names none;
    /// `null` without (the market of `market.toml`).
    pub market_preset: Option<MarketPreset>,
}

/// `POST /runs`. Omitted sections take the server's defaults; a given section is merged over them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateRunBody {
    /// `paper` (becomes the active run) or `backtest` (runs headless on the worker pool).
    pub mode: RunMode,
    /// Master seed.
    pub seed: u64,
    /// Trading sessions after warm-up.
    pub sessions: u32,
    /// Optional label.
    #[serde(default)]
    pub label: Option<String>,
    /// Opening deposit, dollars (default 100,000).
    #[serde(default)]
    pub starting_cash: Option<Money>,
    /// First trading day (default 2025-01-02, or the next trading day after it).
    #[serde(default)]
    pub start_day: Option<TradingDay>,
    /// Burn-in sessions stepped before `start_day` to fit the calibration maps (default 20; 0 = none).
    #[serde(default)]
    pub burn_in_sessions: Option<u32>,
    /// Preset applied over the defaults before the overrides (`exercise`; default: the server's).
    #[serde(default)]
    pub preset: Option<Preset>,
    /// Market preset applied to the market section before its overrides: `standard`
    /// (`drift_scale` 1), `hard` (0.35) or `null` (0: no directional term, labelled `null market: `;
    /// ADR 017). Default: the server's.
    #[serde(default)]
    pub market_preset: Option<MarketPreset>,
    /// Market overrides (partial `MarketConfig`).
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub market: Option<serde_json::Value>,
    /// Policy overrides (partial `Policy`).
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub policy: Option<serde_json::Value>,
    /// Strategies overrides (partial `StrategiesConfig`).
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub strategies: Option<serde_json::Value>,
    /// Inference overrides (partial `SiddhiConfig`).
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub siddhi: Option<serde_json::Value>,
    /// Screener overrides (partial `ScreenerConfig`).
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub screener: Option<serde_json::Value>,
}

/// Clock actions of `POST /runs/{id}/clock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClockAction {
    /// Run paced at `speed`.
    Play,
    /// Stop pulling events.
    Pause,
    /// Advance by `step` while paused.
    Step,
    /// End the run (status `interrupted`).
    Stop,
}

/// Step sizes of `POST /runs/{id}/clock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClockStep {
    /// Through the next minute close.
    Minute,
    /// Through the next focused scan.
    Scan,
    /// Until the bucket changes.
    Bucket,
    /// Through the next session close.
    Session,
}

/// `POST /runs/{id}/clock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ClockCommand {
    /// Action.
    pub action: ClockAction,
    /// Virtual seconds per wall second: 1, 10, 60, 300, 600, or 0 for unpaced.
    #[serde(default)]
    pub speed: Option<u32>,
    /// Step size for `step` (default `minute`).
    #[serde(default)]
    pub step: Option<ClockStep>,
}

/// The speeds `POST /runs/{id}/clock` accepts (0 = unpaced).
pub const SPEEDS: [u32; 6] = [0, 1, 10, 60, 300, 600];

/// `GET /runs/{id}/clock`, and the `clock` channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ClockState {
    /// Virtual now (`null` before the first step).
    pub now: Option<Ts>,
    /// Virtual seconds per wall second (0 = unpaced).
    pub speed: u32,
    /// True when the driver is not pulling events.
    pub paused: bool,
    /// Trading day in progress (or the last one).
    pub day: Option<TradingDay>,
    /// Session part at `now`.
    pub session: Session,
    /// Current bucket.
    pub bucket: Option<BucketId>,
    /// Minute of the regular session (0 at 09:30), when inside it.
    pub minute_of_session: Option<u16>,
    /// Sessions completed.
    pub sessions_done: u32,
    /// Sessions of the run.
    pub sessions: u32,
    /// Run status.
    pub status: RunStatus,
}

/// `GET /runs/{id}/symbols/{ticker}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SymbolDetail {
    /// Profile.
    pub info: SymbolInfo,
    /// Last price.
    pub last: Option<f64>,
    /// Change since the previous close (decimal).
    pub change_pct: Option<f64>,
    /// Data quality of the features.
    pub quality: Option<DataQuality>,
    /// Current screener tags.
    pub tags: Vec<Tag>,
}

/// `GET /runs/{id}/symbols/{ticker}/indicators`: series aligned to the bars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct IndicatorSeriesBody {
    /// Bar open times.
    pub ts: Vec<Ts>,
    /// Series by key, one value per bar (`null` while warming up or where undefined). `set=` value →
    /// keys: `vwap` → `vwap` (intraday timeframes only); `ema` → `ema9`, `ema20`; `bands` → `bb_mid`,
    /// `bb_upper`, `bb_lower`; `atr` → `atr`; `rsi` → `rsi`; `volume` → `volume`; `rv_pace` → `rv_pace`
    /// (intraday timeframes, active run only: realised variance of today's one-minute log returns so far
    /// over the forecast variance for the same part of the session, at the bar's last minute).
    pub series: BTreeMap<String, Vec<Option<f64>>>,
}

/// One row of the screener table: the candidate flattened, plus market columns (docs/04 §5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ScreenerRow {
    /// The candidate.
    #[serde(flatten)]
    pub candidate: ScreenerCandidate,
    /// Ticker.
    pub ticker: String,
    /// Last price.
    pub last: Option<f64>,
    /// Change since the previous close (decimal).
    pub change_pct: Option<f64>,
    /// Opening gap (decimal).
    pub gap_pct: Option<f64>,
    /// Relative volume for the time of day.
    pub rvol: Option<f64>,
    /// Daily ATR as a fraction of price.
    pub atr_pct: Option<f64>,
    /// Dollar volume today.
    pub dollar_volume: Option<f64>,
    /// Quoted spread, basis points.
    pub spread_bps: Option<f64>,
    /// Most probable intraday pattern with its probability, calibration status and sample size.
    pub top_pattern: Option<TopPattern>,
    /// A live plan exists for the symbol.
    pub has_plan: bool,
    /// A position is open in the symbol.
    pub has_position: bool,
    /// Up to 40 one-minute closes, oldest first.
    pub spark: Vec<f64>,
}

/// The most probable day type of a symbol (`ScreenerRow.top_pattern`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TopPattern {
    /// Pattern.
    pub kind: PatternKind,
    /// Its probability: value, raw value, 90% interval, calibration status and resolved cases.
    pub prob: Prob,
}

/// `GET /runs/{id}/screener` and the `screener` channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ScreenerSnapshot {
    /// Scan time (`null` before the first scan).
    pub as_of: Option<Ts>,
    /// Rows: eligible ranked first, then rejected.
    pub candidates: Vec<ScreenerRow>,
}

/// `GET /runs/{id}/plans/{plan_id}`: the whole trail of one plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PlanTrailBody {
    /// The plan, with its current status, ticker and latest allocation's `qty` and `binding`.
    pub plan: PlanItem,
    /// The latest allocation decision.
    pub allocation: Option<AllocationDecision>,
    /// The latest risk decision.
    pub decision: Option<RiskDecision>,
    /// Orders of the plan.
    pub orders: Vec<OrderItem>,
    /// Fills of those orders.
    pub fills: Vec<FillItem>,
    /// The closed trade, if any.
    pub trade: Option<TradeItem>,
    /// The shadow resolution, if resolved.
    pub resolution: Option<PlanResolution>,
}

impl PlanTrailBody {
    /// The body of a stored trail, with tickers from `u`.
    pub fn new(u: &Universe, t: artha_store::PlanTrail) -> Self {
        Self {
            plan: PlanItem::new(u, t.plan, t.allocation.as_ref()),
            allocation: t.allocation,
            decision: t.decision,
            orders: t.orders.into_iter().map(|o| OrderItem::new(u, o)).collect(),
            fills: t.fills.into_iter().map(|f| FillItem::new(u, f)).collect(),
            trade: t.trade.map(|x| TradeItem::new(u, x)),
            resolution: t.resolution,
        }
    }
}

/// `GET /runs/{id}/orders/{order_id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OrderDetailBody {
    /// The order.
    pub order: OrderItem,
    /// Its fills.
    pub fills: Vec<FillItem>,
}

/// Record counts of one strategy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct StrategyCountsBody {
    /// Plans proposed.
    pub plans: u64,
    /// Abstentions.
    pub abstentions: u64,
    /// Closed trades.
    pub trades: u64,
}

/// `GET /runs/{id}/strategies`: one registry entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct StrategyInfo {
    /// Strategy id.
    pub id: String,
    /// Strategy version.
    pub version: u32,
    /// Enabled now.
    pub enabled: bool,
    /// Named parameters.
    pub parameters: BTreeMap<String, f64>,
    /// Stored counts.
    pub counts: StrategyCountsBody,
}

/// `POST /runs/{id}/kill-switch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct KillSwitchBody {
    /// True to engage, false to re-arm.
    pub engage: bool,
    /// Reason, recorded with the event.
    #[serde(default)]
    pub reason: String,
}

/// `POST /runs/{id}/strategies/{strategy_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StrategyToggleBody {
    /// Enabled.
    pub enabled: bool,
}

/// One point of `GET /runs/{id}/portfolio/history`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PortfolioPoint {
    /// Time.
    pub ts: Ts,
    /// Equity.
    pub equity: Money,
    /// Settled plus unsettled cash.
    pub cash: Money,
    /// Gross exposure.
    pub gross_exposure: Money,
    /// Drawdown from the peak (decimal).
    pub drawdown: f64,
}

/// `POST /runs/{id}/orders`: a manual paper order, gated like any other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ManualOrderBody {
    /// Ticker (upper case).
    pub ticker: String,
    /// Side.
    pub side: OrderSide,
    /// Shares.
    pub qty: i64,
    /// Order type.
    pub kind: OrderKind,
    /// Protective stop, dollars.
    #[serde(default)]
    pub stop_px: Option<f64>,
}

/// Seeds of `POST /backtests`: a list, or a range `{ from, count }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(untagged)]
pub enum SeedSpec {
    /// Explicit seeds.
    List(Vec<u64>),
    /// `count` seeds from `from`.
    Range {
        /// First seed.
        from: u64,
        /// Number of seeds.
        count: u32,
    },
}

impl SeedSpec {
    /// The seeds, in order.
    pub fn seeds(&self) -> Vec<u64> {
        match self {
            Self::List(v) => v.clone(),
            Self::Range { from, count } => (0..u64::from(*count)).map(|i| from + i).collect(),
        }
    }
}

/// `POST /backtests`. Overrides are merged over the server's defaults, as in `POST /runs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateBacktestBody {
    /// Seeds.
    pub seeds: SeedSpec,
    /// Sessions per seed.
    pub sessions: u32,
    /// Label (reports with the same label form a family for the deflated Sharpe).
    #[serde(default)]
    pub label: Option<String>,
    /// Opening deposit, dollars.
    #[serde(default)]
    pub starting_cash: Option<Money>,
    /// First trading day.
    #[serde(default)]
    pub start_day: Option<TradingDay>,
    /// Burn-in sessions per seed (default 20; 0 = none).
    #[serde(default)]
    pub burn_in_sessions: Option<u32>,
    /// Preset applied over the defaults before the overrides (`exercise`; default: the server's).
    #[serde(default)]
    pub preset: Option<Preset>,
    /// Market preset applied to the market section before its overrides: `standard`
    /// (`drift_scale` 1), `hard` (0.35) or `null` (0: no directional term, labelled `null market: `;
    /// ADR 017). Default: the server's.
    #[serde(default)]
    pub market_preset: Option<MarketPreset>,
    /// Market overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub market: Option<serde_json::Value>,
    /// Policy overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub policy: Option<serde_json::Value>,
    /// Strategies overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub strategies: Option<serde_json::Value>,
    /// Inference overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub siddhi: Option<serde_json::Value>,
    /// Screener overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub screener: Option<serde_json::Value>,
    /// Store every event of each seed's run (plans, decisions, orders, …), not only trades,
    /// summaries and session-close portfolio rows (as `artha backtest --keep-events`).
    #[serde(default)]
    pub keep_events: bool,
    /// Overrides by dotted key, applied after the presets and the section overrides (as
    /// `artha backtest --set key=value`): `{"policy.kelly_enabled": false, "strategies.orb_long.target_r": 2.5}`.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub set: Option<BTreeMap<String, serde_json::Value>>,
    /// Enable only these playbooks (as `artha backtest --strategies a,b`).
    #[serde(default)]
    pub enable_only: Option<Vec<String>>,
    /// A sweep (as `artha backtest --sweep key=v1,v2`): each key with its values; the grid of every
    /// combination (keys in sorted order, the first varying slowest) runs as one report per point,
    /// at most 64 points.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub sweep: Option<BTreeMap<String, Vec<serde_json::Value>>>,
}

/// `202` response of `POST /backtests`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BacktestCreated {
    /// Report id (the first point's, for a sweep).
    pub report_id: String,
    /// Every report queued, in grid order (one for a plain backtest).
    #[serde(default)]
    pub report_ids: Vec<String>,
    /// Sweep id (`sw_…`), for a sweep: `GET /backtests/sweeps/{sweep_id}` once every point is done.
    #[serde(default)]
    pub sweep_id: Option<String>,
}

/// One entry of `GET /backtests`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BacktestListItem {
    /// Report id.
    pub report_id: String,
    /// Label.
    pub label: Option<String>,
    /// "queued" | "running" | "completed" | "failed".
    pub status: String,
    /// Seeds in the backtest (same as `seeds_total`, kept for older readers).
    pub seeds: u32,
    /// Seeds in the backtest.
    pub seeds_total: u32,
    /// Seeds finished so far.
    pub seeds_done: u32,
    /// Median net return across seeds (decimal), once completed.
    pub net_median: Option<f64>,
    /// Pooled expectancy in R, once completed.
    pub expectancy_r: Option<f64>,
    /// Error message of a failed backtest.
    pub error: Option<String>,
}

/// Response of the `DELETE` endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Deleted {
    /// Id of what was deleted.
    pub deleted: String,
}

/// Payload of the `symbol:{ticker}` channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SymbolLive {
    /// Current features.
    pub features: Option<FeatureSet>,
    /// Latest inference.
    pub inference: Option<InferenceResult>,
}

/// Kind of an `alerts` frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    /// Kill switch engaged or re-armed.
    KillSwitch,
    /// Invalid input skipped, or a command refused.
    DataFault,
    /// The run's status changed.
    RunStatus,
}

/// Payload of the `alerts` channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AlertData {
    /// Kind.
    pub kind: AlertKind,
    /// Message.
    pub message: String,
    /// Virtual time.
    pub at: Option<Ts>,
    /// Kill state, for `kill_switch`.
    pub kill: Option<KillState>,
    /// Run status, for `run_status`.
    pub status: Option<RunStatus>,
}
