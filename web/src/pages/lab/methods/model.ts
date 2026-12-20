/**
 * Backtest methods in the Lab (docs/12 §6.7, WP-46 §5–6, docs/04 §8a): `--set`-style overrides and a sweep grid
 * validated against `GET /config/keys`, the sweep result table, and the paired comparison of two reports by seed.
 * Pure: inputs are wire types and form text, outputs are request parts, errors and rows.
 */
import { int, MINUS, num, pctSigned } from '../../../lib/format.ts';
import type { ComparedMetric, Comparison, ConfigKey, SweepSummary } from '../../../lib/types.ts';

// ─────────────────────────── keys and values ───────────────────────────

/** Keys the server refuses to set (docs/04 §8a). */
export const UNSETTABLE = new Set(['seed', 'id', 'mode', 'env', 'config_hash', 'label']);

/** Most grid points a sweep may have (docs/04 §8a). */
export const MAX_POINTS = 64;

/** Levenshtein distance (small strings only). */
export function distance(a: string, b: string): number {
  const prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    let diag = prev[0]!;
    prev[0] = i;
    for (let j = 1; j <= b.length; j++) {
      const up = prev[j]!;
      prev[j] = Math.min(prev[j]! + 1, prev[j - 1]! + 1, diag + (a[i - 1] === b[j - 1] ? 0 : 1));
      diag = up;
    }
  }
  return prev[b.length]!;
}

/** Up to `n` known keys nearest to `key` (edit distance, then name), for "did you mean …". */
export function nearKeys(key: string, keys: readonly string[], n = 3): string[] {
  return [...keys]
    .map((k) => ({ k, d: distance(key, k) }))
    .sort((a, b) => a.d - b.d || a.k.localeCompare(b.k))
    .slice(0, n)
    .map((x) => x.k);
}

/**
 * The default value of a key, or `undefined` when the server does not know it. A playbook field may be written
 * without `params` (`strategies.orb_long.target_r` for `strategies.orb_long.params.target_r`), as the server accepts.
 */
export function defaultOf(key: string, keys: ReadonlyMap<string, unknown>): { known: boolean; value: unknown } {
  if (keys.has(key)) return { known: true, value: keys.get(key) };
  const m = /^strategies\.([^.]+)\.([^.]+)$/.exec(key);
  if (m) {
    const k = `strategies.${m[1]}.params.${m[2]}`;
    if (keys.has(k)) return { known: true, value: keys.get(k) };
  }
  return { known: false, value: undefined };
}

/** Reads a typed value for a key whose default is `def`: numbers stay numbers, `true`/`false` booleans, JSON lists. */
export function parseValue(text: string, def: unknown): { value: unknown } | { error: string } {
  const t = text.trim();
  if (t === '') return { error: 'A value is needed.' };
  if (typeof def === 'number') {
    const v = Number(t);
    return Number.isFinite(v) ? { value: v } : { error: `A number (the default is ${def}).` };
  }
  if (typeof def === 'boolean') {
    if (t === 'true' || t === 'false') return { value: t === 'true' };
    return { error: 'true or false.' };
  }
  if (typeof def === 'string') return { value: t };
  if (Array.isArray(def) || (def !== null && typeof def === 'object')) {
    try {
      return { value: JSON.parse(t) as unknown };
    } catch {
      return { error: 'A JSON value (this key holds a list or a table).' };
    }
  }
  // Default null: a number, a boolean, JSON, else the text.
  if (/^-?\d+(\.\d+)?$/.test(t)) return { value: Number(t) };
  if (t === 'true' || t === 'false') return { value: t === 'true' };
  if (t === 'null') return { value: null };
  try {
    return { value: JSON.parse(t) as unknown };
  } catch {
    return { value: t };
  }
}

/** Splits a sweep's values: `1.5, 2, 2.5` → three texts (a JSON list stays one value only when bracketed alone). */
export function splitValues(text: string): string[] {
  return text
    .split(',')
    .map((s) => s.trim())
    .filter((s) => s !== '');
}

// ─────────────────────────── the form ───────────────────────────

export interface OverrideRow {
  key: string;
  value: string;
}

export interface SweepRow {
  key: string;
  values: string;
}

export interface MethodErrors {
  overrides: Record<number, { key?: string; value?: string }>;
  sweeps: Record<number, { key?: string; values?: string }>;
  grid?: string;
}

export interface MethodsResult {
  errors: MethodErrors;
  ok: boolean;
  set: Record<string, unknown>;
  sweep: Record<string, unknown[]>;
  /** Grid points (1 when there is no sweep). */
  points: number;
}

function checkKey(key: string, keys: ReadonlyMap<string, unknown>): { error?: string; def?: unknown } {
  const k = key.trim();
  if (k === '') return { error: 'A key is needed.' };
  if (UNSETTABLE.has(k)) return { error: `${k} cannot be set.` };
  const d = defaultOf(k, keys);
  if (!d.known) return { error: `Unknown key; did you mean ${nearKeys(k, [...keys.keys()]).join(', ')}?` };
  return { def: d.value };
}

/**
 * Validates override rows and sweep rows against the server's keys. A key may appear once across both; empty rows
 * are ignored; the grid is the product of the sweep lists and may have at most `MAX_POINTS` points.
 */
export function validateMethods(
  overrides: readonly OverrideRow[],
  sweeps: readonly SweepRow[],
  keyList: readonly ConfigKey[],
): MethodsResult {
  const keys = new Map(keyList.map((k) => [k.key, k.value]));
  const errors: MethodErrors = { overrides: {}, sweeps: {} };
  const set: Record<string, unknown> = {};
  const sweep: Record<string, unknown[]> = {};
  const seen = new Set<string>();
  overrides.forEach((r, i) => {
    if (r.key.trim() === '' && r.value.trim() === '') return;
    const k = checkKey(r.key, keys);
    const key = r.key.trim();
    if (k.error) errors.overrides[i] = { key: k.error };
    else if (seen.has(key)) errors.overrides[i] = { key: 'This key is already given.' };
    else {
      const v = parseValue(r.value, k.def);
      if ('error' in v) errors.overrides[i] = { value: v.error };
      else set[key] = v.value;
    }
    seen.add(key);
  });
  sweeps.forEach((r, i) => {
    if (r.key.trim() === '' && r.values.trim() === '') return;
    const k = checkKey(r.key, keys);
    const key = r.key.trim();
    if (k.error) errors.sweeps[i] = { key: k.error };
    else if (seen.has(key)) errors.sweeps[i] = { key: 'This key is already given.' };
    else {
      const texts = splitValues(r.values);
      if (texts.length < 2) errors.sweeps[i] = { values: 'Two or more values, separated by commas.' };
      else {
        const vals: unknown[] = [];
        for (const t of texts) {
          const v = parseValue(t, k.def);
          if ('error' in v) {
            errors.sweeps[i] = { values: `${t}: ${v.error}` };
            return;
          }
          vals.push(v.value);
        }
        if (new Set(vals.map((v) => JSON.stringify(v))).size !== vals.length)
          errors.sweeps[i] = { values: 'Each value once.' };
        else sweep[key] = vals;
      }
    }
    seen.add(key);
  });
  const points = Object.values(sweep).reduce((n, v) => n * v.length, 1);
  if (points > MAX_POINTS) errors.grid = `${int(points)} grid points; at most ${MAX_POINTS}.`;
  const ok = Object.keys(errors.overrides).length === 0 && Object.keys(errors.sweeps).length === 0 && !errors.grid;
  return { errors, ok, set, sweep, points };
}

// ─────────────────────────── sweep result ───────────────────────────

export interface SweepRowView {
  reportId: string;
  values: Record<string, string>;
  trades: string;
  net: string;
  expectancy: string;
  sharpe: string;
  dsr: string;
  trials: string;
  /** The raw numbers for sorting. */
  raw: { trades: number; net: number; expectancy: number | null; sharpe: number | null; dsr: number | null };
}

const valueText = (v: unknown) =>
  typeof v === 'number'
    ? String(Number(v.toPrecision(10))).replace('-', MINUS)
    : typeof v === 'string'
      ? v
      : JSON.stringify(v);

/** One row per grid point: the key values, trades, median net return, expectancy, Sharpe, deflated Sharpe, trials. */
export function sweepRows(s: SweepSummary): SweepRowView[] {
  return s.points.map((p) => {
    const values: Record<string, string> = {};
    for (const e of p.set) values[e.key] = valueText(e.value);
    return {
      reportId: p.report_id,
      values,
      trades: int(p.trades),
      net: pctSigned(p.net_median, 2),
      expectancy: p.expectancy_r === null ? 'n too small' : `${num(p.expectancy_r, 2)}R`.replace('-', MINUS),
      sharpe: p.sharpe === null ? '—' : num(p.sharpe, 2),
      dsr: p.dsr === null ? '—' : num(p.dsr, 2),
      trials: int(p.trials),
      raw: { trades: p.trades, net: p.net_median, expectancy: p.expectancy_r, sharpe: p.sharpe, dsr: p.dsr },
    };
  });
}

/** The sentence under a sweep: every configuration tried is a trial against the deflated Sharpe. */
export function trialsNote(s: SweepSummary): string {
  const n = s.points.length;
  const trials = Math.max(0, ...s.points.map((p) => p.trials));
  return `${int(n)} grid point${n === 1 ? '' : 's'}; each report's deflated Sharpe counts ${int(trials)} trial${trials === 1 ? '' : 's'} (every distinct configuration of this grid plus earlier ones under the same label), so the more configurations tried, the more a good Sharpe is discounted.`;
}

// ─────────────────────────── paired comparison ───────────────────────────

const METRIC_LABEL: Record<string, string> = {
  net_return: 'Net return',
  expectancy_r: 'Expectancy',
  max_drawdown: 'Max drawdown',
  trades: 'Trades',
};

/** How a metric's values and differences read: returns and drawdown in percent points, expectancy in R, trades whole. */
export function metricFormat(metric: string): { value: (x: number) => string; diff: (x: number) => string } {
  // A difference that rounds to zero at the shown precision reads without a sign.
  const signed = (s: string, x: number) =>
    !/[1-9]/.test(s) ? s.replace(/^[−-]/, '') : x > 0 ? `+${s}` : x < 0 ? `${MINUS}${s.replace(/^[−-]/, '')}` : s;
  switch (metric) {
    case 'net_return':
    case 'max_drawdown':
      return {
        value: (x) => `${num(x * 100, 2)}%`.replace('-', MINUS),
        diff: (x) => signed(`${num(Math.abs(x) * 100, 2)} pp`, x),
      };
    case 'expectancy_r':
      return { value: (x) => `${num(x, 2)}R`.replace('-', MINUS), diff: (x) => signed(`${num(Math.abs(x), 2)}R`, x) };
    case 'trades':
      return { value: (x) => int(x), diff: (x) => signed(num(Math.abs(x), 1), x) };
    default:
      return { value: (x) => num(x, 3), diff: (x) => signed(num(Math.abs(x), 3), x) };
  }
}

export interface MetricRowView {
  metric: string;
  label: string;
  n: string;
  mean: string;
  interval: string;
  /** Whether the 90 % interval excludes zero (the difference is not explained by seed-to-seed noise alone). */
  excludesZero: boolean | null;
}

/** One row per metric: seeds, the mean difference (B − A) and its 90 % bootstrap interval. */
export function metricRows(c: Comparison): MetricRowView[] {
  return c.metrics.map((m: ComparedMetric) => {
    const f = metricFormat(m.metric);
    const has = m.lo !== null && m.hi !== null;
    return {
      metric: m.metric,
      label: METRIC_LABEL[m.metric] ?? m.metric,
      n: int(m.n),
      mean: m.mean_diff === null ? '—' : f.diff(m.mean_diff),
      interval: has ? `${f.diff(m.lo ?? 0)} to ${f.diff(m.hi ?? 0)}` : 'needs two seeds or more',
      excludesZero: has ? (m.lo ?? 0) > 0 || (m.hi ?? 0) < 0 : null,
    };
  });
}

export interface SeedRowView {
  seed: number;
  a: string;
  b: string;
  diff: string;
}

/** The per-seed rows of one metric (A, B and B − A; `—` where a report has no value for the seed). */
export function seedRows(m: ComparedMetric): SeedRowView[] {
  const f = metricFormat(m.metric);
  return m.per_seed.map((s) => ({
    seed: s.seed,
    a: s.a === null ? '—' : f.value(s.a),
    b: s.b === null ? '—' : f.value(s.b),
    diff: s.diff === null ? '—' : f.diff(s.diff),
  }));
}

/** `?pair=bt_a,bt_b` → the two report ids, or null. */
export function parsePair(v: string | null): [string, string] | null {
  const xs = (v ?? '').split(',').filter((x) => /^[a-z0-9_]+$/i.test(x));
  return xs.length === 2 && xs[0] !== xs[1] ? [xs[0]!, xs[1]!] : null;
}
