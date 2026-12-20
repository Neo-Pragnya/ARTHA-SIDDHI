/**
 * Evaluation (docs/12 §6.6, docs/11 §3–4): the decisions behind the screen, free of React. Every figure carries its
 * sample size; a ratio on fewer than 30 trades is replaced by "n too small" (docs/11 intro, docs/13 §5 rule 5).
 */
import {
  bps,
  codeText,
  int,
  money,
  moneySigned,
  multiple,
  num,
  pct,
  pctSigned,
  probValue,
  rMultiple,
} from '../../lib/format.ts';
import type {
  BurnInSummary,
  CalibrationReport,
  EvalSummary,
  EvaluationGroupBy,
  GroupStats,
  Interval,
  ReliabilityBin,
  Trade,
} from '../../lib/types.ts';
import { type Bin, histogram } from '../../ui/charts/geometry.ts';

/** Fewer trades than this and a ratio is not shown. */
export const MIN_TRADES = 30;
/** Fewer sessions than this and the bootstrap interval does not exist (docs/11 §4.1). */
export const MIN_SESSIONS_CI = 10;
export const SMALL = 'n too small';

export type FigureState = 'ok' | 'small' | 'missing';

/** A gated ratio: hidden below `MIN_TRADES`, missing when the engine sent none. */
export interface Gated {
  state: FigureState;
  text: string;
  /** Why it is not shown (tooltip and screen-reader text). */
  why: string | null;
}

export function gate(value: number | null | undefined, n: number, fmt: (x: number) => string): Gated {
  if (n < MIN_TRADES) return { state: 'small', text: SMALL, why: `${SMALL}: ${int(n)} trades, needs ${MIN_TRADES}` };
  if (value === null || value === undefined || !Number.isFinite(value))
    return { state: 'missing', text: '—', why: 'Not reported for this sample' };
  return { state: 'ok', text: fmt(value), why: null };
}

/** A 5–95 % interval in R: `−0.12R … +0.31R`. */
export const intervalR = (ci: Interval | null | undefined): string =>
  ci ? `${rMultiple(ci.lo)} … ${rMultiple(ci.hi)}` : '—';

export type Tone = 'up' | 'down' | null;
const toneOf = (x: number | null | undefined): Tone =>
  x === null || x === undefined || Math.abs(x) < 1e-9 ? null : x > 0 ? 'up' : 'down';

export interface Tile {
  id: string;
  label: string;
  value: string;
  detail: string;
  state: FigureState;
  tone: Tone;
  why: string | null;
}

/** The headline tiles of docs/12 §6.6, in order. */
export function headlineTiles(s: EvalSummary): Tile[] {
  const o = s.overall;
  const n = o.trades;
  const nText = `n=${int(n)} trades`;
  const sess = `${int(s.sessions)} session${s.sessions === 1 ? '' : 's'}`;
  const tile = (id: string, label: string, g: Gated, detail: string, tone: Tone = null): Tile => ({
    id,
    label,
    value: g.text,
    detail: g.state === 'small' ? `${nText} · needs ${MIN_TRADES}` : detail,
    state: g.state,
    tone: g.state === 'ok' ? tone : null,
    why: g.why,
  });
  const always = (text: string): Gated => ({ state: 'ok', text, why: null });
  const ciText =
    o.expectancy_ci !== null
      ? `5–95% ${intervalR(o.expectancy_ci)} · ${nText}`
      : s.sessions < MIN_SESSIONS_CI
        ? `no interval: ${sess} (needs ${MIN_SESSIONS_CI}) · ${nText}`
        : `no interval · ${nText}`;
  return [
    tile('net', 'Net result', always(moneySigned(o.net)), `${pctSigned(s.net_return, 2)} · ${sess}`, toneOf(o.net)),
    tile('trades', 'Trades', always(int(n)), `${int(o.wins)} wins · ${sess}`),
    tile(
      'win',
      'Win rate',
      gate(o.win_rate, n, (x) => pct(x)),
      `${int(o.wins)} of ${int(n)} trades`,
    ),
    tile(
      'exp',
      'Expectancy',
      gate(o.expectancy_r, n, (x) => rMultiple(x)),
      ciText,
      toneOf(o.expectancy_r),
    ),
    tile(
      'pf',
      'Profit factor',
      gate(o.profit_factor, n, (x) => multiple(x, 2)),
      nText,
    ),
    tile('dd', 'Max drawdown', always(pct(s.max_drawdown)), `intraday ${pct(s.max_drawdown_intraday)} · ${sess}`),
    tile(
      'sharpe',
      'Sharpe',
      gate(s.sharpe, n, (x) => num(x, 2)),
      `${s.sharpe_note} · ${nText}`,
    ),
    tile(
      'psr',
      'Probabilistic Sharpe',
      gate(s.psr, n, probValue),
      `P(true Sharpe > 0) · D=${int(s.sessions)} · ${nText}`,
    ),
  ];
}

export const GROUP_BYS: readonly { id: EvaluationGroupBy; label: string }[] = [
  { id: 'strategy', label: 'Strategy' },
  { id: 'bucket', label: 'Bucket' },
  { id: 'regime', label: 'Regime' },
  { id: 'thesis', label: 'Thesis' },
  { id: 'exit_reason', label: 'Exit reason' },
];

/** The `?by=` value, defaulting to strategy. */
export function parseGroupBy(v: string | null): EvaluationGroupBy {
  return GROUP_BYS.some((g) => g.id === v) ? (v as EvaluationGroupBy) : 'strategy';
}

/** Splits the `all` row from the groups (the engine puts it first). */
export function splitGroups(rows: readonly GroupStats[]): { all: GroupStats | null; groups: GroupStats[] } {
  return { all: rows.find((g) => g.key === 'all') ?? null, groups: rows.filter((g) => g.key !== 'all') };
}

/** A group key as words (`exit_reason` values, bucket ids…). */
export const groupLabel = (key: string): string => codeText(key);

export interface DayBar {
  key: string;
  day: string;
  value: number;
  trades: number;
}

/** Daily net results from `groups(by=day)`, oldest first, without the `all` row. */
export function dailyBars(rows: readonly GroupStats[]): DayBar[] {
  return splitGroups(rows)
    .groups.map((g) => ({ key: g.key, day: g.key, value: g.net, trades: g.trades }))
    .sort((a, b) => a.day.localeCompare(b.day));
}

export const R_DOMAIN: [number, number] = [-2.5, 3.5];

/** The R histogram over a fixed domain, with counts outside it reported instead of silently dropped. */
export function rDistribution(trades: readonly Trade[], bins = 24): { bins: Bin[]; below: number; above: number } {
  const rs = trades.map((t) => t.r).filter((r) => Number.isFinite(r));
  return {
    bins: histogram(rs, bins, R_DOMAIN),
    below: rs.filter((r) => r < R_DOMAIN[0]).length,
    above: rs.filter((r) => r > R_DOMAIN[1]).length,
  };
}

/** MAE (x) against MFE (y), both in R. */
export function excursions(trades: readonly Trade[]): { x: number; y: number }[] {
  return trades
    .filter((t) => Number.isFinite(t.mae_r) && Number.isFinite(t.mfe_r))
    .map((t) => ({ x: t.mae_r, y: t.mfe_r }));
}

/** The median of finite values, or null. */
export function median(xs: readonly number[]): number | null {
  const v = xs.filter((x) => Number.isFinite(x)).sort((a, b) => a - b);
  if (v.length === 0) return null;
  const m = Math.floor(v.length / 2);
  return v.length % 2 ? v[m]! : (v[m - 1]! + v[m]!) / 2;
}

export interface CoverageRow {
  kind: 'abstention' | 'rejection';
  code: string;
  count: number;
  /** Share of all abstentions (or all rejections). */
  share: number | null;
}

/** Plans against abstentions and rejections by code, largest first (docs/12 §6.6 "Abstention coverage"). */
export function coverage(s: EvalSummary): {
  funnel: { label: string; count: number; share: string }[];
  rows: CoverageRow[];
  abstentions: number;
  rejections: number;
} {
  const abst = s.abstentions.reduce((a, x) => a + x.count, 0);
  const rej = s.rejections.reduce((a, x) => a + x.count, 0);
  const of = (x: number, total: number) => (total > 0 ? pct(x / total) : '—');
  const rows: CoverageRow[] = [
    ...s.abstentions.map((x) => ({
      kind: 'abstention' as const,
      code: x.code,
      count: x.count,
      share: abst ? x.count / abst : null,
    })),
    ...s.rejections.map((x) => ({
      kind: 'rejection' as const,
      code: x.code,
      count: x.count,
      share: rej ? x.count / rej : null,
    })),
  ].sort((a, b) => (a.kind === b.kind ? b.count - a.count : a.kind === 'abstention' ? -1 : 1));
  return {
    funnel: [
      { label: 'Proposed', count: s.plans_proposed, share: of(s.plans_proposed, s.plans_proposed) },
      { label: 'Funded', count: s.plans_funded, share: of(s.plans_funded, s.plans_proposed) },
      { label: 'Entered', count: s.plans_entered, share: of(s.plans_entered, s.plans_proposed) },
    ],
    rows,
    abstentions: abst,
    rejections: rej,
  };
}

export interface ScoreRow {
  label: string;
  value: string;
  baseline: string;
  /** Plain words: `better than baseline` / `worse than baseline` / `—`. */
  verdict: string;
  mark: '✓' | '✕' | '·';
}

/** Calibration status of the probabilities behind a mean P(target), e.g. "P(target) status: 180 shrunk, 56 uncalibrated". */
export function calibrationNote(c: CalibrationReport | undefined): string {
  if (!c) return 'P(target) status: —';
  const parts = c.status_counts.filter((s) => s.count > 0).map((s) => `${s.count} ${s.status}`);
  return `P(target) status: ${parts.length ? parts.join(', ') : '—'} · n=${c.n}`;
}

/** Brier and log loss against the base-rate baseline (lower is better), skill and ECE (docs/07 §7.3). */
export function calibrationScores(c: CalibrationReport): ScoreRow[] {
  const vs = (v: number, b: number): Pick<ScoreRow, 'verdict' | 'mark'> =>
    c.n === 0 || !Number.isFinite(v) || !Number.isFinite(b)
      ? { verdict: '—', mark: '·' }
      : v < b
        ? { verdict: 'better than baseline', mark: '✓' }
        : v > b
          ? { verdict: 'worse than baseline', mark: '✕' }
          : { verdict: 'equal to baseline', mark: '·' };
  const f3 = (x: number) => (c.n === 0 ? '—' : num(x, 3));
  return [
    { label: 'Brier score', value: f3(c.brier), baseline: f3(c.brier_baseline), ...vs(c.brier, c.brier_baseline) },
    {
      label: 'Log loss',
      value: f3(c.log_loss),
      baseline: f3(c.log_loss_baseline),
      ...vs(c.log_loss, c.log_loss_baseline),
    },
    {
      label: 'Brier skill',
      value: f3(c.brier_skill),
      baseline: c.n === 0 ? '—' : '0.000',
      ...vs(-c.brier_skill, 0),
    },
    {
      label: 'Expected calibration error',
      value: f3(c.ece),
      baseline: c.n === 0 ? '—' : '0.000',
      verdict: 'lower is better',
      mark: '·',
    },
  ];
}

/** Bins with at least one case, and the count of empty ones (shown, not hidden). */
export function binSummary(bins: readonly ReliabilityBin[]): { filled: number; empty: number; total: number } {
  const filled = bins.filter((b) => b.n > 0).length;
  return { filled, empty: bins.length - filled, total: bins.reduce((a, b) => a + b.n, 0) };
}

/** Cells of the attribution table that are ratios (gated by the group's trade count). */
export function groupCells(g: GroupStats) {
  const n = g.trades;
  return {
    winRate: gate(g.win_rate, n, (x) => pct(x)),
    expectancy: gate(g.expectancy_r, n, (x) => rMultiple(x)),
    ci: n < MIN_TRADES ? null : g.expectancy_ci ? intervalR(g.expectancy_ci) : null,
    profitFactor: gate(g.profit_factor, n, (x) => multiple(x, 2)),
    payoff: gate(g.payoff, n, (x) => multiple(x, 2)),
    targetRate: gate(g.target_rate, n, (x) => pct(x)),
    meanP: g.mean_p_target === null ? '—' : probValue(g.mean_p_target),
    net: moneySigned(g.net),
    fees: money(g.fees, 2),
    avgWin: rMultiple(g.avg_win_r),
    avgLoss: rMultiple(g.avg_loss_r),
    tail: rMultiple(g.tail_r),
    hold: g.median_hold_min === null ? '—' : `${num(g.median_hold_min, 0)} min`,
    slip: `${bps(g.slip_entry_bps)} / ${bps(g.slip_exit_bps)}`,
  };
}

// ─────────────────────────── calibration sources ───────────────────────────

/** "Burn-in: 5 sessions, 19 resolved cases (8 entered)" from the run's burn-in summary, or why there is none. */
export function burnInText(b: BurnInSummary | null): string {
  if (!b) return 'Burn-in: none recorded for this run (a cold start, or the first step has not been reported yet).';
  return `Burn-in: ${int(b.sessions)} session${b.sessions === 1 ? '' : 's'}, ${int(b.resolved)} resolved case${b.resolved === 1 ? '' : 's'} (${int(b.plans)} shadow plans, ${int(b.entered)} entered). Burn-in output is used for learning only; it is not stored or shown elsewhere.`;
}

/** How the report's resolved cases split: from burn-in sessions, from shadow plans, and the rest from real plans. */
export function caseSourcesText(r: Pick<CalibrationReport, 'n' | 'from_burn_in' | 'from_shadow'>): string {
  const real = Math.max(0, r.n - r.from_burn_in - r.from_shadow);
  return `Of ${int(r.n)} scored case${r.n === 1 ? '' : 's'}: ${int(r.from_burn_in)} from burn-in, ${int(r.from_shadow)} from shadow plans, ${int(real)} from real plans.`;
}
