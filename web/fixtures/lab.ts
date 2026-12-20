/**
 * Lab, Evaluation and Settings fixtures (WP-22), consulted by `route()` before its own table:
 * stored runs (`GET/DELETE /runs…`, run-scoped evaluation reads for a stored run), creating a paper run
 * (`POST /runs`), backtests that progress while polled (`/backtests…`), strategy switches that stick
 * (`POST /runs/{run}/strategies/{id}`), and the `empty` variant of the evaluation reads.
 *
 * Returns a response, a rewritten request (a stored run's other reads are served from the session), or null
 * (not handled here). State lives per `FixtureSession`, so `POST /__fixture/reset` starts it afresh.
 */
import { toTs } from '../src/lib/time.ts';
import type {
  BacktestListItem,
  BacktestReport,
  ClockState,
  CreateBacktestBody,
  CreateRunBody,
  EquityBandPoint,
  RunInfo,
  SeedResult,
  Spread,
  StrategyInfo,
  StrategyToggleBody,
} from '../src/lib/types.ts';
import { runConfig, runInfo, STRATEGIES_DEFAULTS } from './builders.ts';
import { casesRoute } from './cases.ts';
import {
  type StoredRun,
  storedCalibration,
  storedEquity,
  storedGroups,
  storedRuns,
  storedSummary,
  storedTrades,
  weekdays,
} from './lab-data.ts';
import { comparison, configKeys, type FixtureSweep, grid, sweepSummary } from './methods.ts';
import { stats, truthReport } from './reports.ts';
import { type FixtureRequest, type FixtureResponse, fail, page } from './routes.ts';
import { FIXTURE_RUN_ID, type FixtureSession } from './session.ts';

interface Backtest {
  item: BacktestListItem;
  /** When the backtest was queued (the engine's list items do not carry it; its seed runs do). */
  created: string;
  seeds: number[];
  sessions: number;
  done: number;
  step: number;
  hash: string;
}

interface LabState {
  stored: StoredRun[];
  backtests: Backtest[];
  sweeps: FixtureSweep[];
  toggles: Map<string, boolean>;
  created: number;
  cache: Map<string, StoredRun>;
}

export interface LabHelpers {
  ok: <T>(s: FixtureSession, data: T, status?: number, changed?: boolean) => FixtureResponse;
  accepted: (s: FixtureSession, changed?: boolean) => FixtureResponse;
}

const states = new WeakMap<FixtureSession, LabState>();
const BT_DAYS = weekdays('2025-01-02', 20);

function state(s: FixtureSession): LabState {
  let st = states.get(s);
  if (!st) {
    st = {
      stored: storedRuns(),
      backtests: [
        {
          item: {
            report_id: 'bt_fixture01',
            label: 'Fixture backtest',
            status: 'completed',
            seeds: 20,
            seeds_total: 20,
            seeds_done: 20,
            net_median: null,
            expectancy_r: null,
            error: null,
          },
          created: '2025-01-13T20:00:00.000Z',
          seeds: Array.from({ length: 20 }, (_, i) => i + 1),
          sessions: 20,
          done: 20,
          step: 20,
          hash: 'f3b1c0de9a7e44b2a1d05c6e8f9b2a7c4d3e1f0a9b8c7d6e5f4a3b2c1d0e9f8a',
        },
        {
          item: {
            report_id: 'bt_k3v9m2x7p4q1',
            label: 'Wider targets sweep',
            status: 'running',
            seeds: 12,
            seeds_total: 12,
            seeds_done: 3,
            net_median: null,
            expectancy_r: null,
            error: null,
          },
          created: '2025-01-14T14:05:00.000Z',
          seeds: Array.from({ length: 12 }, (_, i) => i + 21),
          sessions: 10,
          done: 3,
          step: 1,
          hash: 'b7e2c4a9d1f05e38c6a2b9d4e7f1c03a5b8d2e6f9c4a7b1d0e3f6a9c2b5d8e17',
        },
      ],
      sweeps: [],
      toggles: new Map(),
      created: 0,
      cache: new Map(),
    };
    states.set(s, st);
  }
  return st;
}

const seedRunId = (seed: number) => `run_bt${String(seed).padStart(10, '0')}`;

/** A backtest seed run, generated on first use. */
function seedRun(st: LabState, bt: Backtest, seed: number): StoredRun {
  const id = seedRunId(seed);
  const hit = st.cache.get(id);
  if (hit) return hit;
  const days = BT_DAYS.slice(0, bt.sessions);
  const cfg = { ...runConfig(id, seed, days[0]!, bt.sessions, bt.item.label), mode: 'backtest' as const };
  cfg.env = 'backtest';
  cfg.config_hash = bt.hash;
  const trades = storedTrades(seed + 100, 26 + ((seed * 7) % 30), days);
  const info = { ...runInfo(cfg, 'completed', trades.at(-1)?.exit_ts ?? null, days.length, 900 + seed) };
  info.created_wall = bt.created;
  const run = { info, trades, days };
  st.cache.set(id, run);
  return run;
}

function findRun(st: LabState, id: string): StoredRun | null {
  const stored = st.stored.find((r) => r.info.config.id === id);
  if (stored) return stored;
  for (const bt of st.backtests)
    for (const seed of bt.seeds.slice(0, bt.done)) if (seedRunId(seed) === id) return seedRun(st, bt, seed);
  return null;
}

function spread(xs: number[]): Spread {
  const v = [...xs].sort((a, b) => a - b);
  const q = (p: number) => v[Math.min(v.length - 1, Math.max(0, Math.round(p * (v.length - 1))))] ?? 0;
  return { median: q(0.5), p05: q(0.05), p95: q(0.95) };
}

function report(s: FixtureSession, st: LabState, bt: Backtest): BacktestReport {
  const runs = bt.seeds.slice(0, bt.done).map((seed) => seedRun(st, bt, seed));
  const seeds: SeedResult[] = runs.map((r) => ({
    seed: r.info.config.seed,
    run_id: r.info.config.id,
    summary: storedSummary(r.trades, r.days),
    output_hash: `${r.info.config.seed.toString(16).padStart(4, '0')}${bt.hash.slice(4, 16)}`,
  }));
  const all = runs.flatMap((r) => r.trades);
  const pooled = storedSummary(all, BT_DAYS.slice(0, bt.sessions), 100_000 * Math.max(1, runs.length));
  pooled.sessions = bt.sessions * runs.length;
  if (pooled.sharpe !== null) pooled.sharpe_note = `daily returns, ${pooled.sessions} seed-sessions, risk-free rate 0`;
  const metric = (f: (x: SeedResult) => number | null) => spread(seeds.map(f).filter((x): x is number => x !== null));
  // As the engine: no spread when no seed has a value.
  const some = (f: (x: SeedResult) => number | null) => (seeds.some((x) => f(x) !== null) ? metric(f) : null);
  return {
    report_id: bt.item.report_id,
    label: bt.item.label,
    config_hash: bt.hash,
    synthetic: true,
    market_model_version: 1,
    status: bt.item.status,
    seeds,
    net_return: metric((x) => x.summary.net_return),
    expectancy_r: some((x) => x.summary.overall.expectancy_r),
    sharpe: some((x) => x.summary.sharpe),
    max_drawdown: metric((x) => x.summary.max_drawdown),
    positive_share: seeds.length ? seeds.filter((x) => x.summary.net_return > 0).length / seeds.length : 0,
    pooled,
    groups: ['strategy', 'bucket', 'regime', 'thesis', 'exit_reason'].map((by) => ({
      by,
      stats: storedGroups(all, by),
    })),
    calibration: storedCalibration(Math.round(all.length * 1.8)),
    truth: { ...truthReport(s), sessions: bt.sessions * runs.length },
    trials: 4,
    dsr: runs.length >= 2 ? 0.41 : null,
    notice: SYNTHETIC_NOTICE_FIXTURE,
    equity_band: equityBand(runs, bt.sessions),
  };
}

/** The engine's synthetic-market sentence (artha-core `SYNTHETIC_NOTICE`). */
export const SYNTHETIC_NOTICE_FIXTURE =
  'Results on a synthetic market are statements about the code and the generator, not about any real market. Nothing here is financial advice.';

/** Session-close equity ÷ starting cash across seeds, one point per session (the engine's `equity_band`). */
function equityBand(runs: StoredRun[], sessions: number): EquityBandPoint[] {
  const days = BT_DAYS.slice(0, sessions);
  const curves = runs.map((r) => {
    let eq = 100_000;
    return days.map((d) => {
      for (const t of r.trades) if (t.exit_ts.slice(0, 10) === d) eq += t.net;
      return eq / 100_000;
    });
  });
  return days.map((_, i) => {
    const v = curves.map((c) => c[i] ?? 1).sort((a, b) => a - b);
    const q = (p: number) => v[Math.min(v.length - 1, Math.max(0, Math.round(p * (v.length - 1))))] ?? 1;
    return { day_index: i, p05: q(0.05), p50: q(0.5), p95: q(0.95) };
  });
}

function listItem(s: FixtureSession, st: LabState, bt: Backtest): BacktestListItem {
  if (bt.item.status !== 'completed') return { ...bt.item, seeds_done: bt.done };
  const r = report(s, st, bt);
  return {
    ...bt.item,
    seeds_done: bt.seeds.length,
    net_median: Math.round(r.net_return.median * 100_000 * 100) / 100,
    expectancy_r: r.expectancy_r?.median ?? null,
  };
}

/** Advances a running backtest by one poll of the list (the engine's list shows `seeds_done`). */
function poll(bt: Backtest): void {
  if (bt.item.status !== 'running') return;
  bt.done = Math.min(bt.seeds.length, bt.done + bt.step);
  if (bt.done >= bt.seeds.length) bt.item = { ...bt.item, status: 'completed' };
}

function strategies(s: FixtureSession, st: LabState, run: StoredRun | null): StrategyInfo[] {
  const cfg = run?.info.config.strategies ?? STRATEGIES_DEFAULTS;
  const a = s.account;
  return cfg.strategies.map((c) => ({
    id: c.id,
    version: 1,
    enabled: run ? c.enabled : (st.toggles.get(c.id) ?? c.enabled),
    parameters: c.params,
    counts: run
      ? {
          plans: Math.round(run.trades.filter((t) => t.strategy?.id === c.id).length * 2.6),
          abstentions: Math.round(run.trades.filter((t) => t.strategy?.id === c.id).length * 6.7),
          trades: run.trades.filter((t) => t.strategy?.id === c.id).length,
        }
      : {
          plans: a.plans.filter((p) => p.strategy.id === c.id).length,
          abstentions: a.abstentions.filter((x) => x.strategy.id === c.id).length,
          trades: a.trades.filter((t) => t.strategy?.id === c.id).length,
        },
  }));
}

function runsList(s: FixtureSession, st: LabState, r: FixtureRequest): RunInfo[] {
  if (r.variant === 'empty') return [];
  const seedRuns = st.backtests.flatMap((bt) => bt.seeds.slice(0, bt.done).map((seed) => seedRun(st, bt, seed).info));
  const all = [...(r.variant === 'norun' ? [] : [s.runInfo()]), ...st.stored.map((x) => x.info), ...seedRuns];
  const mode = r.query.get('mode');
  const status = r.query.get('status');
  return all.filter((x) => (!mode || x.config.mode === mode) && (!status || x.status === status));
}

const intIn = (v: unknown, lo: number, hi: number) =>
  typeof v === 'number' && Number.isInteger(v) && v >= lo && v <= hi;

function createRun(s: FixtureSession, st: LabState, r: FixtureRequest, h: LabHelpers): FixtureResponse {
  const b = r.body as CreateRunBody | undefined;
  if (b?.mode !== 'paper') return fail('bad_request', 'mode must be "paper".');
  if (!intIn(b.seed, 0, 2 ** 32 - 1)) return fail('unprocessable', 'seed must be a whole number ≥ 0.');
  if (!intIn(b.sessions, 1, 250)) return fail('unprocessable', 'sessions must be between 1 and 250.');
  if (!(typeof b.starting_cash === 'number' && b.starting_cash >= 1000))
    return fail('unprocessable', 'starting_cash must be at least 1,000.');
  if (r.variant !== 'norun' && !s.paused && !s.stopped) return fail('conflict', 'A paper run is already running.');
  st.created++;
  const id = `run_new${st.created.toString(36).padStart(7, '0')}`;
  const cfg = runConfig(id, b.seed, s.market.day, b.sessions, b.label ?? null);
  cfg.starting_cash = b.starting_cash;
  cfg.market = { ...cfg.market, ...b.market };
  cfg.policy = { ...cfg.policy, ...b.policy };
  return h.ok(s, runInfo(cfg, 'created', null, 0, 0), 201, false);
}

function createBacktest(s: FixtureSession, st: LabState, r: FixtureRequest, h: LabHelpers): FixtureResponse {
  const b = r.body as CreateBacktestBody | undefined;
  const seeds = Array.isArray(b?.seeds)
    ? b.seeds
    : b?.seeds && intIn(b.seeds.from, 0, 2 ** 32 - 1) && intIn(b.seeds.count, 1, 100)
      ? Array.from({ length: b.seeds.count }, (_, i) => (b.seeds as { from: number }).from + i)
      : null;
  if (!seeds || seeds.length === 0 || seeds.length > 100) return fail('unprocessable', 'Give 1 to 100 seeds.');
  if (!intIn(b?.sessions, 1, 250)) return fail('unprocessable', 'sessions must be between 1 and 250.');
  const sweep = (b?.sweep ?? null) as Record<string, unknown[]> | null;
  if (sweep && Object.keys(sweep).length > 0) {
    const points = grid(sweep);
    if (points.length > 64) return fail('unprocessable', `the sweep has ${points.length} grid points; at most 64`);
    st.created++;
    const sw: FixtureSweep = {
      id: `sw_new${st.created.toString(36).padStart(6, '0')}`,
      label: b?.label || null,
      keys: Object.keys(sweep).sort(),
      points: [],
    };
    for (const set of points) {
      const one = addBacktest(s, st, seeds, b);
      sw.points.push({ reportId: one.item.report_id, set, hash: one.hash });
    }
    st.sweeps.unshift(sw);
    const ids = sw.points.map((p) => p.reportId);
    return h.ok(s, { report_id: ids[0]!, report_ids: ids, sweep_id: sw.id }, 202, false);
  }
  const one = addBacktest(s, st, seeds, b);
  return h.ok(s, { report_id: one.item.report_id, report_ids: [one.item.report_id], sweep_id: null }, 202, false);
}

/** Queues one fixture backtest (it progresses as the list is polled). */
function addBacktest(s: FixtureSession, st: LabState, seeds: number[], b: CreateBacktestBody | undefined): Backtest {
  st.created++;
  const id = `bt_new${st.created.toString(36).padStart(6, '0')}`;
  st.backtests.unshift({
    item: {
      report_id: id,
      label: b?.label || null,
      status: 'running',
      seeds: seeds.length,
      seeds_total: seeds.length,
      seeds_done: 0,
      net_median: null,
      expectancy_r: null,
      error: null,
    },
    created: toTs(s.market.now),
    seeds,
    sessions: Math.min(20, b?.sessions ?? 20),
    done: 0,
    step: Math.max(1, Math.ceil(seeds.length / 4)),
    hash: `c0ffee${(st.created * 2654435761).toString(16).padStart(8, '0')}`.padEnd(64, '7'),
  });
  return st.backtests[0]!;
}

/** A stored copy of the first stored run, labelled as a case's run and scripted on `symbol`. */
function storeCaseRun(st: LabState, caseId: string, symbol: number | null, control: boolean): string {
  st.created++;
  const id = `run_case${st.created.toString(36).padStart(6, '0')}`;
  const base = st.stored[0]!;
  const config = {
    ...base.info.config,
    id,
    label: `exercise: case: ${caseId}${control ? ' (control)' : ''}`,
    market: {
      ...base.info.config.market,
      scripts:
        symbol === null
          ? []
          : [
              {
                type: 'path',
                symbol,
                day_offset: 0,
                waypoints: [
                  [0, 50],
                  [390, 50],
                ],
                noise: 0,
              } as never,
            ],
    },
  };
  st.stored.push({ ...base, info: { ...base.info, config } });
  return id;
}

/** The final clock of a stored run (paused, after its last session). */
function storedClock(run: StoredRun): ClockState {
  return {
    now: run.info.clock ?? toTs(0),
    speed: 60,
    paused: true,
    day: run.days.at(-1) ?? '',
    status: run.info.status,
    session: 'closed',
    bucket: null,
    minute_of_session: null,
    sessions_done: run.days.length,
    sessions: run.days.length,
  };
}

function emptyEval(s: FixtureSession, sub: string, h: LabHelpers): FixtureResponse | null {
  if (sub === '/evaluation') return h.ok(s, storedSummary([], []));
  if (sub === '/evaluation/groups') return h.ok(s, [stats('all', [])]);
  if (sub === '/evaluation/calibration') return h.ok(s, storedCalibration(0));
  if (sub === '/truth/report') return h.ok(s, { ...truthReport(s), sessions: 0 });
  return null;
}

/** WP-22 fixture routes; see the module comment. */
export function labRoute(s: FixtureSession, r: FixtureRequest, h: LabHelpers): FixtureResponse | FixtureRequest | null {
  const st = state(s);
  const { method: m, path } = r;
  if (path === '/runs' && m === 'GET') return h.ok(s, page(runsList(s, st, r), r.query, false));
  if (path === '/runs' && m === 'POST') return createRun(s, st, r, h);
  if (path === '/backtests' && m === 'GET') {
    if (r.variant === 'empty') return h.ok(s, []);
    for (const bt of st.backtests) poll(bt);
    return h.ok(
      s,
      page(
        st.backtests.map((bt) => listItem(s, st, bt)),
        r.query,
        false,
      ),
    );
  }
  if (path === '/backtests' && m === 'POST') return createBacktest(s, st, r, h);
  if (path === '/config/keys' && m === 'GET') return h.ok(s, configKeys());
  const cases = casesRoute(r, {
    ok: (data, status) => h.ok(s, data, status, status === 201 && (r.body as { paused?: boolean })?.paused === true),
    fail,
    page,
    startPaused: (id, symbol) => {
      s.caseRun = { id, symbol };
      return FIXTURE_RUN_ID;
    },
    storeRun: (id, symbol, control) => storeCaseRun(st, id, symbol, control),
  });
  if (cases) return cases;
  if (path === '/backtests/compare' && m === 'GET') {
    const a = st.backtests.find((x) => x.item.report_id === r.query.get('a'));
    const b = st.backtests.find((x) => x.item.report_id === r.query.get('b'));
    if (!a || !b) return fail('not_found', `no report ${!a ? r.query.get('a') : r.query.get('b')}`);
    for (const bt of [a, b]) poll(bt);
    if (a.item.status !== 'completed' || b.item.status !== 'completed')
      return fail('conflict', 'a report is still running');
    const unpaired = r.query.get('unpaired') === 'true';
    const same =
      a.seeds.length === b.seeds.length && a.seeds.every((x, i) => x === b.seeds[i]) && a.sessions === b.sessions;
    if (!same && !unpaired)
      return fail(
        'unprocessable',
        `reports ${a.item.report_id} and ${b.item.report_id} cannot be paired: different seeds ([${a.seeds.join(', ')}] and [${b.seeds.join(', ')}]); compare them with --unpaired`,
      );
    return h.ok(s, comparison(report(s, st, a), report(s, st, b), !unpaired));
  }
  const swm = /^\/backtests\/sweeps\/([^/]+)$/.exec(path);
  if (swm && m === 'GET') {
    const sw = st.sweeps.find((x) => x.id === swm[1]);
    if (!sw) return fail('not_found', `no sweep ${swm[1]}`);
    const bts = sw.points.map((p) => st.backtests.find((x) => x.item.report_id === p.reportId)!);
    for (const bt of bts) poll(bt);
    if (bts.some((bt) => bt.item.status !== 'completed')) return fail('conflict', `sweep ${sw.id} is still running`);
    return h.ok(
      s,
      sweepSummary(
        sw,
        bts.map((bt) => report(s, st, bt)),
        SYNTHETIC_NOTICE_FIXTURE,
      ),
    );
  }
  const bm = /^\/backtests\/([^/]+)$/.exec(path);
  if (bm) {
    const bt = st.backtests.find((x) => x.item.report_id === bm[1]);
    if (!bt) return fail('not_found', `No report ${bm[1]}.`);
    if (m === 'DELETE') {
      st.backtests = st.backtests.filter((x) => x !== bt);
      return h.ok(s, { deleted: bt.item.report_id }, 200, false);
    }
    // Like the engine: the report exists once every seed has finished (409 until then).
    if (bt.item.status === 'running') return fail('conflict', `Backtest ${bm[1]} is still running.`);
    return h.ok(s, report(s, st, bt));
  }
  const rm = /^\/runs\/([^/]+)(\/.*)?$/.exec(path);
  if (!rm) return null;
  const id = rm[1]!;
  const sub = rm[2] ?? '';
  const current = id === 'current' || id === FIXTURE_RUN_ID;
  if (current) {
    if (id === 'current' && r.variant === 'norun') return null;
    if (sub === '/strategies' && m === 'GET') return h.ok(s, strategies(s, st, null));
    const sm = /^\/strategies\/([^/]+)$/.exec(sub);
    if (sm && m === 'POST') {
      const body = r.body as StrategyToggleBody | undefined;
      if (typeof body?.enabled !== 'boolean') return fail('bad_request', 'enabled must be true or false.');
      if (!STRATEGIES_DEFAULTS.strategies.some((c) => c.id === sm[1]))
        return fail('not_found', `No strategy ${sm[1]}.`);
      st.toggles.set(sm[1]!, body.enabled);
      return h.accepted(s);
    }
    return r.variant === 'empty' && m === 'GET' ? emptyEval(s, sub, h) : null;
  }
  const run = findRun(st, id);
  if (!run) return null;
  if (m === 'DELETE' && sub === '') {
    st.stored = st.stored.filter((x) => x !== run);
    st.cache.delete(id);
    return h.ok(s, { deleted: id }, 200, false);
  }
  if (m === 'GET') {
    const by = r.query.get('by') ?? 'strategy';
    const limit = Math.min(500, Math.max(1, Number(r.query.get('limit') ?? 50) || 50));
    switch (sub) {
      case '':
        return h.ok(s, run.info);
      case '/clock':
        return h.ok(s, storedClock(run));
      case '/evaluation':
        return h.ok(s, storedSummary(run.trades, run.days));
      case '/evaluation/groups':
        return h.ok(s, storedGroups(run.trades, by));
      case '/evaluation/calibration':
        return h.ok(s, storedCalibration(Math.round(run.trades.length * 1.8)));
      case '/trades':
        return h.ok(s, [...run.trades].reverse().slice(0, limit));
      case '/portfolio/history':
        return h.ok(s, storedEquity(run.trades, run.info.config.starting_cash, run.days[0]));
      case '/truth/report':
        return h.ok(s, { ...truthReport(s), sessions: run.days.length });
      case '/policy':
        return h.ok(s, run.info.config.policy);
      case '/strategies':
        return h.ok(s, strategies(s, st, run));
    }
  }
  if (m !== 'GET') return fail('refused', 'A stored run is read-only.');
  return { ...r, path: `/runs/${FIXTURE_RUN_ID}${sub}` };
}
