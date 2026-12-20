/**
 * REST client (docs/04). The call shape follows `openapi-fetch` (`api.GET(path, { params: { path, query } })` →
 * `{ data, error, response }`). `Paths` lists every endpoint the console calls with its wire types from
 * `lib/types.ts`; `ContractDrift` below checks each entry against the generated schema (`lib/schema.d.ts`), so a
 * contract change that a screen's type does not accept fails `tsc` here, at one place.
 */
import { QueryClient, type QueryKey } from '@tanstack/react-query';
import { useLocation } from 'react-router';
import { isCurrentRunRead, knowledge, NO_RUN_BODY, noteActive, noteMeta, noteNone, startsRun } from './active-run.ts';
import { runFromSearch } from './keys.ts';
import type { paths as GeneratedPaths } from './schema';
import type {
  Abstention,
  ApiErrorBody,
  BacktestCreated,
  BacktestListItem,
  BacktestReport,
  Bar,
  CalibrationReport,
  CaseDetailWire,
  CaseListItem,
  CaseRunBody,
  CaseRunResultWire,
  CatalystItem,
  ClockCommand,
  ClockState,
  CommandAck,
  Comparison,
  ConfigDefaults,
  ConfigKey,
  CreateBacktestBody,
  CreateRunBody,
  Deleted,
  Envelope,
  EvalSummary,
  FeatureSet,
  FillItem,
  GroupStats,
  Halt,
  Health,
  IndicatorSeries,
  InferenceResult,
  KillSwitchBody,
  LedgerEntry,
  ManualOrderAck,
  ManualOrderBody,
  MarketRegime,
  MetaInfo,
  Metrics,
  OrderDetail,
  OrderItem,
  PlanItem,
  PlanTrailResponse,
  Policy,
  PortfolioPoint,
  PortfolioSnapshot,
  PositionItem,
  RiskDecision,
  RunId,
  RunInfo,
  RunListItem,
  ScreenerSnapshot,
  StrategyInfo,
  StrategyToggleBody,
  SweepSummary,
  SymbolDetail,
  SymbolInfo,
  TradeItem,
  TruthReport,
  TruthSymbolDay,
  Ts,
  Wire,
} from './types.ts';

export const BASE = '/api/v1';

type Q = Record<string, string | number | boolean | null | undefined>;
interface Op<Res, Body = never, Query extends Q = Q> {
  res: Res;
  body: Body;
  query: Query;
}

/** Every endpoint of docs/04 §2–8: method → response data type (inside the envelope) and body. */
export interface Paths {
  '/health': { get: Op<Health> };
  '/meta': { get: Op<MetaInfo> };
  '/metrics': { get: Op<Metrics> };
  '/config/defaults': { get: Op<ConfigDefaults> };
  '/runs': { get: Op<RunListItem[]>; post: Op<RunInfo, CreateRunBody> };
  '/runs/{run_id}': { get: Op<RunInfo>; delete: Op<Deleted> };
  '/runs/{run_id}/clock': { get: Op<ClockState>; post: Op<CommandAck, ClockCommand> };
  '/runs/{run_id}/symbols': { get: Op<SymbolInfo[]> };
  '/runs/{run_id}/symbols/{ticker}': { get: Op<SymbolDetail> };
  '/runs/{run_id}/symbols/{ticker}/bars': { get: Op<Bar[]> };
  '/runs/{run_id}/symbols/{ticker}/indicators': { get: Op<IndicatorSeries> };
  '/runs/{run_id}/symbols/{ticker}/features': { get: Op<FeatureSet> };
  '/runs/{run_id}/symbols/{ticker}/catalysts': { get: Op<CatalystItem[]> };
  '/runs/{run_id}/halts': { get: Op<Halt[]> };
  '/runs/{run_id}/screener': { get: Op<ScreenerSnapshot> };
  '/runs/{run_id}/screener/history': { get: Op<Ts[]> };
  '/runs/{run_id}/regime': { get: Op<MarketRegime> };
  '/runs/{run_id}/regime/history': { get: Op<MarketRegime[]> };
  '/runs/{run_id}/symbols/{ticker}/inference': { get: Op<InferenceResult> };
  '/runs/{run_id}/symbols/{ticker}/inference/history': { get: Op<InferenceResult[]> };
  '/runs/{run_id}/plans': { get: Op<PlanItem[]> };
  '/runs/{run_id}/plans/{plan_id}': { get: Op<PlanTrailResponse> };
  '/runs/{run_id}/abstentions': { get: Op<Abstention[]> };
  '/runs/{run_id}/decisions': { get: Op<RiskDecision[]> };
  '/runs/{run_id}/policy': { get: Op<Policy> };
  '/runs/{run_id}/kill-switch': { post: Op<CommandAck, KillSwitchBody> };
  '/runs/{run_id}/strategies': { get: Op<StrategyInfo[]> };
  '/runs/{run_id}/strategies/{strategy_id}': { post: Op<CommandAck, StrategyToggleBody> };
  '/runs/{run_id}/portfolio': { get: Op<PortfolioSnapshot> };
  '/runs/{run_id}/portfolio/history': { get: Op<PortfolioPoint[]> };
  '/runs/{run_id}/positions': { get: Op<PositionItem[]> };
  '/runs/{run_id}/positions/{ticker}/close': { post: Op<CommandAck, Record<string, never>> };
  '/runs/{run_id}/ledger': { get: Op<LedgerEntry[]> };
  '/runs/{run_id}/orders': { get: Op<OrderItem[]>; post: Op<ManualOrderAck, ManualOrderBody> };
  '/runs/{run_id}/orders/{order_id}': { get: Op<OrderDetail> };
  '/runs/{run_id}/orders/{order_id}/cancel': { post: Op<CommandAck, Record<string, never>> };
  '/runs/{run_id}/fills': { get: Op<FillItem[]> };
  '/runs/{run_id}/trades': { get: Op<TradeItem[]> };
  '/runs/{run_id}/evaluation': { get: Op<EvalSummary> };
  '/runs/{run_id}/evaluation/groups': { get: Op<GroupStats[]> };
  '/runs/{run_id}/evaluation/calibration': { get: Op<CalibrationReport> };
  '/runs/{run_id}/truth/report': { get: Op<TruthReport> };
  '/runs/{run_id}/truth/symbols/{ticker}': { get: Op<TruthSymbolDay> };
  '/backtests': { get: Op<BacktestListItem[]>; post: Op<BacktestCreated, CreateBacktestBody> };
  '/backtests/{report_id}': { get: Op<BacktestReport>; delete: Op<Deleted> };
  '/backtests/compare': { get: Op<Comparison> };
  '/backtests/sweeps/{sweep_id}': { get: Op<SweepSummary> };
  '/config/keys': { get: Op<ConfigKey[]> };
  '/cases': { get: Op<CaseListItem[]> };
  '/cases/{case_id}': { get: Op<CaseDetailWire> };
  '/cases/{case_id}/run': { post: Op<CaseRunResultWire, CaseRunBody> };
}

type Method = 'get' | 'post' | 'delete';

// ─────────────────────────── contract drift check ───────────────────────────

type SuccessStatus = 200 | 201 | 202;
/** The `data` of the generated success response of one operation, as it arrives (`Wire`). */
type GeneratedData<P extends keyof Paths, M extends Method> = `/api/v1${P}` extends keyof GeneratedPaths
  ? GeneratedPaths[`/api/v1${P}`] extends Record<M, { responses: infer R }>
    ? R[keyof R & SuccessStatus] extends { content: { 'application/json': { data: infer D } } }
      ? Wire<D>
      : 'no JSON success response'
    : 'method missing from the contract'
  : 'path missing from the contract';
/**
 * Endpoints whose console type is not a reading of the generated response (should be `never`). The console's type
 * may be narrower (tuples the document writes as arrays, string enums it writes as strings) but must not name a
 * field or a type the contract does not have.
 */
export type ContractDrift = {
  [P in keyof Paths]: {
    [M in keyof Paths[P] & Method]: [OpOf<P, M> extends { res: infer T } ? T : never] extends [GeneratedData<P, M>]
      ? never
      : `${Uppercase<M>} ${P}`;
  }[keyof Paths[P] & Method];
}[keyof Paths];
/** Fails to compile while `ContractDrift` names an endpoint (hover it to see which). */
const contractInSync: [ContractDrift] extends [never] ? true : ContractDrift = true;
void contractInSync;
type PathsWith<M extends Method> = { [P in keyof Paths]: M extends keyof Paths[P] ? P : never }[keyof Paths];
type OpOf<P extends keyof Paths, M extends Method> = Paths[P] extends Record<M, infer O> ? O : never;
type PathParamNames<P extends string> = P extends `${string}{${infer N}}${infer Rest}`
  ? N | PathParamNames<Rest>
  : never;
type PathParams<P extends string> = [PathParamNames<P>] extends [never]
  ? { path?: undefined }
  : { path: Record<PathParamNames<P>, string | number> };

export type RequestOptions<P extends keyof Paths, M extends Method> = {
  params?: PathParams<P> & { query?: Q };
  signal?: AbortSignal;
} & (OpOf<P, M> extends Op<unknown, infer B> ? ([B] extends [never] ? { body?: undefined } : { body: B }) : never);

export type FetchResult<T> =
  | { data: Envelope<T>; error?: undefined; response: Response }
  | { data?: undefined; error: ApiErrorBody | null; response: Response };

/** An API failure: HTTP status plus the error body of docs/04 §1 (null when the body was not JSON). */
export class ApiError extends Error {
  readonly status: number;
  readonly body: ApiErrorBody | null;
  constructor(status: number, body: ApiErrorBody | null) {
    super(body?.error.message ?? `Request failed with status ${status}`);
    this.name = 'ApiError';
    this.status = status;
    this.body = body;
  }
  get code(): string {
    return this.body?.error.code ?? (this.status === 0 ? 'network' : 'internal');
  }
  /** The first 8 characters of the request id, or null. */
  get requestId(): string | null {
    return this.body?.error.request_id ? this.body.error.request_id.slice(0, 8) : null;
  }
  /** One line for an inline error: the message and the short request id. */
  errorText(): string {
    return this.requestId ? `${this.message} (request ${this.requestId})` : this.message;
  }
}

/** The plain-sentence text for any thrown value. */
export function errorText(e: unknown): string {
  if (e instanceof ApiError) return e.errorText();
  if (e instanceof Error) return e.message;
  return 'Something went wrong.';
}

/** Fills `{name}` segments; values are URI-encoded. */
export function buildPath(path: string, params?: Record<string, string | number>, query?: Q): string {
  const filled = path.replace(/\{(\w+)\}/g, (_, n: string) => {
    const v = params?.[n];
    if (v === undefined) throw new Error(`missing path parameter ${n} for ${path}`);
    return encodeURIComponent(String(v));
  });
  const qs = new URLSearchParams();
  for (const [k, v] of Object.entries(query ?? {})) if (v !== undefined && v !== null && v !== '') qs.set(k, String(v));
  const s = qs.toString();
  return `${BASE}${filled}${s ? `?${s}` : ''}`;
}

/** Development only: `?fixture=empty|error` on the page URL is forwarded so the fixture server can vary its data. */
function fixtureHeader(): Record<string, string> {
  if (typeof window === 'undefined') return {};
  const f = new URLSearchParams(window.location.search).get('fixture');
  return f ? { 'x-fixture': f } : {};
}

/** One `/meta` request shared by every run-scoped read that waits for it (see `lib/active-run.ts`). */
let metaInFlight: Promise<unknown> | null = null;

/**
 * Asks `/meta` once (shared) and records whether a run is active. A failure leaves the gate unknown, so the read is
 * sent and fails or succeeds on its own.
 */
function learnActiveRun(): Promise<unknown> {
  metaInFlight ??= send('GET', `${BASE}/meta`, undefined).finally(() => {
    metaInFlight = null;
  });
  return metaInFlight;
}

async function call<T>(method: string, url: string, body: unknown, signal?: AbortSignal): Promise<FetchResult<T>> {
  if (isCurrentRunRead(method, url, BASE)) {
    if (knowledge(Date.now()) === 'unknown') await learnActiveRun();
    if (knowledge(Date.now()) === 'none')
      return { error: NO_RUN_BODY, response: new Response(null, { status: 404, statusText: 'Not Found' }) };
  }
  const r = await send<T>(method, url, body, signal);
  const now = Date.now();
  if (url === `${BASE}/meta` && r.data) noteMeta((r.data.data as { active_run?: unknown }).active_run ?? null, now);
  else if (isCurrentRunRead(method, url, BASE)) {
    if (r.data) noteActive(now);
    else if (r.response.status === 404) noteNone(now);
  } else if (startsRun(method, url, BASE) && r.data) noteActive(now);
  return r;
}

async function send<T>(method: string, url: string, body: unknown, signal?: AbortSignal): Promise<FetchResult<T>> {
  let response: Response;
  try {
    response = await fetch(url, {
      method,
      signal,
      headers: {
        accept: 'application/json',
        ...(body !== undefined ? { 'content-type': 'application/json' } : {}),
        ...fixtureHeader(),
      },
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
  } catch (e) {
    if (e instanceof DOMException && e.name === 'AbortError') throw e;
    return { error: null, response: new Response(null, { status: 599, statusText: 'network' }) };
  }
  const json: unknown = await response.json().catch(() => null);
  if (!response.ok) return { error: (json as ApiErrorBody | null) ?? null, response };
  return { data: json as Envelope<T>, response };
}

function method<M extends Method>(m: M) {
  return <P extends PathsWith<M>>(path: P, opts?: RequestOptions<P, M>) => {
    const o = (opts ?? {}) as {
      params?: { path?: Record<string, string | number>; query?: Q };
      body?: unknown;
      signal?: AbortSignal;
    };
    type R = OpOf<P, M> extends { res: infer T } ? T : never;
    return call<R>(m.toUpperCase(), buildPath(path, o.params?.path, o.params?.query), o.body, o.signal);
  };
}

/** The typed client: `await api.GET('/runs/{run_id}/clock', { params: { path: { run_id } } })`. */
export const api = { GET: method('get'), POST: method('post'), DELETE: method('delete') };

/** The envelope's data, or throws `ApiError` (status 599 for a network failure). */
export function unwrap<T>(r: FetchResult<T>): T {
  if (r.data) return r.data.data;
  throw new ApiError(r.response.status === 599 ? 0 : r.response.status, r.error ?? null);
}

/** The whole envelope (data and meta), or throws `ApiError`. */
export function unwrapEnvelope<T>(r: FetchResult<T>): Envelope<T> {
  if (r.data) return r.data;
  throw new ApiError(r.response.status === 599 ? 0 : r.response.status, r.error ?? null);
}

/** Retry policy of docs/12 §1: never on 4xx, at most twice otherwise. */
export function shouldRetry(failureCount: number, error: unknown): boolean {
  if (error instanceof ApiError && error.status >= 400 && error.status < 500) return false;
  return failureCount < 2;
}

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: { staleTime: 10_000, retry: shouldRetry, refetchOnWindowFocus: false },
      mutations: { retry: false },
    },
  });
}

/** The run the current page reads (`?run=` or `current`). */
export function useRunId(): RunId {
  return runFromSearch(useLocation().search);
}

/** After a command: cancel in-flight reads of the affected keys, then invalidate them (no stale overwrite). */
export async function refreshAfterChange(qc: QueryClient, keys: QueryKey[]): Promise<void> {
  await Promise.all(keys.map((queryKey) => qc.cancelQueries({ queryKey })));
  await Promise.all(keys.map((queryKey) => qc.invalidateQueries({ queryKey })));
}
