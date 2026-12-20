/**
 * Lab (docs/12 §6.7): pure decisions for runs, the new-run form, comparison, backtests and their reports. Inputs
 * are wire types; outputs are rows and text the components draw. Ratios follow the Evaluation rule (n ≥ 30).
 */
import { codeText, int, money, moneySigned, num, pct, pctSigned, probValue, rMultiple } from '../../lib/format.ts';
import type {
  BacktestListItem,
  BacktestReport,
  ConfigDefaults,
  CreateBacktestBody,
  CreateRunBody,
  EvalSummary,
  MarketPreset,
  Policy,
  RunConfig,
  RunListItem,
} from '../../lib/types.ts';
import { gate, MIN_TRADES, SMALL } from '../evaluation/model.ts';

// ─────────────────────────── compare selection ───────────────────────────

/** `?cmp=a,b` → at most two run ids. */
export function parseCompare(v: string | null): string[] {
  return (v ?? '')
    .split(',')
    .filter((x) => /^run_[a-z0-9]+$/i.test(x))
    .slice(0, 2);
}

/** Adds or removes `id`; a third pick drops the oldest. */
export function toggleCompare(list: readonly string[], id: string): string[] {
  if (list.includes(id)) return list.filter((x) => x !== id);
  return [...list, id].slice(-2);
}

// ─────────────────────────── config diffs ───────────────────────────

export interface DiffRow {
  path: string;
  from: string;
  to: string;
}

type Json = null | boolean | number | string | Json[] | { [k: string]: Json };

/** Text of a leaf config value. */
export function valueText(v: unknown): string {
  if (v === null || v === undefined) return '—';
  if (typeof v === 'boolean') return v ? 'yes' : 'no';
  if (typeof v === 'number') return String(Number(v.toPrecision(10)));
  if (typeof v === 'string') return v;
  return JSON.stringify(v);
}

/**
 * Leaf-by-leaf differences between two config objects (`a` the base). Arrays of objects with an `id` are matched by
 * id (`buckets[open].enabled`), other arrays compare as a whole.
 */
export function diffObjects(a: unknown, b: unknown, prefix = ''): DiffRow[] {
  const out: DiffRow[] = [];
  const walk = (x: Json | undefined, y: Json | undefined, path: string) => {
    if (Array.isArray(x) && Array.isArray(y)) {
      const byId = (xs: Json[]) =>
        xs.every((e) => e !== null && typeof e === 'object' && !Array.isArray(e) && typeof e.id === 'string')
          ? new Map(xs.map((e) => [(e as { id: string }).id, e]))
          : null;
      const mx = byId(x);
      const my = byId(y);
      if (mx && my) {
        for (const id of new Set([...mx.keys(), ...my.keys()])) walk(mx.get(id), my.get(id), `${path}[${id}]`);
        return;
      }
      if (JSON.stringify(x) !== JSON.stringify(y)) out.push({ path, from: valueText(x), to: valueText(y) });
      return;
    }
    const isObj = (v: unknown): v is Record<string, Json> => v !== null && typeof v === 'object' && !Array.isArray(v);
    if (isObj(x) && isObj(y)) {
      for (const k of [...new Set([...Object.keys(x), ...Object.keys(y)])].sort())
        walk(x[k], y[k], path ? `${path}.${k}` : k);
      return;
    }
    if (JSON.stringify(x) !== JSON.stringify(y)) out.push({ path, from: valueText(x), to: valueText(y) });
  };
  walk(a as Json, b as Json, prefix);
  return out;
}

/** What differs between two runs' configurations (seed, sessions, cash and the four config sections). */
export function configDiff(a: RunConfig, b: RunConfig): DiffRow[] {
  const pick = (c: RunConfig) => ({
    seed: c.seed,
    sessions: c.sessions,
    starting_cash: c.starting_cash,
    market: c.market,
    policy: c.policy,
    strategies: c.strategies,
    siddhi: c.siddhi,
  });
  return diffObjects(pick(a), pick(b));
}

// ─────────────────────────── new paper run form ───────────────────────────

export type PolicyKey = keyof Policy;
export interface PolicyField {
  key: PolicyKey;
  kind: 'number' | 'boolean';
}

/** The policy's scalar fields offered as overrides (structured ones — buckets, exec, lists — are not). */
export function policyFields(defaults: Policy): PolicyField[] {
  return (Object.keys(defaults) as PolicyKey[])
    .filter((k) => k !== 'version')
    .flatMap((k): PolicyField[] => {
      const v = defaults[k];
      return typeof v === 'number'
        ? [{ key: k, kind: 'number' }]
        : typeof v === 'boolean'
          ? [{ key: k, kind: 'boolean' }]
          : [];
    });
}

export interface RunDraft {
  seed: string;
  sessions: string;
  startingCash: string;
  universe: string;
  label: string;
  /** Burn-in sessions before the first reported session (0 = cold start). */
  burnIn: string;
  /** `exercise` or '' for none. */
  preset: PresetChoice;
  /** The market preset, '' for the server's default market. */
  marketPreset?: MarketPresetChoice;
  /** Only overridden policy fields, as typed. */
  policy: Partial<Record<PolicyKey, string>>;
}

/** The preset choice of the forms: none, or `exercise` (edge floor −1 R, Kelly off, 0.25 % risk per trade). */
export type PresetChoice = '' | 'exercise';
export const PRESET_HELP =
  'Exercise: edge floor −1 R, Kelly sizing off, 0.25 % risk per trade, so orders, fills, the ledger and settlement are exercised. Its results say nothing about any strategy.';

/** The market preset choice of the forms: '' keeps the server's default market (docs/05 §12). */
export type MarketPresetChoice = '' | MarketPreset;
export const MARKET_PRESET_HELP: Record<MarketPreset, string> = {
  standard: 'Standard: the default synthetic market.',
  hard: 'Hard: weaker signals and more noise, to test robustness.',
  null: 'Null: every directional term off, so no rule has an edge; any edge reported here is a defect.',
};

/** Most burn-in sessions the form accepts (a console limit; the server has none). */
export const MAX_BURN_IN = 60;

export const emptyDraft = (defaults: ConfigDefaults): RunDraft => ({
  seed: '7',
  sessions: '5',
  startingCash: '100000',
  universe: String(defaults.market.universe_size),
  label: '',
  burnIn: String(defaults.burn_in_sessions),
  preset: defaults.preset ?? '',
  marketPreset: defaults.market_preset ?? '',
  policy: {},
});

export type DraftErrors = Partial<
  Record<'seed' | 'sessions' | 'startingCash' | 'universe' | 'label' | 'burnIn' | PolicyKey, string>
>;

const wholeIn = (s: string, lo: number, hi: number): number | null => {
  if (!/^\d+$/.test(s.trim())) return null;
  const n = Number(s);
  return n >= lo && n <= hi ? n : null;
};

/** Validates the draft; on success also returns the `POST /runs` body (omitted sections take defaults). */
export function validateDraft(
  d: RunDraft,
  defaults: ConfigDefaults,
): { errors: DraftErrors; body: CreateRunBody | null } {
  const errors: DraftErrors = {};
  const seed = wholeIn(d.seed, 0, 4_294_967_295);
  if (seed === null) errors.seed = 'A whole number from 0.';
  const sessions = wholeIn(d.sessions, 1, 250);
  if (sessions === null) errors.sessions = 'Between 1 and 250 sessions.';
  const cash = Number(d.startingCash.replace(/,/g, ''));
  if (!Number.isFinite(cash) || cash < 1000) errors.startingCash = 'At least 1,000.';
  const universe = wholeIn(d.universe, 10, 500);
  if (universe === null) errors.universe = 'Between 10 and 500 symbols.';
  if (d.label.length > 80) errors.label = 'At most 80 characters.';
  const burnIn = wholeIn(d.burnIn, 0, MAX_BURN_IN);
  if (burnIn === null) errors.burnIn = `Between 0 and ${MAX_BURN_IN} sessions.`;
  const policy: Partial<Policy> = {};
  for (const f of policyFields(defaults.policy)) {
    const raw = d.policy[f.key];
    if (raw === undefined) continue;
    if (f.kind === 'boolean') {
      const v = raw === 'true';
      if (v !== defaults.policy[f.key]) (policy as Record<string, unknown>)[f.key] = v;
    } else {
      const v = Number(raw);
      if (raw.trim() === '' || !Number.isFinite(v) || v < 0) errors[f.key] = 'A number ≥ 0.';
      else if (v !== defaults.policy[f.key]) (policy as Record<string, unknown>)[f.key] = v;
    }
  }
  if (Object.keys(errors).length > 0 || seed === null || sessions === null || universe === null || burnIn === null)
    return { errors, body: null };
  const body: CreateRunBody = { mode: 'paper', seed, sessions, starting_cash: cash };
  if (burnIn !== defaults.burn_in_sessions) body.burn_in_sessions = burnIn;
  if (d.preset) body.preset = d.preset;
  if (d.marketPreset) body.market_preset = d.marketPreset;
  if (d.label.trim()) body.label = d.label.trim();
  if (universe !== defaults.market.universe_size) body.market = { universe_size: universe };
  if (Object.keys(policy).length) body.policy = policy;
  return { errors, body };
}

/** The overrides as a diff against `GET /config/defaults` (only changed, valid values). */
export function overridesDiff(d: RunDraft, defaults: ConfigDefaults): DiffRow[] {
  const rows: DiffRow[] = [];
  if (d.preset !== (defaults.preset ?? ''))
    rows.push({ path: 'preset', from: valueText(defaults.preset ?? 'none'), to: valueText(d.preset || 'none') });
  if ((d.marketPreset ?? '') !== (defaults.market_preset ?? ''))
    rows.push({
      path: 'market_preset',
      from: valueText(defaults.market_preset ?? 'none'),
      to: valueText(d.marketPreset || 'none'),
    });
  const b = Number(d.burnIn);
  if (d.burnIn.trim() !== '' && Number.isFinite(b) && b !== defaults.burn_in_sessions)
    rows.push({ path: 'burn_in_sessions', from: valueText(defaults.burn_in_sessions), to: valueText(b) });
  const u = Number(d.universe);
  if (d.universe.trim() !== '' && Number.isFinite(u) && u !== defaults.market.universe_size)
    rows.push({ path: 'market.universe_size', from: valueText(defaults.market.universe_size), to: valueText(u) });
  for (const f of policyFields(defaults.policy)) {
    const raw = d.policy[f.key];
    if (raw === undefined) continue;
    const v = f.kind === 'boolean' ? raw === 'true' : Number(raw);
    if (f.kind === 'number' && (raw.trim() === '' || !Number.isFinite(v as number))) continue;
    if (v !== defaults.policy[f.key])
      rows.push({ path: `policy.${f.key}`, from: valueText(defaults.policy[f.key]), to: valueText(v) });
  }
  return rows;
}

// ─────────────────────────── backtests ───────────────────────────

export interface BacktestDraft {
  from: string;
  count: string;
  sessions: string;
  /** Symbols per seed; blank keeps the server's default (`market.universe_size`). */
  universe?: string;
  label: string;
  preset: PresetChoice;
  /** `standard`, `hard`, `null`, or '' for the server's default market. */
  marketPreset?: MarketPresetChoice;
  /** Burn-in sessions per seed; blank or the server's default sends nothing. */
  burnIn?: string;
}

export const HELD_OUT: [number, number] = [1001, 1100];

/** Validates the backtest form; warns (does not block) when held-out seeds are used (docs/13 §5 rule 4). */
export function validateBacktest(
  d: BacktestDraft,
  defaultBurnIn: number | null = null,
): {
  errors: Partial<Record<keyof BacktestDraft, string>>;
  warning: string | null;
  body: CreateBacktestBody | null;
} {
  const errors: Partial<Record<keyof BacktestDraft, string>> = {};
  const from = wholeIn(d.from, 0, 4_294_967_295);
  if (from === null) errors.from = 'A whole number from 0.';
  const count = wholeIn(d.count, 1, 100);
  if (count === null) errors.count = 'Between 1 and 100 seeds.';
  const sessions = wholeIn(d.sessions, 1, 250);
  if (sessions === null) errors.sessions = 'Between 1 and 250 sessions.';
  const universeText = (d.universe ?? '').trim();
  const universe = universeText === '' ? undefined : wholeIn(universeText, 10, 500);
  if (universe === null) errors.universe = 'Between 10 and 500 symbols, or blank for the default.';
  const burnText = (d.burnIn ?? '').trim();
  const burnIn = burnText === '' ? undefined : wholeIn(burnText, 0, MAX_BURN_IN);
  if (burnIn === null) errors.burnIn = `Between 0 and ${MAX_BURN_IN} sessions, or blank for the default.`;
  let warning: string | null = null;
  if (from !== null && count !== null && from + count - 1 >= HELD_OUT[0] && from <= HELD_OUT[1])
    warning = `Seeds ${HELD_OUT[0]}–${HELD_OUT[1]} are held out: run them only for a report, never while changing parameters.`;
  if (from === null || count === null || sessions === null || universe === null || burnIn === null)
    return { errors, warning, body: null };
  const body: CreateBacktestBody = { seeds: { from, count }, sessions };
  if (universe !== undefined) body.market = { universe_size: universe };
  if (d.label.trim()) body.label = d.label.trim();
  if (d.preset) body.preset = d.preset;
  if (d.marketPreset) body.market_preset = d.marketPreset;
  if (burnIn !== undefined && burnIn !== defaultBurnIn) body.burn_in_sessions = burnIn;
  return { errors, warning, body };
}

export const anyRunning = (items: readonly BacktestListItem[] | undefined) =>
  !!items?.some((i) => i.status === 'running' || i.status === 'queued');

export interface SpreadRow {
  id: string;
  label: string;
  median: string;
  p05: string;
  p95: string;
  raw: { median: number; p05: number; p95: number };
  /** True when no seed had enough trades for the metric: the engine then reports zeros, which mean nothing. */
  noValue: boolean;
}

/**
 * The across-seed spread of docs/11 §4.4 as rows. Expectancy and Sharpe are null per seed below the sample-size
 * gate; when no seed has a value the report's spread is null and the row reads "n too small".
 */
export function spreadRows(r: BacktestReport): SpreadRow[] {
  const row = (
    id: string,
    label: string,
    s: BacktestReport['net_return'] | null | undefined,
    f: (x: number) => string,
  ): SpreadRow => ({
    id,
    label,
    median: s ? f(s.median) : 'n too small',
    p05: s ? f(s.p05) : '—',
    p95: s ? f(s.p95) : '—',
    raw: s ?? { median: 0, p05: 0, p95: 0 },
    noValue: !s,
  });
  return [
    row('net', 'Net return', r.net_return, (x) => pctSigned(x, 2)),
    row('exp', 'Expectancy', r.expectancy_r, (x) => rMultiple(x)),
    row('sharpe', 'Sharpe', r.sharpe, (x) => num(x, 2)),
    row('dd', 'Max drawdown', r.max_drawdown, (x) => pct(x)),
  ];
}

/** `positive_share` as words with counts: `13 of 20 seeds (65.0%)`. */
export function positiveText(r: BacktestReport): string {
  const n = r.seeds.length;
  return `${int(Math.round(r.positive_share * n))} of ${int(n)} seeds (${pct(r.positive_share)})`;
}

/** The deflated Sharpe with its trial count; null DSR is explained. */
export function dsrText(r: BacktestReport): { value: string; detail: string } {
  return {
    value: r.dsr === null ? '—' : probValue(r.dsr),
    detail:
      r.dsr === null
        ? `not available · N=${int(r.trials)} configuration${r.trials === 1 ? '' : 's'} tried`
        : `N=${int(r.trials)} configuration${r.trials === 1 ? '' : 's'} tried${r.trials === 1 ? ' (equals PSR vs 0)' : ''}`,
  };
}

// ─────────────────────────── compare two runs ───────────────────────────

export interface CompareRow {
  label: string;
  a: string;
  b: string;
  diff: string;
  /** Sign of b − a for colour-free marks (▲/▼); null when not comparable. */
  dir: 'up' | 'down' | 'flat' | null;
}

const signed = (x: number, f: (x: number) => string) => (x > 0 ? `+${f(x)}` : f(x));

/** Headline metrics of two runs side by side with differences (b − a); ratios need n ≥ 30 on both sides. */
export function compareRows(a: EvalSummary, b: EvalSummary): CompareRow[] {
  const na = a.overall.trades;
  const nb = b.overall.trades;
  const plain = (label: string, va: number, vb: number, f: (x: number) => string, fd = f): CompareRow => {
    const d = vb - va;
    // A difference that rounds to zero at the shown precision reads as flat, without a sign or an arrow.
    const shownZero = !/[1-9]/.test(fd(Math.abs(d)));
    return {
      label,
      a: f(va),
      b: f(vb),
      diff: shownZero ? fd(0) : signed(d, fd),
      dir: shownZero ? 'flat' : d > 0 ? 'up' : 'down',
    };
  };
  const ratio = (label: string, va: number | null, vb: number | null, f: (x: number) => string, fd = f): CompareRow => {
    const ga = gate(va, na, f);
    const gb = gate(vb, nb, f);
    if (ga.state !== 'ok' || gb.state !== 'ok' || va === null || vb === null)
      return {
        label,
        a: ga.text,
        b: gb.text,
        diff: ga.state === 'small' || gb.state === 'small' ? SMALL : '—',
        dir: null,
      };
    return plain(label, va, vb, f, fd);
  };
  return [
    plain('Net result', a.overall.net, b.overall.net, (x) => money(x)),
    plain(
      'Net return',
      a.net_return,
      b.net_return,
      (x) => pctSigned(x, 2),
      (x) => `${num(x * 100, 2)} pp`,
    ),
    plain('Trades', na, nb, int),
    plain('Sessions', a.sessions, b.sessions, int),
    ratio(
      'Win rate',
      a.overall.win_rate,
      b.overall.win_rate,
      (x) => pct(x),
      (x) => `${num(x * 100, 1)} pp`,
    ),
    ratio(
      'Expectancy',
      a.overall.expectancy_r,
      b.overall.expectancy_r,
      (x) => rMultiple(x),
      (x) => `${num(x, 2)}R`,
    ),
    ratio('Profit factor', a.overall.profit_factor, b.overall.profit_factor, (x) => `${num(x, 2)}×`),
    plain(
      'Max drawdown',
      a.max_drawdown,
      b.max_drawdown,
      (x) => pct(x),
      (x) => `${num(x * 100, 1)} pp`,
    ),
    ratio('Sharpe', a.sharpe, b.sharpe, (x) => num(x, 2)),
    ratio('Probabilistic Sharpe', a.psr, b.psr, probValue, (x) => num(x, 2)),
    plain('Plans proposed', a.plans_proposed, b.plans_proposed, int),
    plain('Plans entered', a.plans_entered, b.plans_entered, int),
  ];
}

/** A run's headline for the runs table: net return and trade count. */
/**
 * The run list's headline: net result in dollars and as a share of starting cash, and the trade count, from the list
 * item (`net_pnl`, `trades`; null before the first session close).
 */
export function headline(r: Pick<RunListItem, 'net_pnl' | 'trades'> & { config: { starting_cash: number } }): string {
  if (r.net_pnl === null || r.trades === null) return '—';
  const frac = r.config.starting_cash > 0 ? r.net_pnl / r.config.starting_cash : null;
  return `${moneySigned(r.net_pnl, 2)} (${pctSigned(frac, 2)}) · n=${int(r.trades)}`;
}

export { MIN_TRADES };
export const modeText = (m: string) => codeText(m);
