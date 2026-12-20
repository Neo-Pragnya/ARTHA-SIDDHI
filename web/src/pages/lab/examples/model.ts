/**
 * Lab › Examples (docs/12 §6.7, WP-46 §6): pure decisions for the case library — search and grouping, the script in
 * words, matcher and observed-value text, the expectation rows of a result, the decisive moment a case points at, the
 * clock steps that reach it, and the links that open a case's run in the other screens.
 */
import { int, MINUS, num } from '../../../lib/format.ts';
import type {
  CaseExpect,
  CaseFile,
  CaseListItem,
  CaseResult,
  CaseRunSpec,
  ClockState,
  ClockStep,
  ExpectResult,
  Script,
} from '../../../lib/types.ts';

// ─────────────────────────── groups and search ───────────────────────────

/** One sentence per case group (docs/11 §10, WP-46 §4). Unknown groups read without one. */
export const GROUP_INFO: Record<string, string> = {
  abstain: 'One case per abstention code, with the evidence it carries.',
  allocation: 'Plans competing for buckets, cash, open positions and open risk.',
  calibration: 'How a probability map moves from uncalibrated to calibrated, and the playbook offset.',
  evaluation:
    'Expectancy and its interval, the sample-size gate, the deflated Sharpe, the truth report, the null market.',
  fill: 'Every fill rule of the paper broker: market, limit, stop, gaps, halts, partial fills, rounding, impact.',
  ledger: 'Cash entries, settlement, reserved cash and the equity reconciliation.',
  limits: 'Daily loss, drawdown, the kill switch and a stress-gap day.',
  market: 'Day types, regimes, scripted conditions and data faults of the synthetic market.',
  order: 'Order life cycles: brackets, expiry, cancel, time stop, flat by session end, rejections.',
  playbook: 'Each playbook reaching its target, its stop, its time stop, expiring, and each condition rejecting.',
  risk: 'One rejection per risk check, with the value, the comparator and the limit.',
  rules: 'The common rules every proposal passes: cool-down, stop distance, reward to risk.',
  shadow: 'Shadow plans: made, resolved, cooled down, capped, and real plans beside them.',
  sizing: 'One case per sizing bound as the binding bound.',
  time: 'Buckets and the last minutes of the session.',
};

/** Cases whose id, title, covered members or rule link contain every word of `q` (case-insensitive). */
export function searchCases(items: readonly CaseListItem[], q: string): CaseListItem[] {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...items];
  return items.filter((c) => {
    const hay = `${c.id} ${c.title} ${c.covers.join(' ')} ${c.shows} ${c.level}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

export interface CaseGroup {
  group: string;
  info: string | null;
  items: CaseListItem[];
  /** Cases of the group run in this server process, and how many of them passed. */
  run: number;
  passed: number;
}

/** Cases by group, groups and cases sorted by name. */
export function groupCases(items: readonly CaseListItem[]): CaseGroup[] {
  const by = new Map<string, CaseListItem[]>();
  for (const c of items) by.set(c.group, [...(by.get(c.group) ?? []), c]);
  return [...by.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([group, xs]) => {
      const sorted = [...xs].sort((a, b) => a.id.localeCompare(b.id));
      return {
        group,
        info: GROUP_INFO[group] ?? null,
        items: sorted,
        run: sorted.filter((c) => c.last_passed !== null).length,
        passed: sorted.filter((c) => c.last_passed === true).length,
      };
    });
}

/** The case after or before `id` in the shown order (for j/k in the list); null at the ends. */
export function neighbour(groups: readonly CaseGroup[], id: string | null, step: 1 | -1): string | null {
  const ids = groups.flatMap((g) => g.items.map((c) => c.id));
  if (ids.length === 0) return null;
  const i = id === null ? -1 : ids.indexOf(id);
  if (i < 0) return step === 1 ? ids[0]! : ids.at(-1)!;
  return ids[i + step] ?? null;
}

// ─────────────────────────── links to the documentation ───────────────────────────

/** Where `make docs-serve` serves the documentation site (docs/guides/debugging.md). */
export const DOCS_BASE = 'http://127.0.0.1:4321';

/** `docs/10-paper-execution.md#33-stop` → the docs site route `…/docs/10-paper-execution/#33-stop`. */
export function docsUrl(shows: string, base = DOCS_BASE): string {
  const [file = '', hash] = shows.split('#');
  const route = file
    .replace(/^docs\//, '')
    .replace(/(^|\/)(?:index|README)\.md$/, '$1')
    .replace(/\.md$/, '');
  const path = `/docs/${route}${route && !route.endsWith('/') ? '/' : ''}`;
  return `${base}${path}${hash ? `#${hash}` : ''}`;
}

/** The example page of a group (`docs/examples/<group>.md`) on the docs site. */
export const examplesUrl = (group: string, base = DOCS_BASE) => docsUrl(`docs/examples/${group}.md`, base);

// ─────────────────────────── the script in words ───────────────────────────

/** Minutes since 09:30 as an ET wall time: `77` → `10:47 ET`; negative minutes are before the open. */
export function minuteClock(m: number): string {
  const t = 9 * 60 + 30 + Math.round(m);
  const h = Math.floor(t / 60);
  const mm = ((t % 60) + 60) % 60;
  return `${String(h).padStart(2, '0')}:${String(mm).padStart(2, '0')} ET`;
}

const session = (d: number) => `session ${int(d + 1)}`;
const px = (x: unknown) => (typeof x === 'number' ? num(x, 2) : String(x));

/** One market script in words. */
export function scriptText(s: Script | Record<string, unknown>): string {
  const x = s as Record<string, unknown>;
  const sym = `symbol ${String(x.symbol)}`;
  const d = typeof x.day_offset === 'number' ? session(x.day_offset) : '';
  switch (x.type) {
    case 'path': {
      const wps = (x.waypoints as number[][] | undefined) ?? [];
      const line = wps.map(([m = 0, p]) => `${px(p)} at ${minuteClock(m)}`).join(' → ');
      const noise = typeof x.noise === 'number' && x.noise > 0 ? `, noise ${num(x.noise, 2)}` : ', no noise';
      const gap = x.open_gap ? ', opening gap from the previous close' : '';
      return `Price path on ${sym}, ${d}: ${line}${noise}${gap}.`;
    }
    case 'halt':
      return `Halt on ${sym}, ${d}, at ${minuteClock(Number(x.minute))} for ${int(Number(x.minutes))} minutes.`;
    case 'spread':
      return `Spread on ${sym}, ${d}: ${num(Number(x.bps), 1)} bps.`;
    case 'volume':
      return `Volume on ${sym}, ${d}: ${num(Number(x.mult), 2)}× the usual.`;
    case 'stale':
      return `No bars for ${sym}, ${d}, from ${minuteClock(Number(x.from_minute))} for ${int(Number(x.minutes))} minutes.`;
    case 'stress_gap':
      return `Stress gap: every symbol gaps at the open of ${d}.`;
    case 'data_faults':
      return `Data faults at rate ${num(Number(x.rate), 3)} (dropped, duplicated, reordered and invalid bars).`;
    case 'pump_classic':
      return `A pump pattern (pump_classic) on ${sym}${d ? `, ${d}` : ''}.`;
    case 'force': {
      const what = [x.day_type ? `day type ${String(x.day_type)}` : '', x.episode ? `episode ${String(x.episode)}` : '']
        .filter(Boolean)
        .join(' and ');
      return `Forced ${what || 'labels'} on ${sym}, ${d}.`;
    }
    case 'regime_tour':
      return 'Regime tour: the market visits each regime in turn.';
    case 'day_type_gallery':
      return 'Day-type gallery: symbols show each day type.';
    default:
      return `Script ${String(x.type)}: ${JSON.stringify(x)}`;
  }
}

/** One scheduled command in words. */
export function commandText(c: { day_offset: number; minute: number; command: Record<string, unknown> }): string {
  const at = `${minuteClock(c.minute)}, ${session(c.day_offset)}`;
  const k = c.command;
  switch (k.type) {
    case 'manual_order': {
      const kind = k.kind as Record<string, unknown> | undefined;
      const how =
        kind?.type === 'limit'
          ? `limit ${px(kind.px)}`
          : kind?.type === 'stop'
            ? `stop ${px(kind.trigger ?? kind.px)}`
            : kind?.type === 'stop_limit'
              ? `stop-limit ${px(kind.trigger)} / ${px(kind.limit ?? kind.px)}`
              : 'at market';
      const stop = typeof k.stop_px === 'number' ? `, protective stop ${px(k.stop_px)}` : '';
      return `${at}: manual ${String(k.side)} of ${int(Number(k.qty))} shares of symbol ${String(k.symbol)} ${how}${stop}.`;
    }
    case 'cancel_order':
      return `${at}: cancel order ${String(k.order ?? k.order_id ?? '')}.`.replace(' .', '.');
    case 'close_position':
      return `${at}: close the position in symbol ${String(k.symbol)}.`;
    case 'kill_switch':
      return `${at}: ${k.engage ? 'engage' : 're-arm'} the kill switch.`;
    default:
      return `${at}: ${String(k.type)} ${JSON.stringify(k)}.`;
  }
}

/** The `[run]` block in words: the run, the presets, every script, every command and every override. */
export function scriptLines(run: CaseRunSpec | null | undefined): string[] {
  if (!run) return [];
  const out: string[] = [];
  const market = (run.market ?? {}) as Record<string, unknown>;
  const uni = typeof market.universe_size === 'number' ? `, ${int(market.universe_size)} symbols` : '';
  out.push(
    `Seed ${int(run.seed)}, ${int(run.sessions)} session${run.sessions === 1 ? '' : 's'}${uni}, burn-in ${int(run.burn_in_sessions ?? 0)}.`,
  );
  if (run.preset) out.push(`Preset ${run.preset}.`);
  if (run.market_preset) out.push(`Market preset ${run.market_preset}.`);
  for (const s of (market.scripts as Record<string, unknown>[] | undefined) ?? []) out.push(scriptText(s));
  for (const c of (run.commands ?? []) as unknown as {
    day_offset: number;
    minute: number;
    command: Record<string, unknown>;
  }[])
    out.push(commandText(c));
  if (Array.isArray(run.enable_only))
    out.push(
      run.enable_only.length === 0
        ? 'Every playbook disabled.'
        : `Only these playbooks: ${run.enable_only.join(', ')}.`,
    );
  for (const [k, v] of Object.entries((run.set ?? {}) as Record<string, unknown>))
    out.push(`Set ${k} = ${valueText(v)}.`);
  return out;
}

/** The scripted symbol: the first script naming one, else the first command naming one; null when none does. */
export function scriptedSymbol(run: CaseRunSpec | null | undefined): number | null {
  const market = (run?.market ?? {}) as Record<string, unknown>;
  for (const s of (market.scripts as Record<string, unknown>[] | undefined) ?? [])
    if (typeof s.symbol === 'number') return s.symbol;
  for (const c of (run?.commands ?? []) as unknown as { command: Record<string, unknown> }[])
    if (typeof c.command.symbol === 'number') return c.command.symbol;
  return null;
}

// ─────────────────────────── matchers and values ───────────────────────────

const isObj = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v);

/** A number with at most nine significant figures, the minus sign typographic: `408.163265306`, `−1.5`. */
export function numberText(x: number): string {
  const s = String(Number(x.toPrecision(9)));
  return s.startsWith('-') ? `${MINUS}${s.slice(1)}` : s;
}

/** A matcher or a value in words: exact values, `{min,max}` ranges, `one_of`, `contains`, `not`, `absent`, `approx`. */
export function valueText(v: unknown): string {
  if (v === null || v === undefined) return '—';
  if (typeof v === 'number') return numberText(v);
  if (typeof v === 'boolean') return v ? 'true' : 'false';
  if (typeof v === 'string') return v;
  if (Array.isArray(v)) return `[${v.map(valueText).join(', ')}]`;
  if (isObj(v)) {
    const keys = Object.keys(v);
    if (keys.every((k) => k === 'min' || k === 'max') && keys.length > 0) {
      if ('min' in v && 'max' in v) return `${valueText(v.min)} to ${valueText(v.max)}`;
      return 'min' in v ? `≥ ${valueText(v.min)}` : `≤ ${valueText(v.max)}`;
    }
    if ('approx' in v) return `≈ ${valueText(v.approx)} ± ${valueText(v.tol ?? 5e-7)}`;
    if ('one_of' in v && Array.isArray(v.one_of)) return `one of ${v.one_of.map(valueText).join(', ')}`;
    if ('contains' in v) return `contains ${valueText(v.contains)}`;
    if ('not' in v) return `not ${valueText(v.not)}`;
    if ('absent' in v) return v.absent ? 'absent' : 'present';
    return JSON.stringify(v);
  }
  return String(v);
}

/** The count an expectation requires, in words: `at least 1`, `exactly 0`, `2 to 5`. Absent means at least one. */
export function countText(c: unknown): string {
  if (c === null || c === undefined) return 'at least 1';
  if (typeof c === 'number') return `exactly ${int(c)}`;
  if (isObj(c)) {
    const lo = typeof c.min === 'number' ? c.min : null;
    const hi = typeof c.max === 'number' ? c.max : null;
    if (lo !== null && hi !== null) return lo === hi ? `exactly ${int(lo)}` : `${int(lo)} to ${int(hi)}`;
    if (lo !== null) return `at least ${int(lo)}`;
    if (hi !== null) return hi === 0 ? 'none' : `at most ${int(hi)}`;
  }
  return valueText(c);
}

/** The fields an expectation in the case file matches on (everything but kind, note, run and count). */
export function matcherFields(e: CaseExpect): [string, unknown][] {
  return Object.entries(e).filter(([k]) => !['kind', 'note', 'run', 'count'].includes(k));
}

const EPS = 5e-7;

/**
 * Whether an observed value satisfies a matcher, as far as the console can tell: true, false, or null when the
 * matcher is one the console does not judge (the server's verdict is the expectation's `passed`).
 */
export function fieldAgrees(expected: unknown, observed: unknown): boolean | null {
  if (typeof expected === 'number')
    return typeof observed === 'number' && Math.abs(observed - expected) <= EPS * Math.max(1, Math.abs(expected));
  if (typeof expected === 'string' || typeof expected === 'boolean') return observed === expected;
  if (Array.isArray(expected)) return JSON.stringify(expected) === JSON.stringify(observed);
  if (isObj(expected)) {
    const keys = Object.keys(expected);
    if (keys.length > 0 && keys.every((k) => k === 'min' || k === 'max')) {
      if (typeof observed !== 'number') return false;
      const lo = typeof expected.min === 'number' ? expected.min : Number.NEGATIVE_INFINITY;
      const hi = typeof expected.max === 'number' ? expected.max : Number.POSITIVE_INFINITY;
      return observed >= lo - EPS && observed <= hi + EPS;
    }
    if ('one_of' in expected && Array.isArray(expected.one_of))
      return expected.one_of.some((x) => fieldAgrees(x, observed) === true);
    if ('absent' in expected) return expected.absent ? observed === null || observed === undefined : observed != null;
  }
  return null;
}

export interface FieldRow {
  key: string;
  expected: string;
  observed: string;
  agrees: boolean | null;
}

export interface ExpectationRow {
  index: number;
  kind: string;
  run: string;
  note: string;
  passed: boolean;
  /** `2 rows matched · required at least 1`. */
  countLine: string;
  fields: FieldRow[];
}

/** The rows of a result's expectation table: met or not, the count line, each field's expected and observed text. */
export function expectationRows(result: CaseResult): ExpectationRow[] {
  return result.expectations.map((e: ExpectResult, index) => {
    const obs = isObj(e.observed) ? e.observed : {};
    const fields = Object.entries(e.expected ?? {}).map(([key, exp]) => ({
      key,
      expected: valueText(exp),
      observed: key in obs ? valueText(obs[key]) : '—',
      agrees: key in obs ? fieldAgrees(exp, obs[key]) : null,
    }));
    return {
      index,
      kind: e.kind,
      run: e.run,
      note: e.note,
      passed: e.passed,
      countLine: `${int(e.matched)} row${e.matched === 1 ? '' : 's'} matched · required ${countText(e.count)}`,
      fields,
    };
  });
}

/** One line for a whole result: `PASS · 2 of 2 expectations met · hash equal · 209 ms`. */
export function resultLine(r: CaseResult): string {
  const met = r.expectations.filter((e) => e.passed).length;
  const hash =
    Object.keys(r.stored_hashes).length === 0
      ? 'no stored hash'
      : r.hash_ok
        ? 'output hash equal'
        : 'output hash differs';
  return `${r.passed ? 'PASS' : 'FAIL'} · ${int(met)} of ${int(r.expectations.length)} expectation${r.expectations.length === 1 ? '' : 's'} met · ${hash} · ${int(r.elapsed_ms)} ms`;
}

/** The hashes of a result as rows: run, the hash of this run (first 16 characters), the stored one, equal or not. */
export function hashRows(r: CaseResult): { run: string; hash: string; stored: string; equal: boolean }[] {
  const runs = [...new Set([...Object.keys(r.hashes), ...Object.keys(r.stored_hashes)])].sort();
  return runs.map((run) => ({
    run,
    hash: r.hashes[run]?.slice(0, 16) ?? '—',
    stored: r.stored_hashes[run]?.slice(0, 16) ?? '—',
    equal: r.hashes[run] !== undefined && r.hashes[run] === r.stored_hashes[run],
  }));
}

// ─────────────────────────── the decisive moment and stepping to it ───────────────────────────

export interface Moment {
  /** Reported session, 0 = first. */
  dayOffset: number;
  /** Minutes since 09:30. */
  minute: number;
  symbol: number | null;
  /** Which expectation it came from. */
  from: string;
}

const numberIn = (o: unknown, k: string): number | null =>
  isObj(o) && typeof o[k] === 'number' ? (o[k] as number) : null;

/**
 * The moment a case is about: the first expectation of the main run that names a minute, with the observed value
 * when there is one (a range in the file reads as the row the run produced), its session (`day_offset`, else the
 * first) and its symbol (else the scripted symbol). Null when no expectation names a minute.
 */
export function decisiveMoment(file: CaseFile, result: CaseResult | null): Moment | null {
  const fallbackSymbol = scriptedSymbol(file.run);
  const fromResult = result?.expectations.filter((e) => e.run === 'main') ?? [];
  for (const e of fromResult) {
    const minute = numberIn(e.observed, 'minute') ?? numberIn(e.expected, 'minute');
    if (minute === null) continue;
    const day = numberIn(e.observed, 'day_offset') ?? numberIn(e.expected, 'day_offset') ?? 0;
    const symbol = numberIn(e.observed, 'symbol') ?? numberIn(e.expected, 'symbol') ?? fallbackSymbol;
    return { dayOffset: Math.max(0, day), minute, symbol, from: e.kind };
  }
  for (const e of file.expect.filter((x) => (x.run ?? 'main') === 'main')) {
    const minute = numberIn(e, 'minute');
    if (minute === null) continue;
    return {
      dayOffset: Math.max(0, numberIn(e, 'day_offset') ?? 0),
      minute,
      symbol: numberIn(e, 'symbol') ?? fallbackSymbol,
      from: e.kind,
    };
  }
  return null;
}

/** The clock fields the stepping decision reads. */
export type ClockAt = Pick<ClockState, 'session' | 'minute_of_session' | 'sessions_done' | 'status'>;

/**
 * The next clock step towards just after the decisive minute's bar (`minute + 1`, so that bar has been processed), or
 * null when there. Read from the clock after every step, because the steps are uneven (measured on the real server,
 * WP-46c): from a run that has not started, `bucket` goes to the pre-market of the first session, the next `bucket` to
 * 09:30; `session` from inside a session goes to its close; `scan` moves five minutes. A session before the target
 * is finished with `session`; outside regular hours `bucket` moves on; inside the target session `scan` while five
 * or more minutes remain, then `minute`. `sessions_done` rises at the close (the engine's schedule), so the
 * post-market of the target session already reads `dayOffset + 1` and stops, while the post-market of the session
 * before it reads `dayOffset` and steps on.
 */
export function nextStep(c: ClockAt, m: Pick<Moment, 'dayOffset' | 'minute'>, scanMinutes = 5): ClockStep | null {
  if (c.status === 'completed' || c.status === 'halted' || c.status === 'interrupted' || c.status === 'failed')
    return null;
  if (c.sessions_done < m.dayOffset) return c.session === 'regular' ? 'session' : 'bucket';
  if (c.sessions_done > m.dayOffset) return null;
  if (c.session !== 'regular') return 'bucket';
  const target = Math.max(0, Math.round(m.minute) + 1);
  const left = target - (c.minute_of_session ?? 0);
  if (left <= 0) return null;
  return left >= scanMinutes ? 'scan' : 'minute';
}

// ─────────────────────────── opening a case's run in the other screens ───────────────────────────

/**
 * Links that open the screens filtered to the case's symbol: the Desk selects it, Plans (all sessions) and Orders
 * filter their tables by it, Portfolio filters positions and the ledger. `run` is a stored run id, or null for the
 * active run.
 */
export function caseScreenLinks(
  ticker: string | null,
  run: string | null,
): Record<'desk' | 'plans' | 'orders' | 'portfolio', string> {
  const q = (o: Record<string, string>) => {
    const sp = new URLSearchParams(run ? { run, ...o } : o);
    const s = sp.toString();
    return s ? `?${s}` : '';
  };
  const t = ticker ?? '';
  return {
    desk: `/${q(t ? { sel: t } : {})}`,
    plans: `/plans${q(t ? { day: 'all', q: t } : { day: 'all' })}`,
    orders: `/orders${q(t ? { q: t } : {})}`,
    portfolio: `/portfolio${q(t ? { pq: t, lq: t } : {})}`,
  };
}
