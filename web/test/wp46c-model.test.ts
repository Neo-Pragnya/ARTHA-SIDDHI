import { afterEach, describe, expect, it } from 'vitest';
import {
  isCurrentRunRead,
  knowledge,
  NO_RUN_TTL_MS,
  noteActive,
  noteMeta,
  noteNone,
  resetActiveRun,
  startsRun,
} from '../src/lib/active-run.ts';
import { caseOfLabel, scriptedSymbolOf } from '../src/lib/adapt/cases.ts';
import { NULL_MARKET_NOTICE, SYNTHETIC_NOTICE, splitNullMarket } from '../src/lib/notice.ts';
import { pageState } from '../src/lib/paged.ts';
import type { CaseFile, CaseListItem, CaseResult, Envelope, Meta } from '../src/lib/types.ts';
import {
  caseScreenLinks,
  commandText,
  countText,
  decisiveMoment,
  docsUrl,
  examplesUrl,
  expectationRows,
  fieldAgrees,
  groupCases,
  hashRows,
  minuteClock,
  neighbour,
  nextStep,
  resultLine,
  scriptedSymbol,
  scriptLines,
  scriptText,
  searchCases,
  valueText,
} from '../src/pages/lab/examples/model.ts';
import {
  defaultOf,
  distance,
  metricFormat,
  metricRows,
  nearKeys,
  parsePair,
  parseValue,
  seedRows,
  sweepRows,
  trialsNote,
  validateMethods,
} from '../src/pages/lab/methods/model.ts';
import { validateBacktest } from '../src/pages/lab/model.ts';
import { calibrationFacts } from '../src/ui/evidence/calibration.ts';
import { caseFilter } from '../src/ui/shell/caseScope.ts';
import { footerText } from '../src/ui/table/model.ts';

// ─────────────────────────── the active-run gate (404s for /runs/current) ───────────────────────────

describe('active-run gate', () => {
  afterEach(() => resetActiveRun());
  const BASE = '/api/v1';
  it('recognises reads of the active run and requests that start one', () => {
    expect(isCurrentRunRead('GET', '/api/v1/runs/current', BASE)).toBe(true);
    expect(isCurrentRunRead('GET', '/api/v1/runs/current/clock', BASE)).toBe(true);
    expect(isCurrentRunRead('GET', '/api/v1/runs/current?x=1', BASE)).toBe(true);
    expect(isCurrentRunRead('POST', '/api/v1/runs/current/clock', BASE)).toBe(false);
    expect(isCurrentRunRead('GET', '/api/v1/runs/run_abc/clock', BASE)).toBe(false);
    expect(isCurrentRunRead('GET', '/api/v1/runs/currently', BASE)).toBe(false);
    expect(startsRun('POST', '/api/v1/runs', BASE)).toBe(true);
    expect(startsRun('POST', '/api/v1/cases/fill.stop_gap/run', BASE)).toBe(true);
    expect(startsRun('GET', '/api/v1/runs', BASE)).toBe(false);
  });
  it('asks /meta first, answers locally while no run is active, and asks again after the TTL', () => {
    expect(knowledge(0)).toBe('unknown');
    noteMeta(null, 1000);
    expect(knowledge(1000 + NO_RUN_TTL_MS)).toBe('none');
    expect(knowledge(1001 + NO_RUN_TTL_MS)).toBe('unknown');
    noteMeta({ run_id: 'run_x' }, 2000);
    expect(knowledge(10_000_000)).toBe('active');
    noteNone(3000);
    expect(knowledge(3000)).toBe('none');
    noteActive(3001);
    expect(knowledge(3001)).toBe('active');
  });
});

// ─────────────────────────── paging ───────────────────────────

const meta = (total: number | null): Meta => ({
  as_of: '2025-01-02T14:30:00.000Z',
  clock: null,
  mode: 'paper',
  next_cursor: null,
  run_id: null,
  synthetic: true,
  total,
});
const env = <T>(data: T[], total: number | null): Envelope<T[]> => ({ data, meta: meta(total) });

describe('paged lists', () => {
  it('joins pages and offers the next offset until the total is loaded', () => {
    const p1 = env([1, 2, 3], 7);
    expect(pageState([p1], 3)).toEqual({ items: [1, 2, 3], total: 7, nextOffset: 3 });
    const p2 = env([4, 5, 6], 7);
    const p3 = env([7], 7);
    expect(pageState([p1, p2, p3], 3)).toEqual({ items: [1, 2, 3, 4, 5, 6, 7], total: 7, nextOffset: null });
  });
  it('without a total, a full page means there may be more', () => {
    expect(pageState([env([1, 2], null)], 2).nextOffset).toBe(2);
    expect(pageState([env([1], null)], 2).nextOffset).toBeNull();
    expect(pageState([env([], 5)], 2).nextOffset).toBeNull();
  });
  it('the footer counts against the whole server list', () => {
    expect(footerText(50, 120, 120, null)).toBe('Showing 50 of 120');
    expect(footerText(50, 500, 500, 1234)).toBe('Showing 50 of 1,234 (500 loaded)');
    expect(footerText(10, 10, 500, 1234)).toBe('Showing 10 of 10 (filtered from 500 loaded of 1,234)');
    expect(footerText(10, 10, 300, 300)).toBe('Showing 10 of 10 (filtered from 300)');
  });
});

// ─────────────────────────── cases ───────────────────────────

const item = (id: string, extra: Partial<CaseListItem> = {}): CaseListItem => ({
  id,
  title: `Title of ${id}`,
  group: id.split('.')[0]!,
  shows: 'docs/10-paper-execution.md#33-stop',
  level: 'run',
  covers: [`topic:${id}`],
  has_control: false,
  last_passed: null,
  ...extra,
});

const FILE: CaseFile = {
  id: 'fill.stop_gap',
  title: 'A stop gapped through',
  shows: 'docs/10-paper-execution.md#33-stop-stop-loss-sell-at-s',
  level: 'run',
  covers: ['topic:fill:stop_gap'],
  run: {
    seed: 7,
    sessions: 1,
    burn_in_sessions: 0,
    preset: 'exercise',
    market_preset: null,
    start_day: null,
    starting_cash: null,
    market: {
      universe_size: 12,
      scripts: [
        {
          type: 'path',
          symbol: 3,
          day_offset: 0,
          waypoints: [
            [0, 50],
            [62, 50],
            [70, 47],
            [390, 47],
          ],
        },
        { type: 'halt', symbol: 3, day_offset: 0, minute: 60, minutes: 15 },
      ],
    } as never,
    policy: null,
    strategies: null,
    siddhi: null,
    screener: null,
    set: { 'policy.max_data_age_s': 3600 } as never,
    enable_only: [],
    commands: [
      {
        day_offset: 0,
        minute: 30,
        command: {
          type: 'manual_order',
          symbol: 3,
          side: 'buy',
          qty: 100,
          kind: { type: 'market' },
          stop_px: 49,
          client_ref: null,
        },
      },
    ],
  },
  control: null,
  expect: [
    { kind: 'fill', note: 'gap fill', minute: 77, px: 47, symbol: 3 },
    { kind: 'order', note: 'held then filled', role: 'stop_loss' },
  ],
  explain: { setup: 'setup', text: 'why' },
  unit: null,
  why_unit: null,
};

const RESULT: CaseResult = {
  id: 'fill.stop_gap',
  passed: false,
  expectations: [
    {
      kind: 'fill',
      run: 'main',
      note: 'gap fill',
      passed: true,
      matched: 1,
      count: { min: 1 },
      expected: { minute: 77, px: 47, slippage_bps: 408.163265306, r: { min: -1.6, max: -1.3 } },
      observed: { minute: 77, px: 47, slippage_bps: 408.1632653061224, r: -1.42 },
    },
    {
      kind: 'order',
      run: 'control',
      note: 'held then filled',
      passed: false,
      matched: 0,
      count: 2,
      expected: { status: 'expired', statuses: ['held', 'new'] },
      observed: { status: 'filled', statuses: ['held', 'new'] },
    },
  ],
  hashes: { main: 'a'.repeat(64), control: 'b'.repeat(64) },
  stored_hashes: { main: 'a'.repeat(64), control: 'c'.repeat(64) },
  hash_ok: false,
  elapsed_ms: 209,
  error: null,
  worked: null,
};

describe('case labels and the CASE mark', () => {
  it('reads the case id from a run label, with or without a preset prefix', () => {
    expect(caseOfLabel('case: fill.stop_gap')).toEqual({ id: 'fill.stop_gap', control: false });
    expect(caseOfLabel('exercise: case: risk.daily_loss_limit (control)')).toEqual({
      id: 'risk.daily_loss_limit',
      control: true,
    });
    expect(caseOfLabel('Baseline paper')).toBeNull();
    expect(caseOfLabel(null)).toBeNull();
    expect(caseOfLabel('my case: notes')).toBeNull();
  });
  it('finds the scripted symbol and the screens filtered to it', () => {
    expect(
      scriptedSymbolOf([
        { type: 'stress_gap', day_offset: 0 },
        { type: 'halt', symbol: 5 },
      ]),
    ).toBe(5);
    expect(scriptedSymbolOf([])).toBeNull();
    expect(caseFilter('plans', 'ZVOM')).toEqual({ day: 'all', q: 'ZVOM' });
    expect(caseFilter('portfolio', 'ZVOM')).toEqual({ pq: 'ZVOM', lq: 'ZVOM' });
    expect(caseFilter('evaluation', 'ZVOM')).toEqual({});
    expect(caseFilter('orders', null)).toEqual({});
    expect(caseScreenLinks('ZVOM', 'run_abc')).toEqual({
      desk: '/?run=run_abc&sel=ZVOM',
      plans: '/plans?run=run_abc&day=all&q=ZVOM',
      orders: '/orders?run=run_abc&q=ZVOM',
      portfolio: '/portfolio?run=run_abc&pq=ZVOM&lq=ZVOM',
    });
    expect(caseScreenLinks(null, null).desk).toBe('/');
  });
});

describe('case list: search, groups, keyboard order', () => {
  const items = [
    item('risk.halted'),
    item('fill.stop_gap', { last_passed: true }),
    item('fill.market', { last_passed: false }),
    item('abstain.halted', { title: 'Halted: every playbook abstains' }),
  ];
  it('searches every word over id, title, covers and the rule', () => {
    expect(searchCases(items, 'halted').map((c) => c.id)).toEqual(['risk.halted', 'abstain.halted']);
    expect(searchCases(items, 'HALTED playbook').map((c) => c.id)).toEqual(['abstain.halted']);
    expect(searchCases(items, '  ').length).toBe(4);
    expect(searchCases(items, 'nothing-like-this')).toEqual([]);
  });
  it('groups by name with run and pass counts', () => {
    const g = groupCases(items);
    expect(g.map((x) => x.group)).toEqual(['abstain', 'fill', 'risk']);
    expect(g[1]!.items.map((c) => c.id)).toEqual(['fill.market', 'fill.stop_gap']);
    expect(g[1]).toMatchObject({ run: 2, passed: 1 });
    expect(g[0]!.info).toMatch(/abstention code/);
  });
  it('j/k neighbours in shown order', () => {
    const g = groupCases(items);
    expect(neighbour(g, null, 1)).toBe('abstain.halted');
    expect(neighbour(g, 'abstain.halted', 1)).toBe('fill.market');
    expect(neighbour(g, 'risk.halted', 1)).toBeNull();
    expect(neighbour(g, 'fill.market', -1)).toBe('abstain.halted');
    expect(neighbour([], null, 1)).toBeNull();
  });
});

describe('case page: links and the script in words', () => {
  it('maps a docs path to the docs site route', () => {
    expect(docsUrl('docs/10-paper-execution.md#33-stop')).toBe(
      'http://127.0.0.1:4321/docs/10-paper-execution/#33-stop',
    );
    expect(docsUrl('docs/guides/README.md', 'http://x')).toBe('http://x/docs/guides/');
    expect(examplesUrl('fill')).toBe('http://127.0.0.1:4321/docs/examples/fill/');
  });
  it('minutes since the open as ET wall time', () => {
    expect(minuteClock(0)).toBe('09:30 ET');
    expect(minuteClock(77)).toBe('10:47 ET');
    expect(minuteClock(390)).toBe('16:00 ET');
    expect(minuteClock(-30)).toBe('09:00 ET');
  });
  it('says every script and command in words', () => {
    const lines = scriptLines(FILE.run);
    expect(lines).toEqual([
      'Seed 7, 1 session, 12 symbols, burn-in 0.',
      'Preset exercise.',
      'Price path on symbol 3, session 1: 50.00 at 09:30 ET → 50.00 at 10:32 ET → 47.00 at 10:40 ET → 47.00 at 16:00 ET, no noise.',
      'Halt on symbol 3, session 1, at 10:30 ET for 15 minutes.',
      '10:00 ET, session 1: manual buy of 100 shares of symbol 3 at market, protective stop 49.00.',
      'Every playbook disabled.',
      'Set policy.max_data_age_s = 3600.',
    ]);
    expect(scriptText({ type: 'spread', symbol: 1, day_offset: 1, bps: 40 })).toBe(
      'Spread on symbol 1, session 2: 40.0 bps.',
    );
    expect(scriptText({ type: 'stale', symbol: 2, day_offset: 0, from_minute: 60, minutes: 10 })).toBe(
      'No bars for symbol 2, session 1, from 10:30 ET for 10 minutes.',
    );
    expect(scriptText({ type: 'stress_gap', day_offset: 2 })).toBe(
      'Stress gap: every symbol gaps at the open of session 3.',
    );
    expect(commandText({ day_offset: 0, minute: 60, command: { type: 'kill_switch', engage: false } })).toBe(
      '10:30 ET, session 1: re-arm the kill switch.',
    );
    expect(commandText({ day_offset: 0, minute: 40, command: { type: 'close_position', symbol: 3 } })).toBe(
      '10:10 ET, session 1: close the position in symbol 3.',
    );
    expect(scriptLines(null)).toEqual([]);
    expect(scriptedSymbol(FILE.run)).toBe(3);
  });
});

describe('expectations: matchers, met or not, observed values', () => {
  it('matchers in words', () => {
    expect(valueText(408.1632653061224)).toBe('408.163265');
    expect(valueText(-1.5)).toBe('−1.5');
    expect(valueText({ min: -1.6, max: -1.3 })).toBe('−1.6 to −1.3');
    expect(valueText({ min: 1 })).toBe('≥ 1');
    expect(valueText({ one_of: ['stop', 'target'] })).toBe('one of stop, target');
    expect(valueText({ approx: 2, tol: 0.1 })).toBe('≈ 2 ± 0.1');
    expect(valueText({ absent: true })).toBe('absent');
    expect(valueText(['held', 'new'])).toBe('[held, new]');
    expect(valueText(null)).toBe('—');
    expect(countText(undefined)).toBe('at least 1');
    expect(countText(0)).toBe('exactly 0');
    expect(countText({ max: 0 })).toBe('none');
    expect(countText({ min: 2, max: 5 })).toBe('2 to 5');
  });
  it('judges the matchers it can and leaves the rest to the server', () => {
    expect(fieldAgrees(408.163265306, 408.1632653061224)).toBe(true);
    expect(fieldAgrees(47, 47.01)).toBe(false);
    expect(fieldAgrees({ min: -1.6, max: -1.3 }, -1.42)).toBe(true);
    expect(fieldAgrees({ min: -1.6, max: -1.3 }, -1.0)).toBe(false);
    expect(fieldAgrees({ one_of: ['a', 'b'] }, 'b')).toBe(true);
    expect(fieldAgrees('expired', 'filled')).toBe(false);
    expect(fieldAgrees({ contains: 'x' }, 'xyz')).toBeNull();
  });
  it('rows, result line and hashes', () => {
    const rows = expectationRows(RESULT);
    expect(rows[0]).toMatchObject({ passed: true, countLine: '1 row matched · required at least 1' });
    expect(rows[0]!.fields.find((f) => f.key === 'slippage_bps')).toMatchObject({ agrees: true });
    expect(rows[1]).toMatchObject({ passed: false, run: 'control', countLine: '0 rows matched · required exactly 2' });
    expect(rows[1]!.fields[0]).toEqual({ key: 'status', expected: 'expired', observed: 'filled', agrees: false });
    expect(resultLine(RESULT)).toBe('FAIL · 1 of 2 expectations met · output hash differs · 209 ms');
    expect(hashRows(RESULT)).toEqual([
      { run: 'control', hash: 'b'.repeat(16), stored: 'c'.repeat(16), equal: false },
      { run: 'main', hash: 'a'.repeat(16), stored: 'a'.repeat(16), equal: true },
    ]);
  });
});

describe('the decisive moment and the steps to it', () => {
  it('takes the first main-run expectation that names a minute', () => {
    expect(decisiveMoment(FILE, RESULT)).toEqual({ dayOffset: 0, minute: 77, symbol: 3, from: 'fill' });
    expect(decisiveMoment(FILE, null)).toEqual({ dayOffset: 0, minute: 77, symbol: 3, from: 'fill' });
    expect(decisiveMoment({ ...FILE, expect: [{ kind: 'trade', note: 'n' }] }, null)).toBeNull();
  });
  const at = (session: 'pre' | 'regular' | 'post' | 'closed', minute: number | null, done = 0) => ({
    session,
    minute_of_session: minute,
    sessions_done: done,
    status: 'paused' as const,
  });
  it('steps from a run not started to just after the minute (measured step sizes)', () => {
    const m = { dayOffset: 0, minute: 77 };
    expect(nextStep(at('closed', null), m)).toBe('bucket');
    expect(nextStep(at('pre', null), m)).toBe('bucket');
    expect(nextStep(at('regular', 0), m)).toBe('scan');
    expect(nextStep(at('regular', 75), m)).toBe('minute');
    expect(nextStep(at('regular', 78), m)).toBeNull();
    expect(nextStep(at('post', null, 1), m)).toBeNull();
    expect(nextStep({ ...at('regular', 10), status: 'completed' }, m)).toBeNull();
  });
  it('finishes earlier sessions first', () => {
    const m = { dayOffset: 1, minute: 30 };
    expect(nextStep(at('regular', 0, 0), m)).toBe('session');
    expect(nextStep(at('post', null, 1), m)).toBe('bucket');
    expect(nextStep(at('regular', 0, 1), m)).toBe('scan');
    expect(nextStep(at('regular', 0, 2), m)).toBeNull();
  });
  it('without a moment, Step through stops at the first open', () => {
    const none = { dayOffset: 0, minute: -1 };
    expect(nextStep(at('regular', 0), none)).toBeNull();
  });
});

// ─────────────────────────── overrides, sweeps, comparison ───────────────────────────

const KEYS = [
  { key: 'policy.max_open_positions', value: 8 },
  { key: 'policy.max_open_risk', value: 0.03 },
  { key: 'policy.kelly', value: true },
  { key: 'market.scripts', value: [] },
  { key: 'market.future_splice', value: null },
  { key: 'start_day', value: '2025-01-02' },
  { key: 'strategies.orb_long.params.target_r', value: 2 },
];

describe('overrides and sweeps', () => {
  it('near keys for a typo', () => {
    expect(distance('kitten', 'sitting')).toBe(3);
    expect(
      nearKeys(
        'policy.max_open_postions',
        KEYS.map((k) => k.key),
        2,
      ),
    ).toEqual(['policy.max_open_positions', 'policy.max_open_risk']);
  });
  it('a playbook field without params, as the server accepts', () => {
    const m = new Map(KEYS.map((k) => [k.key, k.value]));
    expect(defaultOf('strategies.orb_long.target_r', m)).toEqual({ known: true, value: 2 });
    expect(defaultOf('strategies.orb_long.nope', m).known).toBe(false);
  });
  it('typed values from the default', () => {
    expect(parseValue('3', 8)).toEqual({ value: 3 });
    expect(parseValue('x', 8)).toEqual({ error: 'A number (the default is 8).' });
    expect(parseValue('false', true)).toEqual({ value: false });
    expect(parseValue('no', true)).toEqual({ error: 'true or false.' });
    expect(parseValue('2025-03-03', '2025-01-02')).toEqual({ value: '2025-03-03' });
    expect(parseValue('[1, 2]', [])).toEqual({ value: [1, 2] });
    expect(parseValue('[1,', [])).toHaveProperty('error');
    expect(parseValue('12', null)).toEqual({ value: 12 });
    expect(parseValue('', 1)).toEqual({ error: 'A value is needed.' });
  });
  it('validates rows into set and sweep, with the grid size', () => {
    const r = validateMethods(
      [
        { key: 'policy.max_open_positions', value: '1' },
        { key: '', value: '' },
      ],
      [
        { key: 'strategies.orb_long.target_r', values: '1.5, 2.5' },
        { key: 'policy.kelly', values: 'true,false' },
      ],
      KEYS,
    );
    expect(r.ok).toBe(true);
    expect(r.set).toEqual({ 'policy.max_open_positions': 1 });
    expect(r.sweep).toEqual({ 'strategies.orb_long.target_r': [1.5, 2.5], 'policy.kelly': [true, false] });
    expect(r.points).toBe(4);
  });
  it('refuses unknown, unsettable, repeated keys, single values, duplicates and too big a grid', () => {
    const r = validateMethods(
      [
        { key: 'policy.max_open_postions', value: '1' },
        { key: 'seed', value: '3' },
        { key: 'policy.max_open_risk', value: 'lots' },
      ],
      [
        { key: 'policy.max_open_risk', values: '0.01,0.02' },
        { key: 'policy.max_open_positions', values: '1' },
        { key: 'strategies.orb_long.target_r', values: '2, 2' },
      ],
      KEYS,
    );
    expect(r.ok).toBe(false);
    expect(r.errors.overrides[0]?.key).toMatch(/^Unknown key; did you mean policy\.max_open_positions/);
    expect(r.errors.overrides[1]?.key).toBe('seed cannot be set.');
    expect(r.errors.overrides[2]?.value).toMatch(/A number/);
    expect(r.errors.sweeps[0]?.key).toBe('This key is already given.');
    expect(r.errors.sweeps[1]?.values).toBe('Two or more values, separated by commas.');
    expect(r.errors.sweeps[2]?.values).toBe('Each value once.');
    const big = validateMethods(
      [],
      [
        { key: 'policy.max_open_positions', values: '1,2,3,4,5,6,7,8,9' },
        { key: 'policy.max_open_risk', values: '0.01,0.02,0.03,0.04,0.05,0.06,0.07,0.08' },
      ],
      KEYS,
    );
    expect(big.points).toBe(72);
    expect(big.errors.grid).toBe('72 grid points; at most 64.');
  });
  it('the backtest form sends market preset and a non-default burn-in', () => {
    const base = { from: '1', count: '2', sessions: '2', label: '', preset: '' as const };
    expect(validateBacktest({ ...base, marketPreset: 'null', burnIn: '0' }, 20).body).toEqual({
      seeds: { from: 1, count: 2 },
      sessions: 2,
      market_preset: 'null',
      burn_in_sessions: 0,
    });
    expect(validateBacktest({ ...base, burnIn: '20' }, 20).body).toEqual({ seeds: { from: 1, count: 2 }, sessions: 2 });
    expect(validateBacktest({ ...base, burnIn: '99' }, 20).errors.burnIn).toMatch(/Between 0 and 60/);
  });
});

describe('sweep table and paired comparison', () => {
  const sw = {
    sweep_id: 'sw_1',
    label: 'probe',
    keys: ['strategies.orb_long.target_r'],
    notice: SYNTHETIC_NOTICE,
    points: [
      {
        report_id: 'bt_a',
        set: [{ key: 'strategies.orb_long.target_r', value: 1.5 }],
        config_hash: 'h',
        trades: 2,
        net_median: 9.760264e-5,
        expectancy_r: null,
        sharpe: null,
        trials: 2,
        dsr: null,
      },
      {
        report_id: 'bt_b',
        set: [{ key: 'strategies.orb_long.target_r', value: 2.5 }],
        config_hash: 'h2',
        trades: 40,
        net_median: -0.0123,
        expectancy_r: -0.05,
        sharpe: 0.4,
        trials: 2,
        dsr: 0.31,
      },
    ],
  };
  it('rows per grid point with n too small where the expectancy is undefined', () => {
    const rows = sweepRows(sw);
    expect(rows[0]).toMatchObject({
      values: { 'strategies.orb_long.target_r': '1.5' },
      net: '+0.01%',
      expectancy: 'n too small',
      dsr: '—',
      trials: '2',
    });
    expect(rows[1]).toMatchObject({ net: '−1.23%', expectancy: '−0.05R', sharpe: '0.40', dsr: '0.31' });
    expect(trialsNote(sw)).toMatch(/^2 grid points; each report's deflated Sharpe counts 2 trials/);
  });
  const cmp = {
    report_a: 'bt_a',
    report_b: 'bt_b',
    paired: true,
    resamples: 2000,
    notice: SYNTHETIC_NOTICE,
    metrics: [
      {
        metric: 'net_return',
        per_seed: [
          { seed: 1, a: 0.01, b: 0.012, diff: 0.002 },
          { seed: 2, a: null, b: 0.0, diff: null },
        ],
        mean_diff: 0.002,
        lo: 0.001,
        hi: 0.003,
        n: 1,
      },
      { metric: 'expectancy_r', per_seed: [], mean_diff: -0.00001, lo: -0.02, hi: 0.01, n: 2 },
      { metric: 'trades', per_seed: [], mean_diff: null, lo: null, hi: null, n: 0 },
    ],
  };
  it('mean difference, interval and whether it excludes zero; rounded zeros without a sign', () => {
    const rows = metricRows(cmp);
    expect(rows[0]).toMatchObject({
      label: 'Net return',
      mean: '+0.20 pp',
      interval: '+0.10 pp to +0.30 pp',
      excludesZero: true,
    });
    expect(rows[1]).toMatchObject({ mean: '0.00R', interval: '−0.02R to +0.01R', excludesZero: false });
    expect(rows[2]).toMatchObject({ mean: '—', interval: 'needs two seeds or more', excludesZero: null });
    expect(seedRows(cmp.metrics[0]!)).toEqual([
      { seed: 1, a: '1.00%', b: '1.20%', diff: '+0.20 pp' },
      { seed: 2, a: '—', b: '0.00%', diff: '—' },
    ]);
    expect(metricFormat('trades').diff(-1.04)).toBe('−1.0');
  });
  it('reads the pair from the URL', () => {
    expect(parsePair('bt_a,bt_b')).toEqual(['bt_a', 'bt_b']);
    expect(parsePair('bt_a,bt_a')).toBeNull();
    expect(parsePair('bt_a')).toBeNull();
    expect(parsePair(null)).toBeNull();
  });
});

// ─────────────────────────── new fields ───────────────────────────

describe('new fields: calibration evidence, p_entry, the null-market notice', () => {
  const plan = {
    outcome: { p_target: { p: 0.41, raw: 0.38, lo: 0.3, hi: 0.5, n: 12, status: 'shrunk' as const }, p_entry: 0.72 },
    evidence: [
      { key: 'calibration.level_delta', value: 0.05, norm: null, weight: 0, missing: false, note: null },
      { key: 'calibration.level_weight', value: 0.6, norm: null, weight: 0, missing: false, note: null },
      { key: 'calibration.level_n', value: 14, norm: null, weight: 0, missing: false, note: null },
    ],
  };
  it('raw → used, the level correction, the playbook offset and P(entry)', () => {
    const f = calibrationFacts(plan as never, { offset_delta: -0.04, offset_weight: 0.5, n: 33 });
    expect(f.map((x) => x.label)).toEqual(['P(target) raw → used', 'Level correction', 'Playbook offset', 'P(entry)']);
    expect(f[0]!.value).toBe('0.38 → 0.41');
    expect(f[1]!.value).toBe('+0.030 (w0 0.60 × δ0 +0.050)');
    expect(f[1]!.note).toMatch(/14 cases/);
    expect(f[2]!.value).toBe('−0.020 (w 0.50 × δ −0.040)');
    expect(f[3]).toMatchObject({ value: '0.72' });
  });
  it('omits what the plan does not carry', () => {
    const f = calibrationFacts({ outcome: { ...plan.outcome, p_entry: null }, evidence: [] } as never, {
      offset_delta: 0,
      offset_weight: 0,
      n: 0,
    });
    expect(f.map((x) => x.label)).toEqual(['P(target) raw → used']);
  });
  it('splits the null-market sentence out of a notice', () => {
    const both = `${SYNTHETIC_NOTICE} ${NULL_MARKET_NOTICE}`;
    expect(splitNullMarket(both)).toEqual({ rest: SYNTHETIC_NOTICE, nullMarket: NULL_MARKET_NOTICE });
    expect(splitNullMarket(SYNTHETIC_NOTICE)).toEqual({ rest: SYNTHETIC_NOTICE, nullMarket: null });
  });
});
