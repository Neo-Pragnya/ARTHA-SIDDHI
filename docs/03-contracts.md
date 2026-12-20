# 03 — Contracts

The types every crate shares. They live in `artha-core` and are **frozen** once the foundation package lands: builders may add derives, constructors and helper methods, but a renamed, removed or re-typed field is a contract change and goes through [plan/contract-changes.md](plan/contract-changes.md).

Code blocks fix names, fields and meaning. Derives are implied: every type is `Debug + Clone + PartialEq + Serialize + Deserialize`; identifiers and small enums are also `Copy + Eq + Hash + Ord`; every type exposed by the API also derives `utoipa::ToSchema`.

## 1. Wire conventions

| Topic | Rule |
|---|---|
| Field names | `snake_case` |
| Enums | `snake_case` strings; data-carrying enums are internally tagged with `"type"` |
| Time | `Ts` → RFC 3339 UTC with milliseconds (`2025-01-02T14:30:00.000Z`); `TradingDay` → `2025-01-02` |
| Money | JSON number in dollars (six decimals at most); in Rust an integer count of micro-dollars |
| Prices, ratios | `f64`; volatilities and percentages as decimals (0.25 = 25%) |
| Missing | `null`, never `0` and never `NaN` (a `NaN` must not be serialised; convert to `None`) |
| Identifiers | Sequence identifiers are JSON numbers; `RunId` is a string |

## 2. Identifiers, time, money

```rust
pub struct SymbolId(pub u32);        // dense index into the run's universe; stable for the run
pub struct RunId(pub String);        // "run_" + 12 base32 characters; assigned by the shell, never by the kernel

// Per-run sequence numbers starting at 1, assigned by the kernel in output order.
pub struct PlanId(pub u64);
pub struct DecisionId(pub u64);
pub struct IntentId(pub u64);
pub struct OrderId(pub u64);
pub struct FillId(pub u64);
pub struct TradeId(pub u64);
pub struct EventSeq(pub u64);        // position of an output event in the run's stream

pub struct Ts(pub i64);              // epoch milliseconds, UTC
pub struct TradingDay(pub chrono::NaiveDate);

pub enum Session { Pre, Regular, Post, Closed }
pub enum Timeframe { M1, M5, M15, D1 }               // wire: "1m" "5m" "15m" "1d"

pub enum BucketId { Premarket, Open, LateMorning, Midday, Observation, Afternoon, PowerHour, Overnight }

pub struct Money(pub i64);           // micro-dollars (1e-6 USD)
impl Money {
    pub const ZERO: Money;
    pub fn from_dollars(x: f64) -> Money;               // rounds half away from zero
    pub fn dollars(self) -> f64;
    /// Notional of `qty` shares at `px`, the price as given (to the micro-dollar; fills are already on the tick).
    pub fn notional(px: f64, qty: i64) -> Money;
    // checked add/sub/neg, Ord, Sum
}

pub enum Environment { Backtest, Paper, Live }         // the engine refuses Live
```

Calendar and clock:

```rust
pub trait Calendar: Send + Sync {
    fn is_trading_day(&self, d: TradingDay) -> bool;
    fn next_trading_day(&self, d: TradingDay) -> TradingDay;
    fn prev_trading_day(&self, d: TradingDay) -> TradingDay;
    fn session_bounds(&self, d: TradingDay) -> SessionBounds;   // pre_open, open, close, post_close as Ts (early closes included)
    fn trading_day_of(&self, ts: Ts) -> TradingDay;             // by America/New_York date
    fn session_at(&self, ts: Ts) -> Session;
    fn minute_of_session(&self, ts: Ts) -> Option<u16>;         // 0 at the regular open; None outside the regular session
    fn bucket_at(&self, ts: Ts, buckets: &[BucketWindow]) -> Option<BucketId>;
}
pub struct UsEquityCalendar;         // built-in holiday and early-close table, 2024–2027

pub trait Clock: Send + Sync { fn now(&self) -> Ts; }
```

## 3. Market data

```rust
pub struct SymbolInfo {
    pub id: SymbolId,
    pub ticker: String,              // synthetic tickers are 4 letters starting with "Z" in mock mode, plus the benchmark "ZMKT"
    pub name: String,
    pub sector: Sector,              // 11 sectors: Technology, HealthCare, Financials, ConsumerDiscretionary, ConsumerStaples,
                                     // Industrials, Energy, Materials, Utilities, RealEstate, CommunicationServices (snake_case on the wire)
    pub archetype: Archetype,        // NanoCap, MicroCap, SmallCap, MidCap, LargeCap, IndexEtf
    pub float_shares: f64,
    pub shares_out: f64,
    pub tick: f64,                   // 0.01 at or above $1.00, 0.0001 below
    pub is_benchmark: bool,
}
pub struct Universe { pub symbols: Vec<SymbolInfo>, pub benchmark: SymbolId }

pub struct Bar {
    pub ts: Ts,                      // bar OPEN time
    pub o: f64, pub h: f64, pub l: f64, pub c: f64,
    pub v: f64,                      // shares
    pub vwap: f64,                   // volume-weighted price of the bar
    pub n: u32,                      // trade count (0 = no trades; then o=h=l=c=previous close and v=0)
    pub session: Session,
}
pub struct Quote { pub ts: Ts, pub bid: f64, pub ask: f64, pub bid_sz: f64, pub ask_sz: f64 }

pub struct Halt { pub symbol: SymbolId, pub start: Ts, pub end: Option<Ts>, pub code: HaltCode }   // Volatility, NewsPending
pub struct CatalystItem {
    pub id: u64, pub symbol: SymbolId, pub ts: Ts,     // ts = publication time
    pub kind: CatalystKind,          // Earnings, Guidance, Regulatory, Contract, Offering, Promotion, Analyst, Other
    pub headline: String,
    pub credibility: f64,            // 0..1, assigned by the source in mock mode
    pub sentiment: f64,              // -1..1
}
```

Invariants for a valid bar: `l ≤ min(o, c) ≤ max(o, c) ≤ h`, `v ≥ 0`, all finite, prices `> 0`, `l ≤ vwap ≤ h`. The provider checks them; the kernel re-checks and emits `DataFault` on failure. `Bar::validate` returns the first failing rule as a `BarFault`, checked in this order: `NonFinite` (`bar_non_finite`), `NonPositivePrice` (`bar_non_positive_price`), `RangeInverted` (`bar_range_inverted`), `NegativeVolume` (`bar_negative_volume`), `VwapOutsideRange` (`bar_vwap_outside_range`), `EmptyBarNotFlat` (`bar_empty_not_flat`: a bar with `n = 0` must be flat with zero volume); the code in brackets is the `DataFault.code`. A duplicated bar is refused as `duplicate_bar`; a reordered batch is not a fault (the kernel sorts each minute's bars by symbol).

## 4. Features

The feature set is defined field by field in [06 §3–4](06-features-and-screener.md). Shape:

```rust
pub struct FeatureSet {
    pub symbol: SymbolId,
    pub as_of: Ts,                   // close time of the last completed bar used
    pub schema: u32,                 // FEATURE_SCHEMA; bumps on any field change
    pub intraday: IntradayFeatures,  // all fields Option<f64> unless stated
    pub daily: DailyFeatures,        // computed from completed sessions only
    pub quality: DataQuality,
}
pub struct DataQuality { pub stale: bool, pub bars_missing_today: u16, pub warm: bool, pub halted: bool, pub last_bar: Ts }
```

`None` means "not available" (warming up, undefined, missing input). Consumers treat it as missing, never as zero.

## 5. Screener and inference

```rust
pub struct Evidence {
    pub key: String,                 // stable dotted name, e.g. "intraday.rvol_tod"
    pub value: Option<f64>,          // raw value
    pub norm: Option<f64>,           // value mapped to 0..1 (or -1..1 when signed) by the consumer's rule
    pub weight: f64,                 // contribution weight in the consumer's score; 0 when informational
    pub missing: bool,
    pub note: Option<String>,
}

pub struct ScreenerCandidate {
    pub symbol: SymbolId, pub as_of: Ts,
    pub eligible: bool,
    pub rejections: Vec<RejectCode>, // empty when eligible
    pub score: f64,                  // 0..100, higher ranks first
    pub rank: Option<u32>,           // 1-based among eligible; None when not eligible
    pub tags: Vec<Tag>,              // GapUp, GapDown, HighRvol, Squeeze, TrendDay, NearHigh, Catalyst, Illiquid, PumpRisk, ...
    pub components: Vec<Evidence>,
    pub pump_risk: Option<PumpRisk>,
}
pub struct PumpRisk { pub score: f64 /* 0..100 */, pub confidence: f64, pub evidence: Vec<Evidence> }
pub enum RejectCode { PriceBelowMin, PriceAboveMax, DollarVolumeLow, AtrPctLow, AtrPctHigh, SpreadWide, NotWarm, StaleData, Halted, PumpRisk, Benchmark, Excluded }

pub enum RegimeState { Bull, Chop, Bear, Stress }
pub struct MarketRegime {
    pub as_of: Ts,
    pub probs: [f64; 4],             // filtered probabilities in RegimeState order; sums to 1
    pub state: RegimeState,          // argmax
    pub model_version: u32,
    pub warm: bool,                  // false until the model has been fitted
}

pub enum PatternKind {
    // intraday day types
    SpikeFade, TrendUp, PlungeRecover, TrendDown, Range,
    // multi-day episodes
    Rally, Selloff, BlowOff, Bottom, Consolidation, Neutral,
}
pub enum CalibrationStatus { Uncalibrated, Shrunk, Calibrated }
pub struct Prob {
    pub p: f64,                      // the probability to use
    pub raw: f64,                    // before calibration
    pub lo: f64, pub hi: f64,        // 90% interval
    pub status: CalibrationStatus,
    pub n: u32,                      // resolved cases behind the calibration map
}
pub struct PatternHypothesis { pub kind: PatternKind, pub prob: Prob, pub evidence: Vec<Evidence> }

pub struct VolForecast {
    pub sigma_day: f64,              // forecast standard deviation of today's open-to-close log return
    pub sigma_rem: f64,              // same, for the remainder of the regular session from as_of
    pub sigma_min: f64,              // for the next minute, seasonally adjusted
    pub ewma: Option<f64>, pub har: Option<f64>,    // component daily forecasts (annualised)
    pub method: VolMethod,           // Ewma, Har, Blend
}

pub struct InferenceResult {
    pub symbol: SymbolId, pub as_of: Ts,
    pub regime: MarketRegime,
    pub intraday: Vec<PatternHypothesis>,   // the five day types; probabilities sum to 1
    pub multiday: Vec<PatternHypothesis>,   // the six episodes; probabilities sum to 1
    pub vol: VolForecast,
    pub abstain: Option<AbstainCode>,       // NotWarm, StaleData, LowConfidence, Halted
    pub model_version: u32,
}

/// Carried from inference to strategies and to the outcome estimate (doc 07 §4.3).
pub struct TemplateFit { pub kind: PatternKind, pub amplitude: f64, pub peak_tau: Option<f64>, pub width: Option<f64>, pub retrace: Option<f64>, pub llr: f64 }
pub struct DayTypePosterior {
    pub as_of: Ts,
    pub probs: [Prob; 5],            // SpikeFade, TrendUp, PlungeRecover, TrendDown, Range
    pub best: Vec<TemplateFit>,      // the best-fitting template of each day type
    pub drift_path: Vec<f64>,        // posterior-mean drift per remaining 5-minute step, in units of sigma_day
    #[serde(skip)] pub type_drift_paths: Vec<Vec<f64>>, // each day type's own drift path (same units); not serialised (WP-47, doc 07 §6.2)
    pub temperature: f64,
}

pub enum OutcomeMethod { Analytic, MonteCarlo }
pub enum OutcomeEntryModel { Immediate, Conditional }   // siddhi.outcome_entry_model, snake_case; default Immediate (WP-47)
pub struct OutcomeEstimate {
    pub horizon_min: u32,
    pub p_target: Prob,              // first target reached before the stop, within the horizon
    pub p_stop: f64, pub p_timeout: f64,     // p_target.raw + p_stop + p_timeout = 1 before calibration
    pub exp_r_gross: f64,            // expected result in R, before costs
    pub exp_r_net: f64,              // after estimated costs
    pub exp_r_net_lo: f64,           // using p_target.lo — the conservative figure used for ranking
    pub r2_net_lo: f64,              // E[R_net²] under the same reweighting; sizing uses exp_r_net_lo / r2_net_lo (09 §4.1)
    pub r_quantiles: [f64; 5],       // 5, 25, 50, 75, 95 %
    pub mae_r_q50: f64, pub mae_r_q95: f64,  // adverse excursion in R
    pub method: OutcomeMethod, pub n_paths: u32,
    pub drift_used: f64, pub sigma_used: f64,
    pub p_entry: Option<f64>,        // conditional entry model only: share of paths that entered; omitted from JSON when None (WP-47)
}
```

## 6. Plans, allocation, risk

```rust
pub enum Side { Long, Short }                   // the Phase 1 policy rejects Short
pub struct StrategyRef { pub id: String, pub version: u32 }

pub enum EntrySpec {
    Market,
    Limit { px: f64 },
    StopLimit { trigger: f64, limit: f64 },     // buy when price trades at or above trigger, limit caps the fill
}
pub struct Target { pub px: f64, pub frac: f64 }   // fraction of the position; fractions sum to 1

pub enum PlanStatus { Proposed, Sized, Approved, Rejected, Working, Open, Closed, Expired, Cancelled, Shadow, Superseded }   // Shadow, Superseded: doc 08 §3.1

pub struct TradePlan {
    pub id: PlanId, pub symbol: SymbolId, pub created: Ts,
    pub strategy: StrategyRef, pub bucket: BucketId, pub side: Side,
    pub thesis: PatternKind,
    pub entry: EntrySpec,
    pub ref_px: f64,                 // price the plan was built from (last completed close)
    pub stop_px: f64,
    pub targets: Vec<Target>,        // at least one; ascending for longs
    pub expiry: Ts,                  // entry not filled by then → Expired
    pub time_stop: Ts,               // position still open then → exit at market
    pub r_per_share: f64,            // planned entry price − stop, > 0
    pub est_cost_per_share: f64,     // spread, impact and fees, round trip
    pub outcome: OutcomeEstimate,
    pub invalidation: Vec<String>,   // stable codes, e.g. "close_below_vwap_2bars"
    pub evidence: Vec<Evidence>,
    pub status: PlanStatus,
    pub shadow_reason: Option<AbstainCode>,   // None for a real plan; the abstention code of a shadow plan (doc 08 §3.1)
}

pub struct Abstention { pub symbol: SymbolId, pub as_of: Ts, pub strategy: StrategyRef, pub code: AbstainCode, pub detail: Vec<Evidence>,
                        pub plan: Option<PlanId> }   // the shadow plan made from it, if any
pub enum AbstainCode { NotWarm, StaleData, LowConfidence, Halted, NoSetup, NegativeEdge, OutsideBucket, RegimeBlocked, CostsExceedEdge, BurnIn }

pub enum SizingBound { Risk, Cash, PositionCap, Liquidity, Bucket, Kelly, Slots, MinNotional, Zero }
pub struct AllocationDecision {
    pub plan: PlanId, pub as_of: Ts,
    pub rank: u32, pub utility: f64,
    pub qty: i64,                    // 0 = not funded
    pub notional: Money, pub risk: Money,        // risk = qty × (r_per_share + est_cost_per_share)
    pub binding: SizingBound,        // the bound that set qty; with qty = 0 the bound that reached zero (09 §4.1)
    pub qty_by_risk: i64, pub qty_by_cash: i64, pub qty_by_position_cap: i64,
    pub qty_by_liquidity: i64, pub qty_by_bucket: i64, pub kelly_scale: f64,
}

pub enum RiskCode {
    EnvironmentRefused, KillSwitch, DailyLossLimit, DrawdownLimit,
    StaleData, Halted, OutsideSession, BucketClosed,
    SideNotAllowed, PriceBelowMin, PumpRisk, EventRestricted,
    ZeroQuantity, InvalidStop, InsufficientCash, BucketEnvelope,
    PositionCap, SymbolConcentration, SectorCap, GrossExposure, MaxOpenPositions, OpenRisk,
    LiquidityCap, SpreadWide, OrderRate, DuplicateIntent, OvernightNotAllowed,
}
pub struct RiskCheck {
    pub code: RiskCode, pub passed: bool, pub value: f64, pub limit: f64,
    pub binding: Option<SizingBound>,   // ZeroQuantity on a plan: the bound that reached zero; otherwise None
}
pub enum RiskSubject { Plan { plan: PlanId }, Manual { symbol: SymbolId }, Exit { symbol: SymbolId } }
pub struct RiskDecision {
    pub id: DecisionId, pub subject: RiskSubject, pub as_of: Ts,
    pub approved: bool,
    pub checks: Vec<RiskCheck>,      // every check that ran, in the fixed order of RiskCode; failed ones are the rejection reasons
    pub policy_version: u32,
    pub client_ref: Option<String>,  // a manual order's reference (docs/04 §7); None otherwise
}
```

## 7. Orders, fills, ledger, positions, trades

```rust
pub enum OrderSide { Buy, Sell }
pub enum OrderKind { Market, Limit { px: f64 }, Stop { px: f64 }, StopLimit { stop: f64, limit: f64 } }
pub enum Tif { Day, Ioc }
pub enum OrderRole { Entry, StopLoss, TakeProfit, Exit }

pub struct OrderIntent {
    pub id: IntentId,
    pub key: String,                 // idempotency key: "{run}:{plan or 'm'}:{role}:{n}"
    pub plan: Option<PlanId>, pub decision: DecisionId,
    pub symbol: SymbolId, pub side: OrderSide, pub qty: i64,
    pub kind: OrderKind, pub tif: Tif, pub role: OrderRole,
    pub parent: Option<IntentId>,    // children are held until the parent fills
    pub oco: Option<u64>,            // orders sharing a group cancel each other on fill
    pub env: Environment, pub created: Ts,
    pub client_ref: Option<String>,  // a manual order's reference, copied from its command; None otherwise
}

pub enum OrderStatus { Held, New, PartiallyFilled, Filled, Cancelled, Rejected, Expired }
pub struct Order {
    pub id: OrderId, pub intent: OrderIntent,
    pub status: OrderStatus,
    pub filled_qty: i64, pub avg_px: f64,
    pub created: Ts, pub updated: Ts,
    pub reason: Option<String>,      // why cancelled, rejected or expired
}
pub struct Fill {
    pub id: FillId, pub order: OrderId, pub symbol: SymbolId, pub side: OrderSide,
    pub qty: i64, pub px: f64, pub fees: Money, pub ts: Ts,
    pub ref_px: f64,                 // mid at decision time for entries; trigger price for stops
    pub slippage_bps: f64,           // signed, positive = worse than ref_px
}

pub struct CashState { pub settled: Money, pub unsettled: Money, pub reserved: Money }   // available = settled − reserved
pub enum LedgerKind { Deposit, Buy, Sell, Fee, Reserve, Release, Settle }
pub struct LedgerEntry {
    pub seq: u64, pub ts: Ts, pub kind: LedgerKind,
    pub symbol: Option<SymbolId>, pub fill: Option<FillId>, pub order: Option<OrderId>,
    pub d_settled: Money, pub d_unsettled: Money, pub d_reserved: Money,
    pub after: CashState,
    pub settles_on: Option<TradingDay>,
}

pub struct Position {
    pub symbol: SymbolId, pub qty: i64, pub avg_px: f64, pub cost: Money,
    pub opened: Ts, pub plan: Option<PlanId>, pub bucket: BucketId,
    pub stop_px: Option<f64>, pub last_px: f64,
    pub unrealized: Money, pub realized: Money,
    pub mfe_px: f64, pub mae_px: f64,          // best and worst price seen while open
}
pub struct BucketState { pub id: BucketId, pub enabled: bool, pub weight: f64, pub envelope: Money, pub used: Money, pub reserved: Money, pub open_risk: Money, pub realized_day: Money }
pub enum KillState { Armed, Engaged { reason: String, at: Ts } }
pub struct PortfolioSnapshot {
    pub as_of: Ts, pub cash: CashState,
    pub equity: Money, pub gross_exposure: Money,
    pub day_pnl: Money, pub realized_day: Money, pub unrealized: Money,
    pub peak_equity: Money, pub drawdown: f64,
    pub open_positions: u32, pub open_risk: Money,
    pub buckets: Vec<BucketState>, pub kill: KillState,
    pub pending_settlements: Vec<SettlementDue>,   // unsettled proceeds by day, ascending; sum = cash.unsettled
}
pub struct SettlementDue { pub settle_day: TradingDay, pub amount: Money }

pub enum ExitReason { Target, Stop, TimeStop, BucketEnd, SessionEnd, Invalidated, Manual, Kill }
pub struct Trade {
    pub id: TradeId, pub plan: Option<PlanId>, pub symbol: SymbolId,
    pub strategy: Option<StrategyRef>, pub bucket: BucketId,
    pub thesis: Option<PatternKind>, pub regime: RegimeState,
    pub entry_ts: Ts, pub exit_ts: Ts, pub qty: i64,
    pub entry_px: f64, pub exit_px: f64,       // quantity-weighted averages
    pub gross: Money, pub fees: Money, pub net: Money,
    pub r: f64,                      // net / planned risk
    pub mae_r: f64, pub mfe_r: f64,
    pub slip_entry_bps: f64, pub slip_exit_bps: f64,
    pub exit_reason: ExitReason,
    pub p_target: Option<f64>,       // the probability stated at entry
    pub hit_target: bool,
    pub hold_min: u32,
}
```

Shadow resolution of every proposed plan ([10 §6](10-paper-execution.md)):

```rust
pub enum ShadowOutcome { NotEntered, Target, Stop, Timeout }
pub struct PlanResolution { pub plan: PlanId, pub resolved: Ts, pub outcome: ShadowOutcome, pub r: f64, pub mae_r: f64, pub mfe_r: f64, pub entered: Option<Ts> }
```

Evaluation types (`EvalSummary`, `GroupStats`, `CalibrationReport`, `TruthReport`, `BacktestReport`) are specified in [11 §6](11-evaluation-and-backtest.md) and also live in core.

## 8. Events

```rust
pub enum InputEvent {
    SessionOpen  { day: TradingDay, ts: Ts },                 // settlement, daily resets
    MinuteClose  { ts: Ts, bars: Vec<(SymbolId, Bar)>, quotes: Vec<(SymbolId, Quote)> },   // ts = close time; bars sorted by SymbolId
    HaltChange   { halt: Halt },
    Catalyst     { item: CatalystItem },
    SessionClose { day: TradingDay, ts: Ts },                 // daily features, evaluation roll-up
    Command      { ts: Ts, cmd: Command },
}
pub enum Command {
    ManualOrder { symbol: SymbolId, side: OrderSide, qty: i64, kind: OrderKind, stop_px: Option<f64>, client_ref: Option<String> },
    CancelOrder { order: OrderId },
    ClosePosition { symbol: SymbolId },
    KillSwitch { engage: bool, reason: String },
    SetStrategyEnabled { id: String, enabled: bool },
}

pub struct OutputEvent { pub seq: EventSeq, pub ts: Ts, pub body: OutputBody }
pub enum OutputBody {
    DataFault { symbol: Option<SymbolId>, code: String, detail: String },
    RegimeUpdated(MarketRegime),
    ScreenerUpdated { candidates: Vec<ScreenerCandidate> },   // eligible ones ranked first, then rejected, capped by config
    InferenceUpdated(InferenceResult),
    PlanProposed(TradePlan),
    PlanStatusChanged { plan: PlanId, status: PlanStatus, reason: Option<String> },
    Abstained(Abstention),
    AllocationDecided(AllocationDecision),
    RiskDecided(RiskDecision),
    IntentCreated(OrderIntent),
    OrderUpdated(Order),
    Filled(Fill),
    Ledger(LedgerEntry),
    PositionUpdated(Position),                                // qty 0 = closed
    Portfolio(PortfolioSnapshot),                             // at most once per step
    TradeClosed(Trade),
    PlanResolved(PlanResolution),
    BucketChanged { from: Option<BucketId>, to: Option<BucketId> },
    KillSwitchChanged(KillState),
    SessionSummary { day: TradingDay, summary: EvalSummary },
    BurnInDone(BurnInSummary),                                // first event of the reported stream (doc 11 §8)
}
pub struct BurnInSummary { pub sessions: u32, pub plans: u32, pub entered: u32, pub resolved: u32, pub by_strategy: Vec<StrategyCases> }
pub struct StrategyCases { pub strategy: StrategyRef, pub entered: u32, pub target: u32, pub stop: u32, pub timeout: u32 }
```

Tie order of input events with the same `ts`: `SessionOpen` < `HaltChange` < `Catalyst` < `MinuteClose` < `Command` < `SessionClose`.

`FeatureSet` values are not output events (too many). The kernel exposes them through `KernelView`; the shell publishes the ones clients subscribe to.

## 9. Run and policy

```rust
pub enum RunMode { Paper, Backtest }
pub enum RunStatus { Created, Running, Paused, Completed, Halted, Interrupted, Failed }
pub struct RunConfig {
    pub id: RunId, pub mode: RunMode, pub env: Environment,
    pub seed: u64,
    pub market: MarketConfig,        // doc 05
    pub policy: Policy,              // doc 09
    pub strategies: StrategiesConfig,// doc 08
    pub siddhi: SiddhiConfig,        // doc 07
    pub screener: ScreenerConfig,    // doc 06 §6 (added in I-1)
    pub start_day: TradingDay,       // first reported session
    pub sessions: u32,               // reported sessions from start_day
    pub burn_in_sessions: u32,       // learning-only sessions before start_day (default 20 since WP-47; doc 11 §8)
    pub starting_cash: Money,
    pub config_hash: String,         // hex SHA-256 of the canonical JSON of everything above except id
    pub label: Option<String>,
}
pub struct RunInfo { pub config: RunConfig, pub status: RunStatus, pub created_wall: String, pub clock: Option<Ts>, pub sessions_done: u32, pub last_seq: u64,
                     pub burn_in: Option<BurnInSummary> }   // set once the first reported step has run
pub enum Preset { Exercise }         // doc 11 §8: applied over the defaults before any override
impl RunConfig { pub fn is_exercise(&self) -> bool }   // strategies.min_edge_r < 0
```

`sessions_done` counts reported sessions only. `SYNTHETIC_NOTICE` (every result) and `EXERCISE_NOTICE` (results of an exercise run, after the first) are constants in `artha-core::eval`; `notice(exercise)` joins them.

`Policy`, `BucketWindow`, `MarketConfig`, `StrategiesConfig`, `SiddhiConfig` and `ScreenerConfig` are specified in their own documents and defined in core, each with a `version: u32` and a `Default` that matches the shipped `config/*.toml`.

## 10. Storage schema

SQLite. JSON columns hold the serialised core type; scalar columns exist only where queries filter or sort on them.

```sql
CREATE TABLE schema_version (version INTEGER NOT NULL);

CREATE TABLE runs (
  run_id TEXT PRIMARY KEY, mode TEXT NOT NULL, status TEXT NOT NULL, seed INTEGER NOT NULL,
  label TEXT, config_hash TEXT NOT NULL, config_json TEXT NOT NULL,
  created_wall TEXT NOT NULL, clock_ms INTEGER, sessions_done INTEGER NOT NULL DEFAULT 0, last_seq INTEGER NOT NULL DEFAULT 0,
  burn_in TEXT                     -- BurnInSummary JSON, set by the BurnInDone event (migration 2)
);

CREATE TABLE plans      (run_id TEXT, plan_id INTEGER, symbol_id INTEGER, created_ms INTEGER, strategy TEXT, bucket TEXT, status TEXT, json TEXT, PRIMARY KEY (run_id, plan_id));
CREATE TABLE abstentions(run_id TEXT, seq INTEGER, symbol_id INTEGER, ts_ms INTEGER, strategy TEXT, code TEXT, json TEXT, PRIMARY KEY (run_id, seq));
CREATE TABLE allocations(run_id TEXT, plan_id INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, plan_id, ts_ms));
CREATE TABLE decisions  (run_id TEXT, decision_id INTEGER, plan_id INTEGER, ts_ms INTEGER, approved INTEGER, json TEXT, PRIMARY KEY (run_id, decision_id));
CREATE TABLE orders     (run_id TEXT, order_id INTEGER, plan_id INTEGER, symbol_id INTEGER, status TEXT, created_ms INTEGER, updated_ms INTEGER, json TEXT, PRIMARY KEY (run_id, order_id));
CREATE TABLE fills      (run_id TEXT, fill_id INTEGER, order_id INTEGER, symbol_id INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, fill_id));
CREATE TABLE ledger     (run_id TEXT, seq INTEGER, ts_ms INTEGER, kind TEXT, json TEXT, PRIMARY KEY (run_id, seq));
CREATE TABLE positions  (run_id TEXT, symbol_id INTEGER, json TEXT, PRIMARY KEY (run_id, symbol_id));           -- latest state; closed rows removed
CREATE TABLE trades     (run_id TEXT, trade_id INTEGER, symbol_id INTEGER, strategy TEXT, bucket TEXT, exit_ms INTEGER, net_micro INTEGER, r REAL, json TEXT, PRIMARY KEY (run_id, trade_id));
CREATE TABLE portfolio  (run_id TEXT, ts_ms INTEGER, equity_micro INTEGER, at_close INTEGER NOT NULL DEFAULT 0, json TEXT, PRIMARY KEY (run_id, ts_ms));   -- one row per 5 virtual minutes and at session close (at_close = 1)
CREATE TABLE screener   (run_id TEXT, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, ts_ms));                  -- one row per scan
CREATE TABLE inference  (run_id TEXT, symbol_id INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, symbol_id, ts_ms));
CREATE TABLE regimes    (run_id TEXT, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, ts_ms));
CREATE TABLE faults     (run_id TEXT, seq INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, seq));
CREATE TABLE resolutions(run_id TEXT, plan_id INTEGER, json TEXT, PRIMARY KEY (run_id, plan_id));
CREATE TABLE truth      (run_id TEXT, day TEXT, json TEXT, PRIMARY KEY (run_id, day));                         -- TruthSession, written by the shell, never read by the kernel
CREATE TABLE summaries  (run_id TEXT, day TEXT, json TEXT, PRIMARY KEY (run_id, day));
CREATE TABLE reports    (report_id TEXT PRIMARY KEY, kind TEXT, created_wall TEXT, config_hash TEXT, json TEXT);   -- backtest reports spanning runs
CREATE INDEX plans_run_status ON plans(run_id, status);
CREATE INDEX orders_run_status ON orders(run_id, status);
CREATE INDEX trades_run_exit ON trades(run_id, exit_ms);
```

Writes are batched per kernel step in one transaction. The batch also sets `runs.last_seq` and `clock_ms` and adds one to `sessions_done` per `SessionSummary`; events whose `seq` is not above `last_seq` are skipped. `IntentCreated` (carried by the order), `BucketChanged` and `KillSwitchChanged` (carried by the snapshot) are not stored. `BurnInDone` sets `runs.burn_in` under every retention. Shadow plans and their resolutions are stored like other plans (`plans.status` and the JSON carry `shadow`/`superseded` and `shadow_reason`). `at_close` marks the session-close portfolio row for `every=session` (added by WP-16). `artha-store` adds indexes for the plan trail and list filters; its `migrations/` folder is the executable form of this schema. Backtest runs write only `runs`, `trades`, `summaries`, a thinned `portfolio` (session close only) and the report unless `--keep-events` is set.

## 11. Where the remaining core types are specified

| Module in `artha-core` | Types | Specified in |
|---|---|---|
| `config::market` | `MarketConfig`, `Script`, `FutureSplice`, `MarketPreset` (`Standard`, `Hard`, `Null`; wire `standard`/`hard`/`null`; `drift_scale` 1, 0.35, 0) | [05 §12, §9, §4.1](05-mock-market.md), [11 §8](11-evaluation-and-backtest.md) |
| `config::app` | `ArthaConfig`, `ServerConfig`, `LogConfig` (the server process: `config/artha.toml`) | [02 §9](02-architecture.md), [Configuration](guides/configuration.md) |
| `truth` | `TruthSymbolDay`, `TruthSession` | [05 §10](05-mock-market.md) |
| `config::siddhi` | `SiddhiConfig` | [07 §9](07-siddhi-inference.md) |
| `config::screener` | `ScreenerConfig`, `ScoreWeights` | [06 §6](06-features-and-screener.md) |
| `config::strategies` | `StrategiesConfig`, `StrategyConfig` | [08 §6](08-strategies-and-plans.md) |
| `config::policy` | `Policy`, `BucketWindow` | [09 §6](09-portfolio-and-risk.md) |
| `cost` | `ExecConfig`, `estimate_round_trip`, `impact` | [10 §4, §5, §7](10-paper-execution.md) |
| `eval` | `GroupStats`, `EvalSummary`, `CalibrationReport`, `TruthReport`, `BacktestReport` and their parts (`Interval`, `AbstainCount`, `RiskCodeCount`, `ReliabilityBin`, `StrategyBrier`, `StatusCount`, `Confusion`, `TimedScore`, `PlansByDayType`, `FirstConfident`, `FirstConfidentAt`, `SeedResult`, `Spread`, `EquityBandPoint`, `GroupSet`) | [11 §6](11-evaluation-and-backtest.md) |
| `calendar` | `SessionBounds { pre_open, open, close, post_close, early_close: bool }`; `FixedClock` (a clock that always returns one instant, for tests and replays) | §2 |
| `market` | `Sector`, `BarFault` | §3 |

The case library's types are not in core: `CaseFile`, `RunSpec`, `ScheduledCommand`, `Expect`, `ExpectResult`, `CaseResult` and the catalogue (`members`, `Excuse`, `Completeness`) live in `artha_api::cases` and are specified in [11 §10](11-evaluation-and-backtest.md); the backtest methods' `Set`, `SweepSummary` and `SweepPoint` live in `artha_api::methods` and `artha_api::backtest`, and the comparison (`Comparison`, `ComparedMetric`, `SeedValue` in `artha_core::eval`, computed by `artha_eval::compare`) is specified in [11 §8.1](11-evaluation-and-backtest.md) (WP-46a).

## 12. Errors

```rust
pub enum CoreError {
    InvalidConfig(String), InvalidInput(String), NotFound(String),
    EnvironmentRefused, InvariantBroken(String), Store(String), Internal(String),
}
```

Library crates return `Result<_, CoreError>` or their own `thiserror` enum convertible into it. `anyhow` is used only in `bins/artha`. The API maps errors to the envelope in [04 §1](04-api.md).
