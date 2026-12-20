import { describe, expect, it } from 'vitest';
import { CONFIG_DEFAULTS, runConfig } from '../fixtures/builders.ts';
import { storedSummary, storedTrades, weekdays } from '../fixtures/lab-data.ts';
import { route, type Variant } from '../fixtures/routes.ts';
import { FixtureSession } from '../fixtures/session.ts';
import type { BacktestListItem, BacktestReport, Envelope, RunInfo, StrategyInfo } from '../src/lib/types.ts';
import {
  compareRows,
  configDiff,
  diffObjects,
  dsrText,
  emptyDraft,
  overridesDiff,
  parseCompare,
  policyFields,
  spreadRows,
  toggleCompare,
  validateBacktest,
  validateDraft,
} from '../src/pages/lab/model.ts';
import { confusionView, dayTypeRows, hasTruth, scoreRows } from '../src/pages/lab/truth-model.ts';

const D = CONFIG_DEFAULTS;

describe('compare selection', () => {
  it('keeps at most two valid run ids, dropping the oldest', () => {
    expect(parseCompare('run_a,run_b,run_c')).toEqual(['run_a', 'run_b']);
    expect(parseCompare('bad,run_x')).toEqual(['run_x']);
    expect(toggleCompare(['run_a', 'run_b'], 'run_c')).toEqual(['run_b', 'run_c']);
    expect(toggleCompare(['run_a'], 'run_a')).toEqual([]);
  });
});

describe('config diffs', () => {
  it('diffs leaves and matches id arrays by id', () => {
    const b = structuredClone(D.policy);
    b.risk_per_trade = 0.0025;
    b.buckets[1]!.enabled = false;
    expect(diffObjects(D.policy, b)).toEqual([
      { path: 'buckets[open].enabled', from: 'yes', to: 'no' },
      { path: 'risk_per_trade', from: '0.005', to: '0.0025' },
    ]);
  });
  it('compares two run configs without identity fields', () => {
    const a = runConfig('run_a', 1, '2025-01-02', 5, 'A');
    const b = { ...runConfig('run_b', 2, '2025-01-02', 5, 'B'), config_hash: 'other' };
    expect(configDiff(a, b)).toEqual([{ path: 'seed', from: '1', to: '2' }]);
  });
});

describe('new paper run form', () => {
  it('offers the scalar policy fields only', () => {
    const keys = policyFields(D.policy).map((f) => f.key);
    expect(keys).toContain('risk_per_trade');
    expect(keys).toContain('allow_short');
    expect(keys).not.toContain('buckets');
    expect(keys).not.toContain('version');
  });
  it('builds a body with only changed sections and shows the diff', () => {
    const d = {
      ...emptyDraft(D),
      seed: '11',
      universe: '60',
      label: ' test ',
      policy: { risk_per_trade: '0.0025', allow_short: 'false' },
    };
    const r = validateDraft(d, D);
    expect(r.errors).toEqual({});
    expect(r.body).toEqual({
      mode: 'paper',
      seed: 11,
      sessions: 5,
      starting_cash: 100000,
      label: 'test',
      market: { universe_size: 60 },
      policy: { risk_per_trade: 0.0025 },
    });
    expect(overridesDiff(d, D)).toEqual([
      { path: 'market.universe_size', from: '40', to: '60' },
      { path: 'policy.risk_per_trade', from: '0.005', to: '0.0025' },
    ]);
  });
  it('reports every invalid field', () => {
    const r = validateDraft(
      { ...emptyDraft(D), seed: '-1', sessions: '0', startingCash: '10', universe: 'x', policy: { min_price: 'abc' } },
      D,
    );
    expect(r.body).toBeNull();
    expect(Object.keys(r.errors).sort()).toEqual(['min_price', 'seed', 'sessions', 'startingCash', 'universe']);
  });
});

describe('backtests', () => {
  it('validates the form and warns on held-out seeds', () => {
    expect(validateBacktest({ from: '1', count: '20', sessions: '20', label: '', preset: '' })).toMatchObject({
      warning: null,
      body: { seeds: { from: 1, count: 20 }, sessions: 20 },
    });
    expect(validateBacktest({ from: '995', count: '10', sessions: '5', label: '', preset: '' }).warning).toMatch(
      /held out/,
    );
    expect(validateBacktest({ from: 'a', count: '0', sessions: '', label: '', preset: '' }).body).toBeNull();
    expect(
      validateBacktest({ from: '1', count: '3', sessions: '20', universe: '100', label: '', preset: '' }).body,
    ).toEqual({ seeds: { from: 1, count: 3 }, sessions: 20, market: { universe_size: 100 } });
    expect(
      validateBacktest({ from: '1', count: '3', sessions: '20', universe: '5', label: '', preset: '' }).errors.universe,
    ).toMatch(/Between 10 and 500/);
  });
});

describe('compare two runs', () => {
  const days = weekdays('2024-12-02', 20);
  const a = storedSummary(storedTrades(3, 120, days), days);
  const b = storedSummary(storedTrades(4, 10, days.slice(0, 2)), days.slice(0, 2));
  it('shows differences, and "n too small" where either side lacks 30 trades', () => {
    const rows = compareRows(a, b);
    const trades = rows.find((r) => r.label === 'Trades')!;
    expect(trades).toMatchObject({ a: '120', b: '10', diff: '−110', dir: 'down' });
    const win = rows.find((r) => r.label === 'Win rate')!;
    expect(win.b).toBe('n too small');
    expect(win.diff).toBe('n too small');
    expect(win.dir).toBeNull();
    const self = compareRows(a, a).find((r) => r.label === 'Win rate')!;
    expect(self.dir).toBe('flat');
    // A drawdown difference of 0.00001 shows as 0.0 pp: flat, no sign, no arrow.
    const tiny = compareRows(a, { ...a, max_drawdown: a.max_drawdown + 1e-5 }).find((r) => r.label === 'Max drawdown')!;
    expect(tiny).toMatchObject({ dir: 'flat', diff: '0.0 pp' });
  });
});

describe('truth model', () => {
  const s = new FixtureSession(7);
  const get = (path: string, variant: Variant = 'typical') =>
    route(s, { method: 'GET', path, query: new URLSearchParams(), body: undefined, variant });
  const report = (
    get('/runs/run_p4c8e2a7b1d3/truth/report').body as Envelope<import('../src/lib/types.ts').TruthReport>
  ).data;
  it('reads the confusion matrix by rows of truth', () => {
    const v = confusionView(report.labeller);
    expect(v.rows[0]!.cells[0]).toMatchObject({ n: 31, diagonal: true });
    expect(v.total).toBe(275);
    expect(v.accuracy).toBeCloseTo(218 / 275);
  });
  it('compares scores with their baselines', () => {
    expect(scoreRows(report).every((r) => r.verdict === 'better')).toBe(true);
    expect(dayTypeRows(report)[0]).toMatchObject({ at: '10:00 ET', beatsBoth: true });
    expect(hasTruth(report)).toBe(true);
    expect(hasTruth({ ...report, sessions: 0 })).toBe(false);
  });
  it('spread and DSR text carry their counts', () => {
    const r = (get('/backtests/bt_fixture01').body as Envelope<BacktestReport>).data;
    expect(spreadRows(r).map((x) => x.id)).toEqual(['net', 'exp', 'sharpe', 'dd']);
    // Every seed below the gate: the engine reports no spread (null), which reads "n too small".
    const thin = { ...r, expectancy_r: null, sharpe: null };
    const rows = spreadRows(thin);
    expect(rows[1]).toMatchObject({ median: 'n too small', p05: '—', noValue: true });
    expect(rows[2]!.noValue).toBe(true);
    expect(rows[0]!.noValue).toBe(false);
    expect(dsrText(r).detail).toBe('N=4 configurations tried');
    expect(dsrText({ ...r, dsr: null, trials: 1 }).detail).toMatch(/not available · N=1 configuration tried/);
  });
});

describe('WP-22 fixtures', () => {
  const post = (s: FixtureSession, path: string, body: unknown, variant: Variant = 'typical') =>
    route(s, { method: 'POST', path, query: new URLSearchParams(), body, variant });
  const get = (s: FixtureSession, path: string, variant: Variant = 'typical', q = '') =>
    route(s, { method: 'GET', path, query: new URLSearchParams(q), body: undefined, variant });
  it('lists stored and seed runs and filters by mode', () => {
    const s = new FixtureSession(7);
    const all = (get(s, '/runs').body as Envelope<RunInfo[]>).data;
    expect(all.length).toBe(26);
    const paper = (get(s, '/runs', 'typical', 'mode=paper').body as Envelope<RunInfo[]>).data;
    expect(paper.map((r) => r.config.id)).toEqual(['run_7k2m4q8x1c9d', 'run_p4c8e2a7b1d3', 'run_q9w2e7r5t1y6']);
    expect((get(s, '/runs', 'empty').body as Envelope<RunInfo[]>).data).toEqual([]);
  });
  it('creates a paper run, refusing while the active run plays', () => {
    const s = new FixtureSession(7);
    const body = { mode: 'paper', seed: 3, sessions: 5, starting_cash: 50000 };
    expect(post(s, '/runs', body).status).toBe(201);
    expect(post(s, '/runs', { ...body, sessions: 0 }).status).toBe(422);
    s.paused = false;
    expect(post(s, '/runs', body).status).toBe(409);
  });
  it('progresses a backtest as the list is polled and answers 409 for its report until it is done', () => {
    const s = new FixtureSession(7);
    const r = post(s, '/backtests', { seeds: { from: 1, count: 8 }, sessions: 5 });
    expect(r.status).toBe(202);
    const id = (r.body as Envelope<{ report_id: string }>).data.report_id;
    expect(get(s, `/backtests/${id}`).status).toBe(409);
    const seen: number[] = [];
    for (let i = 0; i < 4; i++) {
      const list = (get(s, '/backtests').body as Envelope<BacktestListItem[]>).data;
      seen.push(list.find((b) => b.report_id === id)!.seeds_done);
    }
    expect(seen).toEqual([2, 4, 6, 8]);
    const done = get(s, `/backtests/${id}`);
    expect(done.status).toBe(200);
    expect((done.body as Envelope<BacktestReport>).data.status).toBe('completed');
    expect((done.body as Envelope<BacktestReport>).data.seeds).toHaveLength(8);
  });
  it('keeps strategy switches and refuses commands on stored runs', () => {
    const s = new FixtureSession(7);
    expect(post(s, '/runs/current/strategies/orb_long', { enabled: false }).status).toBe(202);
    const list = (get(s, '/runs/current/strategies').body as Envelope<StrategyInfo[]>).data;
    expect(list.find((x) => x.id === 'orb_long')!.enabled).toBe(false);
    expect(post(s, '/runs/run_p4c8e2a7b1d3/kill-switch', { engage: true }).status).toBe(403);
    expect(post(s, '/runs/current/strategies/nope', { enabled: false }).status).toBe(404);
  });
  it('serves the empty variant of the evaluation reads', () => {
    const s = new FixtureSession(7);
    expect(
      (get(s, '/runs/current/evaluation', 'empty').body as Envelope<{ overall: { trades: number } }>).data.overall
        .trades,
    ).toBe(0);
    expect((get(s, '/runs/current/evaluation/calibration', 'empty').body as Envelope<{ n: number }>).data.n).toBe(0);
  });
});
