/**
 * PROVISIONAL wire types for the console (docs/03 contracts, docs/04 API).
 *
 * Hand-written from the specification until the back end publishes `web/openapi.json`; a later package replaces
 * these definitions with aliases of the generated schema (`lib/schema.d.ts`). Therefore all app code imports wire
 * types ONLY from this module, never from the generated file.
 *
 * Wire rules (docs/03 §1): snake_case fields; snake_case enum strings; data-carrying enums internally tagged with
 * `type`; times are strings (RFC 3339 UTC with milliseconds, trading days `YYYY-MM-DD`); money is a JSON number in
 * dollars; sequence identifiers are numbers; `RunId` is a string; missing is `null`.
 *
 * `// TODO(contract): docs/NN` marks a shape the specification leaves open (field names chosen here).
 */

// ─────────────────────────── §2 identifiers, time, money ───────────────────────────

export type SymbolId = number;
export type RunId = string;
export type PlanId = number;
export type DecisionId = number;
export type IntentId = number;
export type OrderId = number;
export type FillId = number;
export type TradeId = number;
export type EventSeq = number;
/** RFC 3339 UTC with milliseconds, e.g. `2025-01-02T14:30:00.000Z`. */
export type Ts = string;
/** `YYYY-MM-DD`, an America/New_York trading date. */
export type TradingDay = string;
/** Dollars as a JSON number (at most six decimals). */
export type Money = number;

export type Session = 'pre' | 'regular' | 'post' | 'closed';
export type Timeframe = '1m' | '5m' | '15m' | '1d';
export type BucketId =
  'premarket' | 'open' | 'late_morning' | 'midday' | 'observation' | 'afternoon' | 'power_hour' | 'overnight';
export type Environment = 'backtest' | 'paper' | 'live';

// ─────────────────────────── §3 market data ───────────────────────────

// TODO(contract): docs/05 — the eleven sector names are fixed by the market document.
export type Sector =
  | 'communication_services'
  | 'consumer_discretionary'
  | 'consumer_staples'
  | 'energy'
  | 'financials'
  | 'health_care'
  | 'industrials'
  | 'information_technology'
  | 'materials'
  | 'real_estate'
  | 'utilities';
export type Archetype = 'nano_cap' | 'micro_cap' | 'small_cap' | 'mid_cap' | 'large_cap' | 'index_etf';

export interface SymbolInfo {
  id: SymbolId;
  ticker: string;
  name: string;
  sector: Sector;
  archetype: Archetype;
  float_shares: number;
  shares_out: number;
  tick: number;
  is_benchmark: boolean;
}

export interface Universe {
  symbols: SymbolInfo[];
  benchmark: SymbolId;
}

export interface Bar {
  ts: Ts;
  o: number;
  h: number;
  l: number;
  c: number;
  v: number;
  vwap: number;
  n: number;
  session: Session;
}

export interface Quote {
  ts: Ts;
  bid: number;
  ask: number;
  bid_sz: number;
  ask_sz: number;
}

export type HaltCode = 'volatility' | 'news_pending';
export interface Halt {
  symbol: SymbolId;
  start: Ts;
  end: Ts | null;
  code: HaltCode;
}

export type CatalystKind =
  'earnings' | 'guidance' | 'regulatory' | 'contract' | 'offering' | 'promotion' | 'analyst' | 'other';
export interface CatalystItem {
  id: number;
  symbol: SymbolId;
  ts: Ts;
  kind: CatalystKind;
  headline: string;
  credibility: number;
  sentiment: number;
}

// ─────────────────────────── §4 features (docs/06 §3–4) ───────────────────────────

export interface IntradayFeatures {
  last: number | null;
  session_open: number | null;
  prev_close: number | null;
  gap_pct: number | null;
  ret_open: number | null;
  ret_5m: number | null;
  ret_15m: number | null;
  ret_30m: number | null;
  day_high: number | null;
  day_low: number | null;
  range_pos: number | null;
  hod_age_min: number | null;
  lod_age_min: number | null;
  premkt_high: number | null;
  premkt_low: number | null;
  premkt_volume: number | null;
  or_high: number | null;
  or_low: number | null;
  or_break: number | null;
  vwap: number | null;
  vwap_dist_atr: number | null;
  vwap_slope: number | null;
  above_vwap_frac: number | null;
  vwap_cross_count: number | null;
  atr_5m: number | null;
  rv_intraday: number | null;
  rv_pace: number | null;
  rvol_tod: number | null;
  dollar_volume: number | null;
  ema9_5m: number | null;
  ema20_5m: number | null;
  ema_trend: number | null;
  rsi_5m: number | null;
  adx_5m: number | null;
  macd_hist_5m: number | null;
  efficiency_30m: number | null;
  higher_lows: number | null;
  lower_highs: number | null;
  last_pivot_high: number | null;
  last_pivot_low: number | null;
  pullback_depth: number | null;
  high_30m: number | null;
  low_30m: number | null;
  range_30m_atr: number | null;
  spread_bps: number | null;
  minute_of_session: number | null;
  frac_session: number | null;
}

export interface DailyFeatures {
  close: number | null;
  prev_close: number | null;
  ret_1d: number | null;
  ret_5d: number | null;
  ret_20d: number | null;
  atr14: number | null;
  atr_pct: number | null;
  hv20_cc: number | null;
  hv20_yz: number | null;
  ewma_vol: number | null;
  rv_d1: number | null;
  rv_w: number | null;
  rv_m: number | null;
  sma20: number | null;
  sma50: number | null;
  ema20: number | null;
  sma20_slope: number | null;
  adx14: number | null;
  rsi14: number | null;
  bb_pctb: number | null;
  bb_width: number | null;
  bb_width_pctile: number | null;
  squeeze_on: boolean | null;
  squeeze_days: number | null;
  donchian_high20: number | null;
  donchian_low20: number | null;
  dist_high20: number | null;
  nr7: boolean | null;
  range10_pct: number | null;
  up_streak: number | null;
  down_streak: number | null;
  adv20: number | null;
  dollar_adv20: number | null;
  rs20: number | null;
  beta60: number | null;
  ret_z: number | null;
  float_rotation_5d: number | null;
  sessions: number;
}

export interface DataQuality {
  stale: boolean;
  bars_missing_today: number;
  warm: boolean;
  halted: boolean;
  last_bar: Ts;
}

export interface FeatureSet {
  symbol: SymbolId;
  as_of: Ts;
  schema: number;
  intraday: IntradayFeatures;
  daily: DailyFeatures;
  quality: DataQuality;
}

// ─────────────────────────── §5 screener and inference ───────────────────────────

export interface Evidence {
  key: string;
  value: number | null;
  norm: number | null;
  weight: number;
  missing: boolean;
  note: string | null;
}

export type Tag =
  'gap_up' | 'gap_down' | 'high_rvol' | 'squeeze' | 'trend_day' | 'near_high' | 'catalyst' | 'illiquid' | 'pump_risk';

export type RejectCode =
  | 'price_below_min'
  | 'price_above_max'
  | 'dollar_volume_low'
  | 'atr_pct_low'
  | 'atr_pct_high'
  | 'spread_wide'
  | 'not_warm'
  | 'stale_data'
  | 'halted'
  | 'pump_risk'
  | 'benchmark'
  | 'excluded';

export interface PumpRisk {
  score: number;
  confidence: number;
  evidence: Evidence[];
}

export interface ScreenerCandidate {
  symbol: SymbolId;
  as_of: Ts;
  eligible: boolean;
  rejections: RejectCode[];
  score: number;
  rank: number | null;
  tags: Tag[];
  components: Evidence[];
  pump_risk: PumpRisk | null;
}

/** docs/04 §5: a candidate flattened for the screener table. */
export interface ScreenerRow extends ScreenerCandidate {
  ticker: string;
  last: number | null;
  change_pct: number | null;
  gap_pct: number | null;
  rvol: number | null;
  atr_pct: number | null;
  dollar_volume: number | null;
  spread_bps: number | null;
  top_pattern: PatternKind | null;
  top_pattern_p: number | null;
  has_plan: boolean;
  has_position: boolean;
  /** Up to 40 closes, oldest first. */
  spark: number[];
}

export interface ScreenerSnapshot {
  as_of: Ts;
  candidates: ScreenerRow[];
}

export type RegimeState = 'bull' | 'chop' | 'bear' | 'stress';
export const REGIME_STATES: readonly RegimeState[] = ['bull', 'chop', 'bear', 'stress'];

export interface MarketRegime {
  as_of: Ts;
  /** Filtered probabilities in `REGIME_STATES` order; sums to 1. */
  probs: [number, number, number, number];
  state: RegimeState;
  model_version: number;
  warm: boolean;
}

export type IntradayPatternKind = 'spike_fade' | 'trend_up' | 'plunge_recover' | 'trend_down' | 'range';
export type MultidayPatternKind = 'rally' | 'selloff' | 'blow_off' | 'bottom' | 'consolidation' | 'neutral';
export type PatternKind = IntradayPatternKind | MultidayPatternKind;

export type CalibrationStatus = 'uncalibrated' | 'shrunk' | 'calibrated';

export interface Prob {
  p: number;
  raw: number;
  lo: number;
  hi: number;
  status: CalibrationStatus;
  n: number;
}

export interface PatternHypothesis {
  kind: PatternKind;
  prob: Prob;
  evidence: Evidence[];
}

export type VolMethod = 'ewma' | 'har' | 'blend';
export interface VolForecast {
  sigma_day: number;
  sigma_rem: number;
  sigma_min: number;
  ewma: number | null;
  har: number | null;
  method: VolMethod;
}

export type AbstainCode =
  | 'not_warm'
  | 'stale_data'
  | 'low_confidence'
  | 'halted'
  | 'no_setup'
  | 'negative_edge'
  | 'outside_bucket'
  | 'regime_blocked'
  | 'costs_exceed_edge';

export interface InferenceResult {
  symbol: SymbolId;
  as_of: Ts;
  regime: MarketRegime;
  intraday: PatternHypothesis[];
  multiday: PatternHypothesis[];
  vol: VolForecast;
  abstain: AbstainCode | null;
  model_version: number;
}

/** Carried from inference to strategies and to the outcome estimate (docs/07 §4.3). */
export interface TemplateFit {
  kind: PatternKind;
  amplitude: number;
  peak_tau: number | null;
  width: number | null;
  retrace: number | null;
  llr: number;
}

export interface DayTypePosterior {
  as_of: Ts;
  /** SpikeFade, TrendUp, PlungeRecover, TrendDown, Range. */
  probs: [Prob, Prob, Prob, Prob, Prob];
  best: TemplateFit[];
  /** Posterior-mean drift per remaining 5-minute step, in units of sigma_day. */
  drift_path: number[];
  temperature: number;
}

export type OutcomeMethod = 'analytic' | 'monte_carlo';
export interface OutcomeEstimate {
  horizon_min: number;
  p_target: Prob;
  p_stop: number;
  p_timeout: number;
  exp_r_gross: number;
  exp_r_net: number;
  exp_r_net_lo: number;
  /** 5, 25, 50, 75, 95 %. */
  r_quantiles: [number, number, number, number, number];
  mae_r_q50: number;
  mae_r_q95: number;
  method: OutcomeMethod;
  n_paths: number;
  drift_used: number;
  sigma_used: number;
}

// ─────────────────────────── §6 plans, allocation, risk ───────────────────────────

export type Side = 'long' | 'short';
export interface StrategyRef {
  id: string;
  version: number;
}

export type EntrySpec =
  { type: 'market' } | { type: 'limit'; px: number } | { type: 'stop_limit'; trigger: number; limit: number };

export interface Target {
  px: number;
  frac: number;
}

export type PlanStatus =
  'proposed' | 'sized' | 'approved' | 'rejected' | 'working' | 'open' | 'closed' | 'expired' | 'cancelled';

export interface TradePlan {
  id: PlanId;
  symbol: SymbolId;
  created: Ts;
  strategy: StrategyRef;
  bucket: BucketId;
  side: Side;
  thesis: PatternKind;
  entry: EntrySpec;
  ref_px: number;
  stop_px: number;
  targets: Target[];
  expiry: Ts;
  time_stop: Ts;
  r_per_share: number;
  est_cost_per_share: number;
  outcome: OutcomeEstimate;
  invalidation: string[];
  evidence: Evidence[];
  status: PlanStatus;
}

export interface Abstention {
  symbol: SymbolId;
  as_of: Ts;
  strategy: StrategyRef;
  code: AbstainCode;
  detail: Evidence[];
}

export type SizingBound = 'risk' | 'cash' | 'position_cap' | 'liquidity' | 'bucket' | 'kelly' | 'zero';

export interface AllocationDecision {
  plan: PlanId;
  as_of: Ts;
  rank: number;
  utility: number;
  qty: number;
  notional: Money;
  risk: Money;
  binding: SizingBound;
  qty_by_risk: number;
  qty_by_cash: number;
  qty_by_position_cap: number;
  qty_by_liquidity: number;
  qty_by_bucket: number;
  kelly_scale: number;
}

export type RiskCode =
  | 'environment_refused'
  | 'kill_switch'
  | 'daily_loss_limit'
  | 'drawdown_limit'
  | 'stale_data'
  | 'halted'
  | 'outside_session'
  | 'bucket_closed'
  | 'side_not_allowed'
  | 'price_below_min'
  | 'pump_risk'
  | 'event_restricted'
  | 'zero_quantity'
  | 'invalid_stop'
  | 'insufficient_cash'
  | 'bucket_envelope'
  | 'position_cap'
  | 'symbol_concentration'
  | 'sector_cap'
  | 'gross_exposure'
  | 'max_open_positions'
  | 'open_risk'
  | 'liquidity_cap'
  | 'spread_wide'
  | 'order_rate'
  | 'duplicate_intent'
  | 'overnight_not_allowed';

export interface RiskCheck {
  code: RiskCode;
  passed: boolean;
  value: number;
  limit: number;
}

export type RiskSubject =
  { type: 'plan'; plan: PlanId } | { type: 'manual'; symbol: SymbolId } | { type: 'exit'; symbol: SymbolId };

export interface RiskDecision {
  id: DecisionId;
  subject: RiskSubject;
  as_of: Ts;
  approved: boolean;
  checks: RiskCheck[];
  policy_version: number;
}

// ─────────────────────────── §7 orders, fills, ledger, positions, trades ───────────────────────────

export type OrderSide = 'buy' | 'sell';
export type OrderKind =
  | { type: 'market' }
  | { type: 'limit'; px: number }
  | { type: 'stop'; px: number }
  | { type: 'stop_limit'; stop: number; limit: number };
export type Tif = 'day' | 'ioc';
export type OrderRole = 'entry' | 'stop_loss' | 'take_profit' | 'exit';

export interface OrderIntent {
  id: IntentId;
  key: string;
  plan: PlanId | null;
  decision: DecisionId;
  symbol: SymbolId;
  side: OrderSide;
  qty: number;
  kind: OrderKind;
  tif: Tif;
  role: OrderRole;
  parent: IntentId | null;
  oco: number | null;
  env: Environment;
  created: Ts;
}

export type OrderStatus = 'held' | 'new' | 'partially_filled' | 'filled' | 'cancelled' | 'rejected' | 'expired';

export interface Order {
  id: OrderId;
  intent: OrderIntent;
  status: OrderStatus;
  filled_qty: number;
  avg_px: number;
  created: Ts;
  updated: Ts;
  reason: string | null;
}

export interface Fill {
  id: FillId;
  order: OrderId;
  symbol: SymbolId;
  side: OrderSide;
  qty: number;
  px: number;
  fees: Money;
  ts: Ts;
  ref_px: number;
  slippage_bps: number;
}

export interface CashState {
  settled: Money;
  unsettled: Money;
  reserved: Money;
}

export type LedgerKind = 'deposit' | 'buy' | 'sell' | 'fee' | 'reserve' | 'release' | 'settle';

export interface LedgerEntry {
  seq: number;
  ts: Ts;
  kind: LedgerKind;
  symbol: SymbolId | null;
  fill: FillId | null;
  order: OrderId | null;
  d_settled: Money;
  d_unsettled: Money;
  d_reserved: Money;
  after: CashState;
  settles_on: TradingDay | null;
}

export interface Position {
  symbol: SymbolId;
  qty: number;
  avg_px: number;
  cost: Money;
  opened: Ts;
  plan: PlanId | null;
  bucket: BucketId;
  stop_px: number | null;
  last_px: number;
  unrealized: Money;
  realized: Money;
  mfe_px: number;
  mae_px: number;
}

export interface BucketState {
  id: BucketId;
  enabled: boolean;
  weight: number;
  envelope: Money;
  used: Money;
  reserved: Money;
  open_risk: Money;
  realized_day: Money;
}

export type KillState = { type: 'armed' } | { type: 'engaged'; reason: string; at: Ts };

export interface PortfolioSnapshot {
  as_of: Ts;
  cash: CashState;
  equity: Money;
  gross_exposure: Money;
  day_pnl: Money;
  realized_day: Money;
  unrealized: Money;
  peak_equity: Money;
  drawdown: number;
  open_positions: number;
  open_risk: Money;
  buckets: BucketState[];
  kill: KillState;
}

export type ExitReason =
  'target' | 'stop' | 'time_stop' | 'bucket_end' | 'session_end' | 'invalidated' | 'manual' | 'kill';

export interface Trade {
  id: TradeId;
  plan: PlanId | null;
  symbol: SymbolId;
  strategy: StrategyRef | null;
  bucket: BucketId;
  thesis: PatternKind | null;
  regime: RegimeState;
  entry_ts: Ts;
  exit_ts: Ts;
  qty: number;
  entry_px: number;
  exit_px: number;
  gross: Money;
  fees: Money;
  net: Money;
  r: number;
  mae_r: number;
  mfe_r: number;
  slip_entry_bps: number;
  slip_exit_bps: number;
  exit_reason: ExitReason;
  p_target: number | null;
  hit_target: boolean;
  hold_min: number;
}

/** Shadow resolution of every proposed plan (docs/10 §6). */
export type ShadowOutcome = 'not_entered' | 'target' | 'stop' | 'timeout';
export interface PlanResolution {
  plan: PlanId;
  resolved: Ts;
  outcome: ShadowOutcome;
  r: number;
  mae_r: number;
  mfe_r: number;
  entered: Ts | null;
}

// ─────────────────────────── configuration (docs/05 §12, 07 §9, 08 §6, 09 §6, 10 §7) ───────────────────────────

/** ET wall time as `[hour, minute]` (a Rust `(u8, u8)` tuple). */
export type WallTime = [number, number];

export interface BucketWindow {
  id: BucketId;
  start: WallTime;
  end: WallTime;
  weight_num: number;
  weight_den: number;
  enabled: boolean;
  /** False for Observation. */
  entries: boolean;
  /** Minutes before `end` after which no entry is created (PowerHour: 20). */
  entry_cutoff_min: number;
}

export interface ExecConfig {
  version: number;
  max_participation: number;
  impact_coeff: number;
  stop_slippage_bps: number;
  commission_per_share: number;
  sec_fee_per_million: number;
  taf_per_share: number;
  taf_cap: number;
  same_bar_stop: boolean;
}

export interface Policy {
  version: number;
  illustrative_buckets: boolean;
  buckets: BucketWindow[];
  flat_by: WallTime;
  allow_short: boolean;
  allow_overnight: boolean;
  allow_premarket: boolean;
  min_price: number;
  risk_per_trade: number;
  kelly_fraction: number;
  max_position_frac: number;
  max_symbol_frac: number;
  max_sector_frac: number;
  max_gross_frac: number;
  max_open_positions: number;
  max_open_risk: number;
  max_daily_loss: number;
  max_drawdown: number;
  flatten_on_kill: boolean;
  max_adv_frac: number;
  max_participation: number;
  fill_minutes: number;
  min_notional: number;
  market_buffer: number;
  max_spread_bps: number;
  max_data_age_s: number;
  min_stop_ticks: number;
  max_orders_per_min: number;
  pump_block: number;
  restricted_catalysts: CatalystKind[];
  exec: ExecConfig;
}

// TODO(contract): docs/05 §9 — the wire shape of `Script` (an internally tagged enum) is inferred from the table.
export type Script =
  | { type: 'regime_tour' }
  | { type: 'day_type_gallery' }
  | { type: 'force'; symbol: SymbolId; day_offset: number; episode: PatternKind | null; day_type: PatternKind | null }
  | { type: 'pump_classic'; symbol: SymbolId }
  | { type: 'data_faults'; rate: number }
  | { type: 'stress_gap'; day_offset: number };

export interface FutureSplice {
  day: TradingDay;
  minute: number;
  seed: number;
}

export interface MarketConfig {
  version: number;
  universe_size: number;
  warmup_days: number;
  regime_history_days: number;
  intraday_history_days: number;
  premarket: boolean;
  regime_speed: number;
  initial_regime: RegimeState | null;
  catalyst_rate: number;
  halts: boolean;
  scripts: Script[];
  future_splice: FutureSplice | null;
}

export interface SiddhiConfig {
  version: number;
  ewma_lambda: number;
  har_weight: number;
  har_refit_every: number;
  pace_tau0: number;
  regime_refit_every: number;
  regime_window: number;
  regime_sticky_alpha: number;
  regime_stress_vol: number;
  regime_drift_band: number;
  day_noise: number;
  day_temperature: number;
  day_prior_sessions: number;
  outcome_method: OutcomeMethod;
  outcome_pairs: number;
  outcome_t_dof: number;
  drift_shrink: number;
  drift_cap: number;
  cal_min_cases: number;
  cal_full_cases: number;
  cal_shrink_k: number;
  cal_block_min: number;
}

export interface StrategyConfig {
  id: string;
  enabled: boolean;
  breakeven_at_r: number | null;
  /** Thresholds of docs/08 §4 by name, e.g. `min_p_trend_up`. */
  params: Record<string, number>;
}

export interface StrategiesConfig {
  version: number;
  min_rr: number;
  min_edge_r: number;
  max_plans_per_scan: number;
  cooldown_after_stop_min: number;
  stress_block: number;
  strategies: StrategyConfig[];
}

// ─────────────────────────── §9 run ───────────────────────────

export type RunMode = 'paper' | 'backtest';
export type RunStatus = 'created' | 'running' | 'paused' | 'completed' | 'halted' | 'interrupted' | 'failed';

export interface RunConfig {
  id: RunId;
  mode: RunMode;
  env: Environment;
  seed: number;
  market: MarketConfig;
  policy: Policy;
  strategies: StrategiesConfig;
  siddhi: SiddhiConfig;
  start_day: TradingDay;
  sessions: number;
  starting_cash: Money;
  config_hash: string;
  label: string | null;
}

export interface RunInfo {
  config: RunConfig;
  status: RunStatus;
  created_wall: string;
  clock: Ts | null;
  sessions_done: number;
  last_seq: number;
}

// ─────────────────────────── truth (docs/05 §10) ───────────────────────────

/** A drift-profile knot `(τ, m)`. */
export type Knot = [number, number];

export interface TruthSymbolDay {
  symbol: SymbolId;
  day: TradingDay;
  episode: PatternKind;
  episode_day: number;
  episode_len: number;
  day_type: PatternKind;
  knots: Knot[];
  sigma_day: number;
  gap: number;
  catalyst: number | null;
  hod_min: number;
  lod_min: number;
  halts: number;
}

export interface TruthSession {
  day: TradingDay;
  regime: RegimeState;
  factor_day_type: PatternKind;
  symbols: TruthSymbolDay[];
}

// ─────────────────────────── evaluation (docs/11 §6) ───────────────────────────
// Rust tuples in docs/11 §6 become small named structs on the wire; the field names of those structs below are
// provisional and each carries TODO(contract).

export interface Interval {
  lo: number;
  hi: number;
}

export interface GroupStats {
  /** `all`, or the group's value. */
  key: string;
  trades: number;
  wins: number;
  net: Money;
  gross: Money;
  fees: Money;
  win_rate: number | null;
  expectancy_r: number | null;
  expectancy_ci: Interval | null;
  avg_win_r: number | null;
  avg_loss_r: number | null;
  payoff: number | null;
  profit_factor: number | null;
  tail_r: number | null;
  median_hold_min: number | null;
  slip_entry_bps: number | null;
  slip_exit_bps: number | null;
  target_rate: number | null;
  mean_p_target: number | null;
}

// TODO(contract): docs/11 §6 — tuple `(AbstainCode, u32)` as a named struct.
export interface AbstentionCount {
  code: AbstainCode;
  count: number;
}
// TODO(contract): docs/11 §6 — tuple `(RiskCode, u32)` as a named struct.
export interface RejectionCount {
  code: RiskCode;
  count: number;
}

export interface EvalSummary {
  as_of: Ts;
  synthetic: boolean;
  sessions: number;
  start_equity: Money;
  equity: Money;
  net_return: number;
  overall: GroupStats;
  max_drawdown: number;
  max_drawdown_intraday: number;
  sharpe: number | null;
  sortino: number | null;
  psr: number | null;
  sharpe_note: string;
  exposure: number;
  turnover: number;
  fill_rate: number | null;
  cost_share: number | null;
  plans_proposed: number;
  plans_funded: number;
  plans_entered: number;
  abstentions: AbstentionCount[];
  rejections: RejectionCount[];
}

export interface ReliabilityBin {
  lo: number;
  hi: number;
  n: number;
  mean_stated: number;
  observed: number;
  ci: Interval;
}

// TODO(contract): docs/11 §6 — tuple `(String, u32, f64, f64)` as a named struct.
export interface StrategyCalibration {
  id: string;
  n: number;
  brier: number;
  brier_baseline: number;
}
// TODO(contract): docs/11 §6 — tuple `(CalibrationStatus, u32)` as a named struct.
export interface StatusCount {
  status: CalibrationStatus;
  count: number;
}

export interface CalibrationReport {
  n: number;
  base_rate: number;
  brier: number;
  brier_baseline: number;
  brier_skill: number;
  log_loss: number;
  log_loss_baseline: number;
  ece: number;
  bins: ReliabilityBin[];
  by_strategy: StrategyCalibration[];
  status_counts: StatusCount[];
}

/** Rows are truth, columns are the labeller's call. */
export interface Confusion {
  labels: PatternKind[];
  counts: number[][];
}

export interface TimedScore {
  at: string;
  n: number;
  log_loss: number;
  log_loss_uniform: number;
  log_loss_freq: number;
  top1: number;
}

// TODO(contract): docs/11 §6 — tuple `(String, PatternKind, u32, u32, Option<f64>, Option<f64>)` as a named struct.
export interface PlansByTrueDayType {
  strategy: string;
  true_type: PatternKind;
  plans: number;
  entered: number;
  target_rate: number | null;
  mean_r: number | null;
}

export interface TruthReport {
  sessions: number;
  regime_accuracy: number;
  regime_log_loss: number;
  regime_log_loss_uniform: number;
  regime_persistence_accuracy: number;
  regime_mean_delay: number | null;
  labeller: Confusion;
  labeller_accuracy: number;
  day_type: TimedScore[];
  episode_top1: number;
  episode_log_loss: number;
  episode_log_loss_freq: number;
  vol_corr: number;
  vol_ratio: number;
  vol_mape: number;
  plans_by_true_day_type: PlansByTrueDayType[];
}

export interface SeedResult {
  seed: number;
  run_id: RunId;
  summary: EvalSummary;
  output_hash: string;
}

export interface Spread {
  median: number;
  p05: number;
  p95: number;
}

// TODO(contract): docs/11 §6 — tuple `(String, Vec<GroupStats>)` as a named struct.
export interface GroupSet {
  by: string;
  groups: GroupStats[];
}

export type BacktestStatus = 'running' | 'completed' | 'failed';

export interface BacktestReport {
  report_id: string;
  label: string | null;
  config_hash: string;
  synthetic: boolean;
  market_model_version: number;
  status: BacktestStatus;
  seeds: SeedResult[];
  net_return: Spread;
  expectancy_r: Spread;
  sharpe: Spread;
  max_drawdown: Spread;
  positive_share: number;
  pooled: EvalSummary;
  groups: GroupSet[];
  calibration: CalibrationReport;
  truth: TruthReport;
  trials: number;
  dsr: number | null;
  notice: string;
}

// ─────────────────────────── API envelope and errors (docs/04 §1) ───────────────────────────

export interface Meta {
  run_id: RunId | null;
  mode: RunMode;
  clock: Ts | null;
  as_of: Ts;
  synthetic: true;
  next_cursor: string | null;
}

export interface Envelope<T> {
  data: T;
  meta: Meta;
}

export type ApiErrorCode = 'bad_request' | 'not_found' | 'conflict' | 'unprocessable' | 'refused' | 'internal';

export interface ApiErrorBody {
  error: { code: ApiErrorCode; message: string; request_id: string; details?: unknown };
}

/** `202` response to every command. */
export interface CommandAck {
  accepted: true;
  applies_after: Ts;
}

// ─────────────────────────── REST payloads (docs/04 §2–8) ───────────────────────────

export interface Health {
  ok: boolean;
  version: string;
}
// TODO(contract): docs/04 §2 — fields beyond the description are provisional.
export interface MetaInfo {
  version: string;
  feature_schema: number;
  active_run: { run_id: RunId; status: RunStatus; mode: RunMode } | null;
  universe_size: number;
  calendar: { first_day: TradingDay; last_day: TradingDay };
}
// TODO(contract): docs/04 §2
export interface Metrics {
  step_ms_p50: number;
  step_ms_p99: number;
  queue_depth: number;
  clients: number;
}
export interface ConfigDefaults {
  market: MarketConfig;
  policy: Policy;
  strategies: StrategiesConfig;
  siddhi: SiddhiConfig;
}

export interface CreateRunBody {
  mode: RunMode;
  seed: number;
  sessions: number;
  label?: string;
  starting_cash: Money;
  market?: Partial<MarketConfig>;
  policy?: Partial<Policy>;
  strategies?: Partial<StrategiesConfig>;
  siddhi?: Partial<SiddhiConfig>;
}

export type ClockAction = 'play' | 'pause' | 'step' | 'stop';
export type ClockStep = 'minute' | 'scan' | 'bucket' | 'session';
/** Virtual seconds per wall second; 0 = unpaced. */
export type ClockSpeed = 0 | 1 | 10 | 60 | 300 | 600;
export const CLOCK_SPEEDS: readonly ClockSpeed[] = [1, 10, 60, 300, 600];

export interface ClockCommand {
  action: ClockAction;
  speed?: ClockSpeed;
  step?: ClockStep;
}

export interface ClockState {
  now: Ts;
  speed: ClockSpeed;
  paused: boolean;
  day: TradingDay;
  session: Session;
  bucket: BucketId | null;
  minute_of_session: number | null;
  sessions_done: number;
  sessions: number;
}

/** What the `clock` channel carries: the fast-changing part of `ClockState` (the rest may be present). */
export type ClockTick = Pick<ClockState, 'now' | 'speed' | 'paused' | 'bucket' | 'minute_of_session'> &
  Partial<ClockState>;

// TODO(contract): docs/04 §4 — "profile, last price, day change, quality, current tags".
export interface SymbolDetail {
  info: SymbolInfo;
  last: number | null;
  change_pct: number | null;
  quality: DataQuality | null;
  tags: Tag[];
}

export type IndicatorName = 'vwap' | 'ema' | 'bands' | 'atr' | 'rsi' | 'volume';
/** Series aligned to bars; keys such as `vwap`, `ema9`, `ema20`, `bb_upper`, `rsi`. */
export interface IndicatorSeries {
  ts: Ts[];
  series: Record<string, (number | null)[]>;
}

export interface PlanTrailResponse {
  plan: TradePlan;
  allocation: AllocationDecision | null;
  decision: RiskDecision | null;
  orders: Order[];
  fills: Fill[];
  trade: Trade | null;
}

export interface StrategyInfo {
  id: string;
  version: number;
  enabled: boolean;
  parameters: Record<string, unknown>;
  counts: { plans: number; abstentions: number; trades: number };
}

export interface KillSwitchBody {
  engage: boolean;
  reason: string;
}
export interface StrategyToggleBody {
  enabled: boolean;
}

// TODO(contract): docs/04 §7 — "equity, cash, exposure and drawdown series".
export interface PortfolioPoint {
  ts: Ts;
  equity: Money;
  cash: Money;
  gross_exposure: Money;
  drawdown: number;
}

export interface ManualOrderBody {
  ticker: string;
  side: OrderSide;
  qty: number;
  kind: OrderKind;
  stop_px?: number | null;
}

export interface OrderDetail {
  order: Order;
  fills: Fill[];
}

export interface CreateBacktestBody {
  seeds: number[] | { from: number; count: number };
  sessions: number;
  label?: string;
  [override: string]: unknown;
}
export interface BacktestCreated {
  report_id: string;
}
// TODO(contract): docs/11
export interface BacktestListItem {
  report_id: string;
  label: string | null;
  status: BacktestReport['status'];
  created_wall: string;
  seeds: number;
  net_median: Money | null;
}

export type EvaluationGroupBy = 'strategy' | 'bucket' | 'regime' | 'thesis' | 'exit_reason' | 'day';

// ─────────────────────────── WebSocket frames (docs/04 §9) ───────────────────────────

export type IdsChannel = 'plans' | 'orders' | 'decisions' | 'trades';
export type BarsChannel = `bars.${Timeframe}:${string}`;
export type SymbolChannel = `symbol:${string}`;
export type DataChannel =
  'clock' | 'portfolio' | 'quotes' | 'screener' | 'regime' | 'alerts' | BarsChannel | SymbolChannel;
export type Channel = DataChannel | IdsChannel;

export type ClientFrame =
  { op: 'subscribe'; channels: Channel[] } | { op: 'unsubscribe'; channels: Channel[] } | { op: 'ping' };

/** One compact quote row: `[ticker, last, change_pct, rvol]`. */
export type QuoteRow = [string, number, number | null, number | null];
export interface QuotesDelta {
  t: Ts;
  rows: QuoteRow[];
}

// TODO(contract): docs/04 §9 — payload of the `symbol:{ticker}` channel.
export interface SymbolLive {
  features: FeatureSet | null;
  inference: InferenceResult | null;
}

// TODO(contract): docs/04 §9 — payload of the `alerts` channel.
export interface AlertData {
  kind: 'kill_switch' | 'data_fault' | 'run_status';
  message: string;
  at: Ts;
  kill?: KillState;
  status?: RunStatus;
}

export interface IdsData {
  ids: number[];
}

export type ServerFrame =
  | { ch: 'clock'; type: 'state'; seq: number; data: ClockTick }
  | { ch: 'portfolio'; type: 'snapshot'; seq: number; data: PortfolioSnapshot }
  | { ch: 'quotes'; type: 'delta'; seq: number; data: QuotesDelta }
  | { ch: 'screener'; type: 'snapshot'; seq: number; data: ScreenerSnapshot }
  | { ch: 'regime'; type: 'state'; seq: number; data: MarketRegime }
  | { ch: 'alerts'; type: 'alert'; seq: number; data: AlertData }
  | { ch: BarsChannel; type: 'bar'; seq: number; data: Bar }
  | { ch: SymbolChannel; type: 'state'; seq: number; data: SymbolLive }
  | { ch: IdsChannel; type: 'changed'; seq: number; data: IdsData }
  | { type: 'error'; data: { code: string; channel?: string } }
  // TODO(contract): docs/04 §9 — heartbeat and pong frame names.
  | { type: 'heartbeat' }
  | { type: 'pong' };

export type ChannelFrame = Extract<ServerFrame, { ch: string }>;
