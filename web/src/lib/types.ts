/**
 * Wire types for the console: aliases of the schema generated from the engine's contract (`web/openapi.json`,
 * `npm run contracts` writes `lib/schema.d.ts`). All app code imports wire types ONLY from this module, never from
 * the generated file, so a contract change is absorbed here and in the adapters (`lib/adapt/`).
 *
 * Two readings of the generated document (docs/plan/contract-changes.md, 2026-12-19, WP-40a):
 * - Responses: the engine serialises every field, with `null` for a missing value (no field is skipped), but the
 *   document marks `Option` and `#[serde(default)]` fields as not required. `Wire<T>` makes every field of a response
 *   type present, so `T | null` stays and `?:` goes. Request bodies keep the generated optional fields.
 * - Types the document does not describe (WebSocket frames, the envelope's generic form, tuples written as arrays)
 *   are defined below from docs/04 §9 and §11.
 *
 * Wire rules (docs/03 §1): snake_case fields; snake_case enum strings; data-carrying enums internally tagged with
 * `type`; times are strings (RFC 3339 UTC with milliseconds, trading days `YYYY-MM-DD`); money is a JSON number in
 * dollars; sequence identifiers are numbers; `RunId` is a string; missing is `null`.
 */
import type { components } from './schema';

type S = components['schemas'];

/** A response type as it arrives: every field present (generated optional fields made required), recursively. */
export type Wire<T> = T extends readonly (infer U)[]
  ? Wire<U>[]
  : T extends object
    ? { [K in keyof T]-?: Wire<Exclude<T[K], undefined>> }
    : T;

// ─────────────────────────── §2 identifiers, time, money ───────────────────────────

export type SymbolId = S['SymbolId'];
export type RunId = S['RunId'];
export type PlanId = S['PlanId'];
export type DecisionId = S['DecisionId'];
export type IntentId = S['IntentId'];
export type OrderId = S['OrderId'];
export type FillId = S['FillId'];
export type TradeId = S['TradeId'];
export type EventSeq = S['EventSeq'];
/** RFC 3339 UTC with milliseconds, e.g. `2025-01-02T14:30:00.000Z`. */
export type Ts = S['Ts'];
/** `YYYY-MM-DD`, an America/New_York trading date. */
export type TradingDay = S['TradingDay'];
/** Dollars as a JSON number (at most six decimals). */
export type Money = S['Money'];

export type Session = S['Session'];
/** Bar timeframe of `/bars` and `/indicators` (docs/04 §4). */
export type Timeframe = S['Timeframe'];
export type BucketId = S['BucketId'];
export type Environment = S['Environment'];

// ─────────────────────────── §3 market data ───────────────────────────

export type Sector = S['Sector'];
export type Archetype = S['Archetype'];
export type SymbolInfo = Wire<S['SymbolInfo']>;
export type Bar = Wire<S['Bar']>;
export type HaltCode = S['HaltCode'];
export type Halt = Wire<S['Halt']>;
export type CatalystKind = S['CatalystKind'];
export type CatalystItem = Wire<S['CatalystItem']>;

// ─────────────────────────── §4 features (docs/06 §3–4) ───────────────────────────

export type IntradayFeatures = Wire<S['IntradayFeatures']>;
export type DailyFeatures = Wire<S['DailyFeatures']>;
export type DataQuality = Wire<S['DataQuality']>;
export type FeatureSet = Wire<S['FeatureSet']>;

// ─────────────────────────── §5 screener and inference ───────────────────────────

export type Evidence = Wire<S['Evidence']>;
export type Tag = S['Tag'];
export type RejectCode = S['RejectCode'];
export type PumpRisk = Wire<S['PumpRisk']>;
export type ScreenerCandidate = Wire<S['ScreenerCandidate']>;
/** docs/04 §5: a candidate flattened for the screener table (the only wire record that carries a ticker). */
export type ScreenerRow = Wire<S['ScreenerRow']>;
/** `ScreenerRow.top_pattern`: the most probable intraday pattern with its full `Prob`. */
export type TopPattern = Wire<S['TopPattern']>;
export type ScreenerSnapshot = Wire<S['ScreenerSnapshot']>;

export type RegimeState = S['RegimeState'];
export const REGIME_STATES: readonly RegimeState[] = ['bull', 'chop', 'bear', 'stress'];
/** `probs` are the filtered probabilities in `REGIME_STATES` order; they sum to 1. */
export type MarketRegime = Wire<S['MarketRegime']>;

export type PatternKind = S['PatternKind'];
export type IntradayPatternKind = Extract<
  PatternKind,
  'spike_fade' | 'trend_up' | 'plunge_recover' | 'trend_down' | 'range'
>;
export type MultidayPatternKind = Exclude<PatternKind, IntradayPatternKind>;

export type CalibrationStatus = S['CalibrationStatus'];
export type Prob = Wire<S['Prob']>;
export type PatternHypothesis = Wire<S['PatternHypothesis']>;
export type VolMethod = S['VolMethod'];
export type VolForecast = Wire<S['VolForecast']>;
export type AbstainCode = S['AbstainCode'];
export type InferenceResult = Wire<S['InferenceResult']>;
export type OutcomeMethod = S['OutcomeMethod'];
/** `r_quantiles` are the 5, 25, 50, 75 and 95 % quantiles of R. */
export type OutcomeEstimate = Wire<S['OutcomeEstimate']>;

// ─────────────────────────── §6 plans, allocation, risk ───────────────────────────

export type Side = S['Side'];
export type StrategyRef = Wire<S['StrategyRef']>;
export type EntrySpec = Wire<S['EntrySpec']>;
export type Target = Wire<S['Target']>;
export type PlanStatus = S['PlanStatus'];
export type TradePlan = Wire<S['TradePlan']>;
/** A plan as `GET …/plans` lists it: the plan, its ticker and its latest allocation (`qty`/`binding` null when never sized). */
export type PlanItem = Wire<S['PlanItem']>;
export type Abstention = Wire<S['Abstention']>;
export type SizingBound = S['SizingBound'];
export type AllocationDecision = Wire<S['AllocationDecision']>;
export type RiskCode = S['RiskCode'];
export type RiskCheck = Wire<S['RiskCheck']>;
export type RiskSubject = Wire<S['RiskSubject']>;
export type RiskDecision = Wire<S['RiskDecision']>;

// ─────────────────────────── §7 orders, fills, ledger, positions, trades ───────────────────────────

export type OrderSide = S['OrderSide'];
export type OrderKind = Wire<S['OrderKind']>;
export type Tif = S['Tif'];
export type OrderRole = S['OrderRole'];
export type OrderIntent = Wire<S['OrderIntent']>;
export type OrderStatus = S['OrderStatus'];
/** An order list item: the intent carries symbol (numeric id), side, qty, kind, role, plan and tif. */
export type Order = Wire<S['Order']>;
/** An order with its ticker (list items and `GET /orders/{id}`). */
export type OrderItem = Wire<S['OrderItem']>;
export type Fill = Wire<S['Fill']>;
/** A fill with its ticker. */
export type FillItem = Wire<S['FillItem']>;
export type CashState = Wire<S['CashState']>;
export type LedgerKind = S['LedgerKind'];
export type LedgerEntry = Wire<S['LedgerEntry']>;
export type Position = Wire<S['Position']>;
/** An open position with its ticker. */
export type PositionItem = Wire<S['PositionItem']>;
/** Sale proceeds that settle on one trading day. */
export type SettlementDue = Wire<S['SettlementDue']>;
export type BucketState = Wire<S['BucketState']>;
export type KillState = Wire<S['KillState']>;
export type PortfolioSnapshot = Wire<S['PortfolioSnapshot']>;
export type ExitReason = S['ExitReason'];
export type Trade = Wire<S['Trade']>;
/** A closed trade with its ticker. */
export type TradeItem = Wire<S['TradeItem']>;
/** Shadow resolution of every proposed plan (docs/10 §6). */
export type ShadowOutcome = S['ShadowOutcome'];
export type PlanResolution = Wire<S['PlanResolution']>;

// ─────────────────────────── configuration (docs/05 §12, 07 §9, 08 §6, 09 §6, 10 §7) ───────────────────────────

/** ET wall time as `[hour, minute]` (a Rust `(u8, u8)` tuple; the document says only "array"). */
export type WallTime = [number, number];

export type BucketWindow = Omit<Wire<S['BucketWindow']>, 'start' | 'end'> & { start: WallTime; end: WallTime };
export type ExecConfig = Wire<S['ExecConfig']>;
export type Policy = Omit<Wire<S['Policy']>, 'buckets' | 'flat_by'> & { buckets: BucketWindow[]; flat_by: WallTime };
export type Script = Wire<S['Script']>;
export type FutureSplice = Wire<S['FutureSplice']>;
export type MarketConfig = Wire<S['MarketConfig']>;
export type SiddhiConfig = Wire<S['SiddhiConfig']>;
/** `params` holds the thresholds of docs/08 §4 by name, e.g. `min_p_trend_up`. */
export type StrategyConfig = Omit<Wire<S['StrategyConfig']>, 'params'> & { params: Record<string, number> };
export type StrategiesConfig = Omit<Wire<S['StrategiesConfig']>, 'strategies'> & { strategies: StrategyConfig[] };
export type ScreenerConfig = Wire<S['ScreenerConfig']>;

// ─────────────────────────── §9 run ───────────────────────────

export type RunMode = S['RunMode'];
export type RunStatus = S['RunStatus'];
export type RunConfig = Omit<Wire<S['RunConfig']>, 'policy' | 'strategies'> & {
  policy: Policy;
  strategies: StrategiesConfig;
};
export type RunInfo = Omit<Wire<S['RunInfo']>, 'config'> & { config: RunConfig };
/** What the burn-in sessions before the first reported session produced (`RunInfo.burn_in`, null until the first step). */
export type BurnInSummary = Wire<S['BurnInSummary']>;
export type StrategyCases = Wire<S['StrategyCases']>;
/** `GET /runs` item: the run with its headline result (`net_pnl`, `trades`; null before the first session close). */
export type RunListItem = RunInfo & { net_pnl: Money | null; trades: number | null };
/** A named configuration preset (`exercise`). */
export type Preset = S['Preset'];

// ─────────────────────────── truth (docs/05 §10) ───────────────────────────

/** A drift-profile knot `(τ, m)`. */
export type Knot = [number, number];
export type TruthSymbolDay = Omit<Wire<S['TruthSymbolDay']>, 'knots'> & { knots: Knot[] };

// ─────────────────────────── evaluation (docs/11 §6) ───────────────────────────

export type Interval = Wire<S['Interval']>;
/** `key` is `all` or the group's value. */
export type GroupStats = Wire<S['GroupStats']>;
export type AbstainCount = Wire<S['AbstainCount']>;
export type RiskCodeCount = Wire<S['RiskCodeCount']>;
export type EvalSummary = Wire<S['EvalSummary']>;
export type ReliabilityBin = Wire<S['ReliabilityBin']>;
export type StrategyBrier = Wire<S['StrategyBrier']>;
export type StatusCount = Wire<S['StatusCount']>;
export type CalibrationReport = Wire<S['CalibrationReport']>;
/** Rows are truth, columns are the labeller's call. */
export type Confusion = Wire<S['Confusion']>;
export type TimedScore = Wire<S['TimedScore']>;
export type PlansByDayType = Wire<S['PlansByDayType']>;
export type TruthReport = Wire<S['TruthReport']>;
export type SeedResult = Wire<S['SeedResult']>;
export type Spread = Wire<S['Spread']>;
export type GroupSet = Wire<S['GroupSet']>;
/** The document types `status` as a string; these are the values the engine writes. */
export type BacktestStatus = 'queued' | 'running' | 'completed' | 'failed';
export type BacktestReport = Omit<Wire<S['BacktestReport']>, 'status'> & { status: BacktestStatus };
/** One day of the across-seed equity band (5th, 50th and 95th percentile of equity). */
export type EquityBandPoint = Wire<S['EquityBandPoint']>;

// ─────────────────────────── backtest methods and the case library (docs/04 §8a, WP-46) ───────────────────────────

/** The market presets of docs/05 §12 (`null` switches every directional term of the generator off). */
export type MarketPreset = S['MarketPreset'];
/** One dotted configuration key and its default value (`GET /config/keys`). */
export type ConfigKey = Wire<S['ConfigKey']>;
/** A key and value of a sweep grid point. */
export type SetEntry = Wire<S['SetEntry']>;
export type SweepPoint = Wire<S['SweepPoint']>;
export type SweepSummary = Wire<S['SweepSummary']>;
/** One seed of a paired comparison: `diff = b − a` (paired only). */
export type SeedValue = Wire<S['SeedValue']>;
export type ComparedMetric = Wire<S['ComparedMetric']>;
export type Comparison = Wire<S['Comparison']>;
export type CaseLevel = S['Level'];
export type CaseListItem = Wire<S['CaseListItem']>;
/**
 * One expectation as written in the case file: `kind`, `note`, optional `run` and `count`, and field matchers (any
 * other key). The document types the matchers as an empty object, so they are read as a record here.
 */
export type CaseExpect = { kind: string; note: string; run?: string | null; count?: unknown } & Record<string, unknown>;
/** The parsed case file. `run` is the `[run]` overlay (the document's `RunSpec`). */
export type CaseFile = Omit<Wire<S['CaseFile']>, 'expect' | 'control'> & {
  expect: CaseExpect[];
  control: Record<string, unknown> | null;
};
export type CaseRunSpec = Wire<S['RunSpec']>;
/** One expectation's result; `expected` and `observed` hold the matched keys (observed: of the best row). */
export type ExpectResult = Omit<Wire<S['ExpectResult']>, 'expected'> & { expected: Record<string, unknown> };
export type CaseResult = Omit<Wire<S['CaseResult']>, 'expectations'> & { expectations: ExpectResult[] };
/**
 * `GET /cases/{id}` as the document types it (matchers as `Record<string, never>`); `lib/adapt/cases.ts` reads it as
 * `CaseDetail`.
 */
export type CaseDetailWire = Wire<S['CaseDetail']>;
export type CaseDetail = Omit<Wire<S['CaseDetail']>, 'case' | 'expectations' | 'last'> & {
  case: CaseFile;
  expectations: CaseExpect[];
  last: CaseResult | null;
};
export type CaseRunBody = S['CaseRunBody'];
/** `POST /cases/{id}/run` as the document types it; read as `CaseRunResult` by `lib/adapt/cases.ts`. */
export type CaseRunResultWire = Wire<S['CaseRunResult']>;
export type CaseRunResult = Omit<Wire<S['CaseRunResult']>, 'result'> & { result: CaseResult | null };

// ─────────────────────────── API envelope and errors (docs/04 §1) ───────────────────────────

export type Meta = Wire<S['Meta']>;
export interface Envelope<T> {
  data: T;
  meta: Meta;
}
export type ApiErrorCode = S['ErrorCode'];
export type ApiErrorBody = Wire<S['ErrorBody']>;
/** `202` response to every command. */
export type CommandAck = Wire<S['CommandAck']>;
/** `202` response to `POST …/orders`: the ack plus the `client_ref` that the gate decision will carry. */
export type ManualOrderAck = Wire<S['ManualOrderAck']>;

// ─────────────────────────── REST payloads (docs/04 §2–8) ───────────────────────────

export type Health = Wire<S['Health']>;
export type MetaInfo = Wire<S['MetaInfo']>;
export type ActiveRunSummary = Wire<S['ActiveRunSummary']>;
export type Metrics = Wire<S['Metrics']>;
export type ConfigDefaults = Omit<Wire<S['ConfigDefaults']>, 'policy' | 'strategies'> & {
  policy: Policy;
  strategies: StrategiesConfig;
};

/** Config sections of a request body: partial, merged onto the defaults by the engine (the document says "object"). */
export interface ConfigSections {
  market?: Partial<MarketConfig> | null;
  policy?: Partial<Policy> | null;
  strategies?: Partial<StrategiesConfig> | null;
  siddhi?: Partial<SiddhiConfig> | null;
  screener?: Partial<ScreenerConfig> | null;
}
type SectionKeys = keyof ConfigSections;
/** `POST /runs`. */
export type CreateRunBody = Omit<S['CreateRunBody'], SectionKeys> & ConfigSections;
export type ClockAction = S['ClockAction'];
export type ClockStep = S['ClockStep'];
/** Virtual seconds per wall second; 0 = unpaced. */
export type ClockSpeed = 0 | 1 | 10 | 60 | 300 | 600;
export const CLOCK_SPEEDS: readonly ClockSpeed[] = [1, 10, 60, 300, 600];
export type ClockCommand = S['ClockCommand'];
export type ClockState = Wire<S['ClockState']>;
/** What the `clock` channel carries: the whole `GET /clock` body (docs/04 §9). */
export type ClockTick = ClockState;

export type SymbolDetail = Wire<S['SymbolDetail']>;
export type IndicatorName = 'vwap' | 'ema' | 'bands' | 'atr' | 'rsi' | 'volume' | 'rv_pace';
/** Series aligned to bars; keys such as `vwap`, `ema9`, `ema20`, `bb_upper`, `rsi`. */
export type IndicatorSeries = Wire<S['IndicatorSeriesBody']>;
/** `GET /plans/{id}`: the whole trail of one plan. */
export type PlanTrailResponse = Wire<S['PlanTrailBody']>;
export type StrategyInfo = Wire<S['StrategyInfo']>;
export type KillSwitchBody = S['KillSwitchBody'];
export type StrategyToggleBody = S['StrategyToggleBody'];
export type PortfolioPoint = Wire<S['PortfolioPoint']>;
export type ManualOrderBody = S['ManualOrderBody'];
/** `GET /orders/{id}`. */
export type OrderDetail = Wire<S['OrderDetailBody']>;
/** `POST /backtests`. */
export type CreateBacktestBody = Omit<S['CreateBacktestBody'], SectionKeys> & ConfigSections;
export type BacktestCreated = Wire<S['BacktestCreated']>;
export type BacktestListItem = Omit<Wire<S['BacktestListItem']>, 'status'> & { status: BacktestStatus };
export type Deleted = Wire<S['Deleted']>;
export type EvaluationGroupBy = S['GroupKey'];

// ─────────────────────────── WebSocket frames (docs/04 §9 and §11; not in the OpenAPI document) ───────────────────────────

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

/** Payload of the `symbol:{ticker}` channel. */
export type SymbolLive = Wire<S['SymbolLive']>;
/** Payload of an `alerts` frame. */
export type AlertData = Wire<S['AlertData']>;
/** What the `alerts` channel sends on subscribe. */
export interface AlertsSnapshot {
  status: RunStatus | null;
  kill: KillState | null;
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
  | { ch: 'alerts'; type: 'snapshot'; seq: number; data: AlertsSnapshot }
  | { ch: BarsChannel; type: 'bar'; seq: number; data: Bar }
  | { ch: BarsChannel; type: 'snapshot'; seq: number; data: { bars: Bar[] } }
  | { ch: SymbolChannel; type: 'state'; seq: number; data: SymbolLive }
  | { ch: IdsChannel; type: 'changed' | 'snapshot'; seq: number; data: IdsData }
  | { type: 'error'; data: { code: string; channel?: string } }
  | { type: 'heartbeat'; data: { t: string } }
  | { type: 'pong' };

export type ChannelFrame = Extract<ServerFrame, { ch: string }>;
