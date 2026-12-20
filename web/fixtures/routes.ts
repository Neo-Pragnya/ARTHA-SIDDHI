/**
 * The REST surface of docs/04 §2–8 served from the fixture session. Pure: `route()` takes a request description and
 * returns status and JSON body, so it is tested without a server. Variants (header `x-fixture` or `?fixture=`):
 * `empty` — lists and scans empty; `norun` — no active run (404 on `current`); `error` — every call fails with 500;
 * `slow` is handled by the server (adds latency).
 */
import { etInstant, parseTs, toTs, tradingDayOf } from '../src/lib/time.ts';
import type {
  ApiErrorBody,
  ApiErrorCode,
  BacktestListItem,
  BacktestReport,
  Bar,
  CalibrationReport,
  ClockCommand,
  Envelope,
  EvalSummary,
  GroupStats,
  IndicatorSeries,
  KillSwitchBody,
  ManualOrderBody,
  MetaInfo,
  OrderDetail,
  PlanTrailResponse,
  PortfolioPoint,
  StrategyInfo,
  Timeframe,
  TruthReport,
  TruthSymbolDay,
} from '../src/lib/types.ts';
import { CONFIG_DEFAULTS, POLICY_DEFAULTS, STRATEGIES_DEFAULTS } from './builders.ts';
import { labRoute, SYNTHETIC_NOTICE_FIXTURE } from './lab.ts';
import { backtestReport, calibrationReport, evalSummary, groupStats, truthReport } from './reports.ts';
import { FIXTURE_RUN_ID, type FixtureSession } from './session.ts';
import { inferenceHistory, rsiSeries } from './symbol-depth.ts';

export type Variant = 'typical' | 'empty' | 'norun' | 'error' | 'slow';

export interface FixtureRequest {
  method: string;
  path: string;
  query: URLSearchParams;
  body: unknown;
  variant: Variant;
}

export interface FixtureResponse {
  status: number;
  body: unknown;
  /** Set when the request changed the session (the server pushes frames). */
  changed?: boolean;
}

let requestCounter = 0;
const STATUS: Record<ApiErrorCode, number> = {
  bad_request: 400,
  refused: 403,
  not_found: 404,
  conflict: 409,
  unprocessable: 422,
  internal: 500,
};

export function fail(code: ApiErrorCode, message: string): FixtureResponse {
  const id = `req_${(++requestCounter).toString(16).padStart(8, '0')}fixture`;
  const body: ApiErrorBody = { error: { code, message, request_id: id, details: null } };
  return { status: STATUS[code], body };
}

/** A page of a list with the whole filtered list's size, for `meta.total` (docs/04 §1). */
export class Paged<T> extends Array<T> {
  total = 0;
  static paged<T>(items: readonly T[], total: number): Paged<T> {
    const p = new Paged<T>();
    p.push(...items);
    p.total = total;
    return p;
  }
}

function ok<T>(s: FixtureSession, data: T, status = 200, changed = false): FixtureResponse {
  const total = data instanceof Paged ? data.total : Array.isArray(data) ? data.length : null;
  const env: Envelope<T> = {
    data,
    meta: {
      run_id: FIXTURE_RUN_ID,
      mode: 'paper',
      clock: toTs(s.market.now),
      as_of: toTs(s.market.now),
      synthetic: true,
      next_cursor: null,
      total,
    },
  };
  // A plain array, not the subclass, goes on the wire.
  if (data instanceof Paged) (env as { data: unknown }).data = [...data];
  return { status, body: env, changed };
}

const accepted = (s: FixtureSession, changed = true) =>
  ok(s, { accepted: true as const, applies_after: toTs(s.market.now) }, 202, changed);

/** Newest first, `?limit=` (default 50, at most 500) after `?offset=`, with the whole list's size. */
export function page<T>(xs: readonly T[], q: URLSearchParams, newestFirst = true): Paged<T> {
  const limit = Math.min(500, Math.max(1, Number(q.get('limit') ?? 50) || 50));
  const offset = Math.max(0, Number(q.get('offset') ?? 0) || 0);
  const ordered = newestFirst ? [...xs].reverse() : [...xs];
  return Paged.paged(ordered.slice(offset, offset + limit), xs.length);
}

type Handler = (s: FixtureSession, m: Record<string, string>, r: FixtureRequest) => FixtureResponse;

const routes: [string, string, Handler][] = [];
const on = (method: string, pattern: string, h: Handler) => routes.push([method, pattern, h]);

function match(pattern: string, path: string): Record<string, string> | null {
  const a = pattern.split('/');
  const b = path.split('/');
  if (a.length !== b.length) return null;
  const out: Record<string, string> = {};
  for (let i = 0; i < a.length; i++) {
    const seg = a[i]!;
    if (seg.startsWith('{')) out[seg.slice(1, -1)] = decodeURIComponent(b[i]!);
    else if (seg !== b[i]) return null;
  }
  return out;
}

const emptyish = (r: FixtureRequest) => r.variant === 'empty';

function symbolOr404(s: FixtureSession, ticker: string) {
  return s.market.byTicker(ticker.toUpperCase()) ?? null;
}

// ─────────────────────────── system ───────────────────────────

on('GET', '/health', (s) => ok(s, { ok: true, version: '0.1.0-fixtures' }));
on('GET', '/meta', (s, _m, r) =>
  ok<MetaInfo>(s, {
    version: '0.1.0-fixtures',
    feature_schema: 1,
    market_model_version: 1,
    exercise: false,
    notice: SYNTHETIC_NOTICE_FIXTURE,
    active_run:
      r.variant === 'norun'
        ? null
        : {
            run_id: FIXTURE_RUN_ID,
            status: s.runInfo().status,
            mode: 'paper' as const,
            clock: s.clock().now,
            sessions: s.clock().sessions,
            sessions_done: s.clock().sessions_done,
            truth_revealed: false,
          },
    universe_size: s.market.syms.length,
    calendar: { first_day: '2024-01-02', last_day: '2027-12-31' },
  }),
);
on('GET', '/metrics', (s) => ok(s, { step_ms_p50: 0.8, step_ms_p99: 3.1, queue_depth: 0, clients: 1 }));
on('GET', '/config/defaults', (s) => ok(s, CONFIG_DEFAULTS));

// ─────────────────────────── runs and clock ───────────────────────────

on('GET', '/runs', (s, _m, r) => ok(s, r.variant === 'norun' || emptyish(r) ? [] : [s.runInfo()]));
on('POST', '/runs', () => fail('conflict', 'A paper run is already active.'));
on('GET', '/runs/{run}', (s) => ok(s, s.runInfo()));
on('DELETE', '/runs/{run}', () => fail('conflict', 'The active run cannot be deleted.'));
on('GET', '/runs/{run}/clock', (s) => ok(s, s.clock()));
on('POST', '/runs/{run}/clock', (s, _m, r) => {
  const cmd = r.body as ClockCommand;
  if (!cmd || !['play', 'pause', 'step', 'stop'].includes(cmd.action))
    return fail('bad_request', 'Unknown clock action.');
  if (cmd.speed !== undefined && cmd.speed !== null && ![0, 1, 10, 60, 300, 600].includes(cmd.speed))
    return fail('unprocessable', 'Speed must be 0, 1, 10, 60, 300 or 600.');
  return ok(s, s.command(cmd), 202, true);
});

// ─────────────────────────── market ───────────────────────────

on('GET', '/runs/{run}/symbols', (s, _m, r) => {
  const q = (r.query.get('query') ?? '').toUpperCase();
  const sector = r.query.get('sector');
  return ok(
    s,
    s.market.syms
      .map((x) => x.spec.info)
      .filter(
        (i) => (!q || i.ticker.includes(q) || i.name.toUpperCase().includes(q)) && (!sector || i.sector === sector),
      ),
  );
});
on('GET', '/runs/{run}/symbols/{ticker}', (s, m) => {
  const x = symbolOr404(s, m.ticker!);
  if (!x) return fail('not_found', `No symbol ${m.ticker}.`);
  const f = s.market.features(x.spec.info.id);
  const row = s.lastScan?.candidates.find((c) => c.symbol === x.spec.info.id);
  return ok(s, {
    info: x.spec.info,
    last: x.last,
    change_pct: x.last / x.prevClose - 1,
    quality: f?.quality ?? null,
    tags: row?.tags ?? [],
  });
});
on('GET', '/runs/{run}/symbols/{ticker}/bars', (s, m, r) => {
  const x = symbolOr404(s, m.ticker!);
  if (!x) return fail('not_found', `No symbol ${m.ticker}.`);
  const tf = (r.query.get('tf') ?? '1m') as Timeframe;
  if (!['1m', '5m', '15m', '1d'].includes(tf)) return fail('bad_request', 'tf must be 1m, 5m, 15m or 1d.');
  return ok(s, s.market.bars(x.spec.info.id, tf, Math.min(2000, Number(r.query.get('limit') ?? 1000) || 1000)));
});
/**
 * A realised-variance pace series like the engine's `rv_pace` (fixture approximation): Σ r² of the regular session
 * so far ÷ (σ² × elapsed fraction) with σ = 2 %/day and a flat profile; null before the fifth minute and for 1d.
 */
function rvPaceSeries(bars: readonly Bar[], tf: Timeframe): (number | null)[] {
  if (tf === '1d') return bars.map(() => null);
  const sigma = 0.02;
  let day = '';
  let ss = 0;
  let n = 0;
  let prev = 0;
  return bars.map((b) => {
    const ms = parseTs(b.ts) ?? 0;
    const d = tradingDayOf(ms);
    if (b.session !== 'regular' || ms < etInstant(d, 9, 30)) return null;
    if (d !== day) {
      day = d;
      ss = 0;
      n = 0;
      prev = b.o;
    }
    if (prev > 0 && b.c > 0) ss += Math.log(b.c / prev) ** 2;
    prev = b.c;
    n += tf === '1m' ? 1 : tf === '5m' ? 5 : 15;
    return n < 5 ? null : ss / (sigma * sigma * Math.min(1, n / 390));
  });
}

on('GET', '/runs/{run}/symbols/{ticker}/indicators', (s, m, r) => {
  const x = symbolOr404(s, m.ticker!);
  if (!x) return fail('not_found', `No symbol ${m.ticker}.`);
  const bars = s.market.bars(x.spec.info.id, (r.query.get('tf') ?? '1m') as Timeframe);
  let pv = 0;
  let v = 0;
  const vwap: (number | null)[] = [];
  const ema9: (number | null)[] = [];
  const ema20: (number | null)[] = [];
  let e9: number | null = null;
  let e20: number | null = null;
  for (const b of bars) {
    if (b.session === 'regular') {
      pv += b.vwap * b.v;
      v += b.v;
    }
    vwap.push(v > 0 ? pv / v : null);
    e9 = e9 === null ? b.c : e9 + (2 / 10) * (b.c - e9);
    e20 = e20 === null ? b.c : e20 + (2 / 21) * (b.c - e20);
    ema9.push(e9);
    ema20.push(e20);
  }
  const tf = (r.query.get('tf') ?? '1m') as Timeframe;
  const data: IndicatorSeries = {
    ts: bars.map((b) => b.ts),
    series: { vwap, ema9, ema20, rsi: rsiSeries(bars), rv_pace: rvPaceSeries(bars, tf) },
  };
  return ok(s, data);
});
on('GET', '/runs/{run}/symbols/{ticker}/features', (s, m) => {
  const x = symbolOr404(s, m.ticker!);
  return x ? ok(s, s.market.features(x.spec.info.id)) : fail('not_found', `No symbol ${m.ticker}.`);
});
on('GET', '/runs/{run}/symbols/{ticker}/catalysts', (s, m, r) => {
  const x = symbolOr404(s, m.ticker!);
  if (!x) return fail('not_found', `No symbol ${m.ticker}.`);
  return ok(s, emptyish(r) ? [] : s.catalysts.filter((c) => c.symbol === x.spec.info.id));
});
on('GET', '/runs/{run}/halts', (s, _m, r) => ok(s, emptyish(r) ? [] : s.halts));

// ─────────────────────────── screener and inference ───────────────────────────

on('GET', '/runs/{run}/screener', (s, _m, r) => {
  const snap = s.lastScan ?? { as_of: toTs(s.market.now), candidates: [] };
  if (emptyish(r)) return ok(s, { as_of: snap.as_of, candidates: [] });
  const eligible = r.query.get('eligible');
  const tag = r.query.get('tag');
  const c = snap.candidates.filter(
    (x) => (eligible === null || String(x.eligible) === eligible) && (!tag || x.tags.includes(tag as never)),
  );
  return ok(s, { as_of: snap.as_of, candidates: c });
});
on('GET', '/runs/{run}/screener/history', (s, _m, r) => ok(s, emptyish(r) ? [] : s.scanTimes));
on('GET', '/runs/{run}/regime', (s) => ok(s, s.market.regime()));
on('GET', '/runs/{run}/regime/history', (s) => ok(s, [s.market.regime()]));
on('GET', '/runs/{run}/symbols/{ticker}/inference', (s, m) => {
  const x = symbolOr404(s, m.ticker!);
  return x ? ok(s, s.market.inference(x.spec.info.id)) : fail('not_found', `No symbol ${m.ticker}.`);
});
on('GET', '/runs/{run}/symbols/{ticker}/inference/history', (s, m) => {
  const x = symbolOr404(s, m.ticker!);
  return x ? ok(s, inferenceHistory(s, x.spec.info.id)) : fail('not_found', `No symbol ${m.ticker}.`);
});

// ─────────────────────────── plans, allocation, risk ───────────────────────────

on('GET', '/runs/{run}/plans', (s, _m, r) => {
  if (emptyish(r)) return ok(s, []);
  const q = r.query;
  const sym = q.get('symbol') ? s.market.byTicker(q.get('symbol')!.toUpperCase())?.spec.info.id : undefined;
  const shadow = q.get('shadow') ?? 'exclude';
  const day = q.get('day');
  const xs = s.account.plans.filter(
    (p) =>
      (shadow === 'include' || (shadow === 'only') === (p.shadow_reason !== null)) &&
      (!day || tradingDayOf(Date.parse(p.created)) === day) &&
      (!q.get('status') || p.status === q.get('status')) &&
      (!q.get('strategy') || p.strategy.id === q.get('strategy')) &&
      (!q.get('bucket') || p.bucket === q.get('bucket')) &&
      (sym === undefined || p.symbol === sym),
  );
  return ok(s, page(xs, q));
});
on('GET', '/runs/{run}/plans/{id}', (s, m) => {
  const a = s.account;
  const plan = a.plans.find((p) => p.id === Number(m.id));
  if (!plan) return fail('not_found', `No plan ${m.id}.`);
  const orders = a.orders.filter((o) => o.intent.plan === plan.id);
  const trail: PlanTrailResponse = {
    plan,
    allocation: a.allocations.get(plan.id) ?? null,
    decision: a.decisions.find((d) => d.subject.type === 'plan' && d.subject.plan === plan.id) ?? null,
    orders,
    fills: a.fills.filter((f) => orders.some((o) => o.id === f.order)),
    trade: a.trades.find((t) => t.plan === plan.id) ?? null,
    resolution: a.resolutions.get(plan.id) ?? null,
  };
  return ok(s, trail);
});
on('GET', '/runs/{run}/abstentions', (s, _m, r) => {
  const day = r.query.get('day');
  const xs = s.account.abstentions.filter((a) => !day || tradingDayOf(Date.parse(a.as_of)) === day);
  return ok(s, emptyish(r) ? [] : page(xs, r.query));
});
on('GET', '/runs/{run}/decisions', (s, _m, r) => {
  if (emptyish(r)) return ok(s, []);
  const ap = r.query.get('approved');
  return ok(
    s,
    page(
      s.account.decisions.filter((d) => ap === null || String(d.approved) === ap),
      r.query,
    ),
  );
});
on('GET', '/runs/{run}/policy', (s) => ok(s, POLICY_DEFAULTS));
on('POST', '/runs/{run}/kill-switch', (s, _m, r) => {
  const b = r.body as KillSwitchBody;
  if (typeof b?.engage !== 'boolean') return fail('bad_request', 'engage must be true or false.');
  s.setKill(b.engage, b.reason || 'manual');
  return accepted(s);
});
on('GET', '/runs/{run}/strategies', (s) => {
  const a = s.account;
  const data: StrategyInfo[] = STRATEGIES_DEFAULTS.strategies.map((c) => ({
    id: c.id,
    version: 1,
    enabled: c.enabled,
    parameters: c.params,
    counts: {
      plans: a.plans.filter((p) => p.strategy.id === c.id).length,
      abstentions: a.abstentions.filter((x) => x.strategy.id === c.id).length,
      trades: a.trades.filter((t) => t.strategy?.id === c.id).length,
    },
  }));
  return ok(s, data);
});
on('POST', '/runs/{run}/strategies/{id}', (s) => accepted(s));

// ─────────────────────────── portfolio, orders, fills ───────────────────────────

on('GET', '/runs/{run}/portfolio', (s) => ok(s, s.account.snapshot()));
on('GET', '/runs/{run}/portfolio/history', (s, _m, r) => {
  const snap = s.account.snapshot();
  const n = 60;
  const pts: PortfolioPoint[] = emptyish(r)
    ? []
    : Array.from({ length: n }, (_, i) => {
        const t = s.market.now - (n - 1 - i) * 5 * 60_000;
        const eq = 100_000 + ((snap.equity - 100_000) * i) / (n - 1) + 120 * Math.sin(i / 4);
        return {
          ts: toTs(t),
          equity: Math.round(eq * 100) / 100,
          cash: snap.cash.settled,
          gross_exposure: snap.gross_exposure * (i / n),
          drawdown: Math.max(0, -Math.sin(i / 4) * 0.004),
        };
      });
  return ok(s, pts);
});
on('GET', '/runs/{run}/positions', (s, _m, r) => ok(s, emptyish(r) ? [] : [...s.account.positions.values()]));
on('POST', '/runs/{run}/positions/{ticker}/close', (s, m) => {
  const x = symbolOr404(s, m.ticker!);
  const plan = x && s.account.plans.find((p) => p.symbol === x.spec.info.id && p.status === 'open');
  if (!x || !plan) return fail('not_found', `No open position in ${m.ticker}.`);
  s.account.exit(plan, 'manual', x.last);
  return accepted(s);
});
on('GET', '/runs/{run}/ledger', (s, _m, r) => {
  const kind = r.query.get('kind');
  return ok(
    s,
    emptyish(r)
      ? []
      : page(
          s.account.ledger.filter((e) => !kind || e.kind === kind),
          r.query,
        ),
  );
});
on('GET', '/runs/{run}/orders', (s, _m, r) => {
  if (emptyish(r)) return ok(s, []);
  const st = r.query.get('status');
  return ok(
    s,
    page(
      s.account.orders.filter((o) => !st || o.status === st),
      r.query,
    ),
  );
});
on('POST', '/runs/{run}/orders', (s, _m, r) => {
  const b = r.body as ManualOrderBody;
  if (!b?.ticker || !(b.qty > 0)) return fail('unprocessable', 'A ticker and a positive quantity are required.');
  if (!symbolOr404(s, b.ticker)) return fail('not_found', `No symbol ${b.ticker}.`);
  return ok(s, s.manualOrder(b), 202, true);
});
on('GET', '/runs/{run}/orders/{id}', (s, m) => {
  const order = s.account.orders.find((o) => o.id === Number(m.id));
  if (!order) return fail('not_found', `No order ${m.id}.`);
  const d: OrderDetail = { order, fills: s.account.fills.filter((f) => f.order === order.id) };
  return ok(s, d);
});
on('POST', '/runs/{run}/orders/{id}/cancel', (s, m) => {
  const order = s.account.orders.find((o) => o.id === Number(m.id));
  if (!order) return fail('not_found', `No order ${m.id}.`);
  if (!['new', 'held', 'partially_filled'].includes(order.status))
    return fail('conflict', 'Only working orders can be cancelled.');
  return accepted(s);
});
const bySymbol = <T extends { ticker: string }>(xs: readonly T[], q: URLSearchParams): T[] => {
  const sym = q.get('symbol')?.toUpperCase();
  return sym ? xs.filter((x) => x.ticker === sym) : [...xs];
};
on('GET', '/runs/{run}/fills', (s, _m, r) =>
  ok(s, emptyish(r) ? [] : page(bySymbol(s.account.fills, r.query), r.query)),
);

// ─────────────────────────── evaluation, truth, backtests ───────────────────────────

on('GET', '/runs/{run}/trades', (s, _m, r) =>
  ok(s, emptyish(r) ? [] : page(bySymbol(s.account.trades, r.query), r.query)),
);
on('GET', '/runs/{run}/evaluation', (s) => ok<EvalSummary>(s, evalSummary(s)));
on('GET', '/runs/{run}/evaluation/groups', (s, _m, r) =>
  ok<GroupStats[]>(s, groupStats(s, r.query.get('by') ?? 'strategy')),
);
on('GET', '/runs/{run}/evaluation/calibration', (s) => ok<CalibrationReport>(s, calibrationReport(s)));
on('GET', '/runs/{run}/truth/report', (s) => ok<TruthReport>(s, truthReport(s)));
on('GET', '/runs/{run}/truth/symbols/{ticker}', (s, m, r) => {
  const x = symbolOr404(s, m.ticker!);
  if (!x) return fail('not_found', `No symbol ${m.ticker}.`);
  const day = r.query.get('day') ?? s.market.day;
  if (day >= s.market.day && r.query.get('reveal') !== 'true')
    return fail('conflict', 'Truth is available only for days the clock has passed.');
  const t: TruthSymbolDay = {
    symbol: x.spec.info.id,
    day,
    episode: 'consolidation',
    episode_day: 2,
    episode_len: 6,
    day_type: x.drift > 0 ? 'trend_up' : 'range',
    knots: [
      [0, 0],
      [0.5, x.drift / 2],
      [1, x.drift],
    ],
    sigma_day: s.market.sigmaDay(x),
    gap: 0.002,
    catalyst: null,
    hod_min: 180,
    lod_min: 12,
    halts: 0,
    scripted: false,
  };
  return ok(s, t);
});
on('POST', '/backtests', (s) => ok(s, { report_id: 'bt_fixture01' }, 202, false));
on('GET', '/backtests', (s, _m, r) => {
  const item: BacktestListItem = {
    report_id: 'bt_fixture01',
    label: 'Fixture backtest',
    status: 'completed',
    seeds: 20,
    seeds_total: 20,
    seeds_done: 20,
    net_median: 412.5,
    expectancy_r: 0.08,
    error: null,
  };
  return ok(s, emptyish(r) ? [] : [item]);
});
on('GET', '/backtests/{id}', (s, m) =>
  m.id === 'bt_fixture01' ? ok<BacktestReport>(s, backtestReport(s)) : fail('not_found', `No report ${m.id}.`),
);
on('DELETE', '/backtests/{id}', (s, m) => ok(s, { deleted: m.id ?? '' }, 200, false));

/** Routes one request (path relative to `/api/v1`). */
export function route(s: FixtureSession, req: FixtureRequest): FixtureResponse {
  if (req.variant === 'error') return fail('internal', 'Fixture error variant: the server failed on purpose.');
  const lab = labRoute(s, req, { ok, accepted }); // WP-22: stored runs, backtests, switches (fixtures/lab.ts)
  if (lab && 'status' in lab) return lab;
  const r = lab ?? req;
  for (const [method, pattern, h] of routes) {
    if (method !== r.method) continue;
    const m = match(pattern, r.path);
    if (!m) continue;
    if (m.run !== undefined) {
      if (m.run === 'current' && r.variant === 'norun') return fail('not_found', 'No active run — start one in Lab.');
      if (m.run !== 'current' && m.run !== FIXTURE_RUN_ID) return fail('not_found', `No run ${m.run}.`);
    }
    return h(s, m, r);
  }
  return fail('not_found', `No route ${r.method} ${r.path}.`);
}

/** Every pattern, for tests (each docs/04 path must be served). */
export const ROUTE_PATTERNS = () => routes.map(([m, p]) => `${m} ${p}`);
