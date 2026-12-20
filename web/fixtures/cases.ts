/**
 * The case library in fixture form (WP-46c): `GET /cases` (paged, `meta.total`), `GET /cases/{id}` and
 * `POST /cases/{id}/run` (to the end, or paused as the active run). A dozen cases from six groups, one unit case, one
 * long title and one case that fails an expectation, so every state of the Examples tab has data. Deterministic.
 */
import type { CaseExpect, CaseFile, CaseListItem, CaseResult, CaseRunSpec, ExpectResult } from '../src/lib/types.ts';
import type { FixtureRequest, FixtureResponse } from './routes.ts';

interface FixtureCase {
  item: Omit<CaseListItem, 'last_passed'>;
  file: CaseFile;
  /** Observed values per expectation (same order); a key that differs from the expected makes it fail. */
  observed: Record<string, unknown>[];
  hash: string;
}

const path = (symbol: number, waypoints: number[][], extra: Record<string, unknown> = {}) => ({
  type: 'path',
  symbol,
  day_offset: 0,
  waypoints,
  noise: 0,
  ...extra,
});
const order = (minute: number, symbol: number, stop = 49) => ({
  day_offset: 0,
  minute,
  command: {
    type: 'manual_order',
    symbol,
    side: 'buy',
    qty: 100,
    kind: { type: 'market' },
    stop_px: stop,
    client_ref: null,
  },
});

function runSpec(
  o: Omit<Partial<CaseRunSpec>, 'commands'> & { scripts?: unknown[]; commands?: unknown[] },
): CaseRunSpec {
  const { scripts = [], commands = [], ...rest } = o;
  return {
    seed: 7,
    sessions: 1,
    burn_in_sessions: 0,
    preset: 'exercise',
    market_preset: null,
    start_day: null,
    starting_cash: null,
    market: { universe_size: 12, scripts } as never,
    policy: null,
    strategies: null,
    siddhi: null,
    screener: null,
    set: {} as never,
    enable_only: [],
    commands: commands as never,
    ...rest,
  };
}

function mk(
  id: string,
  title: string,
  shows: string,
  run: CaseRunSpec | null,
  expect: CaseExpect[],
  observed: Record<string, unknown>[],
  extra: Partial<CaseFile> = {},
): FixtureCase {
  const group = id.split('.')[0]!;
  const level = extra.level ?? 'run';
  const covers = extra.covers ?? [`topic:${id.replace('.', ':')}`];
  let h = 2166136261;
  for (const c of id) h = Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0;
  return {
    item: { id, title, group, shows, level, covers, has_control: !!extra.control },
    file: {
      id,
      title,
      shows,
      level,
      covers,
      run,
      control: extra.control ?? null,
      expect,
      explain: extra.explain ?? { setup: '', text: '' },
      unit: extra.unit ?? null,
      why_unit: extra.why_unit ?? null,
    },
    observed,
    hash: h.toString(16).padStart(8, '0').repeat(8),
  };
}

const STOP_GAP = mk(
  'fill.stop_gap',
  'A stop gapped through after a halt fills at the reopening bar’s open, far below the stop',
  'docs/10-paper-execution.md#33-stop-stop-loss-sell-at-s',
  runSpec({
    scripts: [
      path(3, [
        [0, 50],
        [62, 50],
        [70, 47],
        [390, 47],
      ]),
      { type: 'halt', symbol: 3, day_offset: 0, minute: 60, minutes: 15 },
    ],
    commands: [order(30, 3)],
    set: { 'policy.max_data_age_s': 3600 } as never,
  }),
  [
    {
      kind: 'fill',
      note: 'after the halt the bar opens below the stop: the gap rule fills at the open, about 4 % below the stop',
      minute: 77,
      px: 47,
      qty: 100,
      role: 'stop_loss',
      slippage_bps: 408.163265306,
      symbol: 3,
    },
    {
      kind: 'order',
      note: 'the protective stop is held, becomes new when the entry fills, then fills',
      role: 'stop_loss',
      statuses: ['held', 'new', 'filled'],
      symbol: 3,
    },
  ],
  [
    { minute: 77, px: 47, qty: 100, role: 'stop_loss', slippage_bps: 408.1632653061224, symbol: 3 },
    { role: 'stop_loss', statuses: ['held', 'new', 'filled'], symbol: 3 },
  ],
  {
    explain: {
      setup:
        'Symbol 3 is flat at $50.00; it is halted from 10:30 to 10:45 while the path falls to $47.00. A position of 100 shares bought at 10:00 has its stop at $49.00.',
      text: 'On the first bar after the halt the open is $47.00, at or below the stop: the gap rule fills at max(l, o − half − imp), far below the $49.00 stop.',
    },
  },
);

const LIMIT_TOUCHED = mk(
  'fill.limit_touched',
  'A limit buy touched but not traded through is not filled',
  'docs/10-paper-execution.md#32-limit',
  runSpec({
    scripts: [
      path(3, [
        [0, 50],
        [40, 49.5],
        [390, 50.2],
      ]),
    ],
    commands: [],
  }),
  [
    {
      kind: 'order',
      note: 'a touch is not a fill: the low equals the limit, so the order expires unfilled',
      status: 'expired',
      symbol: 3,
    },
  ],
  // Fails on purpose (the fixture shows a "not met" row).
  [{ status: 'filled', symbol: 3 }],
);

const DAILY_LOSS = mk(
  'risk.daily_loss_limit',
  'DailyLossLimit: a new entry is refused once today’s loss reaches the limit',
  'docs/09-allocation-and-risk.md#5-the-risk-gate',
  runSpec({
    scripts: [
      path(5, [
        [0, 40],
        [120, 37],
        [390, 37],
      ]),
    ],
    commands: [order(30, 5, 39), order(150, 5, 36)],
  }),
  [
    {
      kind: 'decision',
      note: 'the second entry is rejected by daily_loss_limit, value above the limit',
      approved: false,
      code: 'daily_loss_limit',
      value: { min: 0.01 },
      limit: 0.01,
      minute: 150,
    },
  ],
  [{ approved: false, code: 'daily_loss_limit', value: 0.0153, limit: 0.01, minute: 150 }],
  {
    control: { set: { 'policy.daily_loss_limit': 0.05 } },
    explain: {
      setup: 'Symbol 5 falls from $40 to $37 after a bought position; a second order comes at 12:00.',
      text: 'Today’s loss is 1.53 % of equity, above the 1 % limit: the gate refuses the second entry.',
    },
  },
);

const ORB_TARGET = mk(
  'playbook.orb_target',
  'ORB: the opening-range breakout forms and reaches its target',
  'docs/08-strategies-and-plans.md#41-orb_long',
  runSpec({
    scripts: [
      path(3, [
        [0, 50],
        [30, 50.4],
        [90, 53],
        [390, 53],
      ]),
    ],
    enable_only: ['orb_long'],
    preset: null,
  }),
  [
    { kind: 'plan', note: 'the plan is made after the opening range', strategy: 'orb_long', symbol: 3 },
    { kind: 'trade', note: 'the trade exits at the target', exit: 'target', r: { min: 1.3, max: 2.2 } },
  ],
  [
    { strategy: 'orb_long', symbol: 3, minute: 31 },
    { exit: 'target', r: 1.98 },
  ],
);

const HALTED = mk(
  'abstain.halted',
  'Halted: a halted symbol makes every playbook of the bucket abstain',
  'docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal',
  runSpec({ scripts: [{ type: 'halt', symbol: 3, day_offset: 0, minute: 30, minutes: 20 }] }),
  [{ kind: 'abstention', note: 'row 1 of the common rules: halted', code: 'halted', symbol: 3, count: { min: 1 } }],
  [{ code: 'halted', symbol: 3 }],
);

const SIZING_ZERO = mk(
  'sizing.zero',
  'Zero: a plan whose every bound rounds to zero shares is not sized',
  'docs/09-allocation-and-risk.md#4-sizing',
  null,
  [{ kind: 'unit', note: 'the binding bound is zero and the quantity is 0', binding: 'zero', qty: 0 }],
  [{ binding: 'zero', qty: 0 }],
  {
    level: 'unit',
    unit: 'sizing_zero',
    why_unit: 'No configuration reaches a zero bound without also failing an earlier check.',
  },
);

const LONG = mk(
  'market.day_type_plunge_recover',
  'Plunge and recover: the day-type posterior moves from trend down to plunge-recover through a long session with a scripted V shape on the benchmark and three symbols that follow it',
  'docs/05-mock-market.md#5-day-types',
  runSpec({ scripts: [{ type: 'force', symbol: 4, day_offset: 0, day_type: 'plunge_recover', episode: null }] }),
  [
    {
      kind: 'day_type',
      note: 'by 13:00 the posterior of plunge_recover is above 0.5',
      state: 'plunge_recover',
      p: { min: 0.5 },
      minute: 210,
    },
  ],
  [{ state: 'plunge_recover', p: 0.71, minute: 210 }],
);

const MORE = ['bracket', 'cancel', 'expiry'].map((n) =>
  mk(
    `order.${n}`,
    `Order life cycle: ${n}`,
    'docs/10-paper-execution.md#2-orders',
    runSpec({
      scripts: [
        path(3, [
          [0, 50],
          [390, 50],
        ]),
      ],
      commands: [order(30, 3)],
    }),
    [{ kind: 'order', note: `the ${n} rule of docs/10`, symbol: 3 }],
    [{ symbol: 3 }],
  ),
);

export const FIXTURE_CASES: FixtureCase[] = [
  HALTED,
  STOP_GAP,
  LIMIT_TOUCHED,
  LONG,
  ...MORE,
  ORB_TARGET,
  DAILY_LOSS,
  SIZING_ZERO,
];

/** Pass or fail of the last run of each case in this fixture session. */
const lastPassed = new Map<string, boolean>();
const lastResult = new Map<string, CaseResult>();

/** The result of running a case: each expectation compared with its observed values. */
export function caseResult(c: FixtureCase): CaseResult {
  const expectations: ExpectResult[] = c.file.expect.map((e, i) => {
    const expected: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(e)) if (!['kind', 'note', 'run', 'count'].includes(k)) expected[k] = v;
    const observed = c.observed[i] ?? {};
    const passed = Object.entries(expected).every(([k, v]) => {
      const o = observed[k];
      if (v !== null && typeof v === 'object' && !Array.isArray(v) && ('min' in v || 'max' in v)) {
        const r = v as { min?: number; max?: number };
        return typeof o === 'number' && o >= (r.min ?? -Infinity) && o <= (r.max ?? Infinity);
      }
      if (typeof v === 'number') return typeof o === 'number' && Math.abs(o - v) <= 5e-7 * Math.max(1, Math.abs(v));
      return JSON.stringify(o) === JSON.stringify(v);
    });
    const obs: Record<string, unknown> = {};
    for (const k of Object.keys(expected)) if (k in observed) obs[k] = observed[k];
    return {
      kind: e.kind,
      run: e.run ?? 'main',
      note: e.note,
      passed,
      matched: passed ? 1 : 0,
      count: e.count ?? { min: 1 },
      expected,
      observed: obs,
    };
  });
  const run = c.file.level === 'unit' ? 'unit' : 'main';
  const hashes: Record<string, string> = { [run]: c.hash };
  if (c.file.control) hashes.control = c.hash.split('').reverse().join('');
  const passed = expectations.every((e) => e.passed);
  return {
    id: c.item.id,
    passed,
    expectations,
    hashes,
    stored_hashes: { ...hashes },
    hash_ok: true,
    elapsed_ms: 180 + (c.item.id.length % 7) * 23,
    error: null,
    worked:
      c.file.level === 'unit'
        ? {
            bounds: { risk: 12, kelly: 40, cash: 300, position_cap: 80, liquidity: 55, bucket: 0 },
            binding: 'zero',
            qty: 0,
          }
        : null,
  };
}

export interface CaseHelpers {
  ok: <T>(data: T, status?: number) => FixtureResponse;
  fail: (code: 'not_found' | 'unprocessable' | 'conflict', message: string) => FixtureResponse;
  page: <T>(xs: readonly T[], q: URLSearchParams, newestFirst?: boolean) => T[];
  /** Makes the fixture's active run carry a case (the paused case run); returns its id. */
  startPaused: (id: string, symbol: number | null) => string;
  /** Stores a finished case run (label `case: <id>`, or `… (control)`); returns its id. */
  storeRun: (id: string, symbol: number | null, control: boolean) => string;
}

/** Handles `/cases…`; null when the path is not a case route. */
export function casesRoute(r: FixtureRequest, h: CaseHelpers): FixtureResponse | null {
  if (r.path === '/cases' && r.method === 'GET') {
    const group = r.query.get('group');
    const items = FIXTURE_CASES.filter((c) => !group || c.item.group === group)
      .map((c) => ({ ...c.item, last_passed: lastPassed.get(c.item.id) ?? null }))
      .sort((a, b) => a.id.localeCompare(b.id));
    return h.ok(r.variant === 'empty' ? [] : h.page(items, r.query, false));
  }
  const m = /^\/cases\/([^/]+)(\/run)?$/.exec(r.path);
  if (!m) return null;
  const c = FIXTURE_CASES.find((x) => x.item.id === decodeURIComponent(m[1]!));
  if (!c) return h.fail('not_found', `no case ${m[1]}`);
  if (!m[2] && r.method === 'GET')
    return h.ok({
      id: c.item.id,
      group: c.item.group,
      file: `id = "${c.item.id}"\ntitle = "${c.item.title}"\n`,
      case: c.file,
      expectations: c.file.expect,
      stored_hashes: caseResult(c).stored_hashes,
      last: lastResult.get(c.item.id) ?? null,
    });
  if (m[2] && r.method === 'POST') {
    const paused = (r.body as { paused?: boolean } | undefined)?.paused === true;
    if (paused) {
      if (c.file.level === 'unit')
        return h.fail('unprocessable', `case ${c.item.id} is a unit case: it has no run to step through`);
      const runId = h.startPaused(c.item.id, symbolOf(c));
      return h.ok({ case_id: c.item.id, run_id: runId, control_run_id: null, paused: true, result: null }, 201);
    }
    const res = caseResult(c);
    lastPassed.set(c.item.id, res.passed);
    lastResult.set(c.item.id, res);
    const unit = c.file.level === 'unit';
    const runId = unit ? null : h.storeRun(c.item.id, symbolOf(c), false);
    const controlId = !unit && c.file.control ? h.storeRun(c.item.id, symbolOf(c), true) : null;
    return h.ok(
      {
        case_id: c.item.id,
        run_id: runId,
        control_run_id: controlId,
        paused: false,
        result: res,
      },
      201,
    );
  }
  return null;
}

/** The scripted symbol of a fixture case. */
function symbolOf(c: FixtureCase): number | null {
  const scripts = (c.file.run?.market as { scripts?: { symbol?: number }[] } | undefined)?.scripts ?? [];
  return scripts.find((x) => typeof x.symbol === 'number')?.symbol ?? null;
}

/** Forget the last results (the fixture reset). */
export function resetCases(): void {
  lastPassed.clear();
  lastResult.clear();
}
