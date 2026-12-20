/**
 * Stored runs for the Lab and Evaluation fixtures (WP-22): deterministic trades, summaries, equity and calibration
 * for completed runs, so the console can show a run with enough trades for ratios (n ≥ 30) next to one without.
 * Typed against `lib/types.ts`; the numbers are synthetic and plausible, not computed by the engine.
 */
import { etInstant, toTs } from '../src/lib/time.ts';
import type {
  BucketId,
  CalibrationReport,
  EvalSummary,
  ExitReason,
  GroupStats,
  PatternKind,
  PortfolioPoint,
  RegimeState,
  RunConfig,
  RunInfo,
  Trade,
} from '../src/lib/types.ts';
import { bucketAtMinute, POLICY_DEFAULTS, runConfig, runInfo } from './builders.ts';
import { calibrationReport, stats } from './reports.ts';
import { Rng } from './rng.ts';

export interface StoredRun {
  info: RunInfo;
  trades: Trade[];
  days: string[];
}

/** Weekdays from `start` (YYYY-MM-DD), `n` of them. */
export function weekdays(start: string, n: number): string[] {
  const out: string[] = [];
  let t = Date.parse(`${start}T12:00:00Z`);
  while (out.length < n) {
    const d = new Date(t).getUTCDay();
    if (d !== 0 && d !== 6) out.push(new Date(t).toISOString().slice(0, 10));
    t += 86_400_000;
  }
  return out;
}

const STRATS: readonly [string, BucketId, PatternKind][] = [
  ['orb_long', 'open', 'trend_up'],
  ['vwap_pullback_long', 'late_morning', 'trend_up'],
  ['plunge_reclaim_long', 'late_morning', 'plunge_recover'],
  ['range_break_long', 'afternoon', 'range'],
  ['power_hour_long', 'power_hour', 'trend_up'],
];
const ENTRY_WALL: Record<string, [number, number]> = {
  open: [9 * 60 + 35, 10 * 60 + 25],
  late_morning: [10 * 60 + 30, 11 * 60 + 25],
  afternoon: [14 * 60, 14 * 60 + 55],
  power_hour: [15 * 60, 15 * 60 + 35],
};
const REGIMES: readonly RegimeState[] = ['bull', 'bull', 'chop', 'chop', 'bear', 'stress'];

/** `n` closed trades spread over `days`, seeded. Risk per trade is about $500. */
export function storedTrades(seed: number, n: number, days: readonly string[]): Trade[] {
  const rng = new Rng(seed * 7919 + 13);
  const out: Trade[] = [];
  for (let i = 0; i < n; i++) {
    const day = days[Math.min(days.length - 1, Math.floor((i * days.length) / n))]!;
    const [strategy, , thesis] = rng.pick(STRATS);
    const fixedBucket = STRATS.find((x) => x[0] === strategy)![1];
    const [w0, w1] = ENTRY_WALL[fixedBucket]!;
    const wall = rng.int(w0, w1);
    const bucket = bucketAtMinute(wall) ?? fixedBucket;
    const hold = Math.min(rng.int(4, 95), 15 * 60 + 58 - wall);
    const u = rng.next();
    let r: number;
    let exit: ExitReason;
    if (u < 0.37) {
      r = 1.4 + 0.35 * rng.normal();
      exit = 'target';
    } else if (u < 0.82) {
      r = -1 - Math.abs(0.12 * rng.normal());
      exit = 'stop';
    } else if (u < 0.95) {
      r = 0.25 * rng.normal();
      exit = rng.pick(['time_stop', 'bucket_end', 'session_end'] as const);
    } else {
      r = 0.4 * rng.normal();
      exit = rng.pick(['invalidated', 'manual'] as const);
    }
    r = Math.round(r * 100) / 100;
    const entry = Math.round(rng.range(6, 70) * 100) / 100;
    const rps = Math.max(0.05, Math.round(entry * rng.range(0.006, 0.015) * 100) / 100);
    const qty = Math.max(1, Math.round(500 / rps));
    const fees = Math.round(qty * 0.0003 * 100) / 100 + 0.1;
    const net = Math.round(r * qty * rps * 100) / 100;
    const hit = exit === 'target';
    const pTarget = Math.min(0.85, Math.max(0.15, 0.36 + 0.12 * rng.normal() + (hit ? 0.05 : 0)));
    const entryMs = etInstant(day, Math.floor(wall / 60), wall % 60);
    out.push({
      id: i + 1,
      plan: i + 1,
      symbol: rng.int(0, 39),
      strategy: { id: strategy, version: 1 },
      bucket,
      thesis,
      regime: rng.pick(REGIMES),
      entry_ts: toTs(entryMs),
      exit_ts: toTs(entryMs + hold * 60_000),
      qty,
      entry_px: entry,
      exit_px: Math.round((entry + net / qty) * 100) / 100,
      gross: Math.round((net + fees) * 100) / 100,
      fees,
      net,
      r,
      mae_r: Math.round(Math.min(1.3, Math.abs(rng.normal()) * 0.45 + (r < 0 ? 0.7 : 0)) * 100) / 100,
      mfe_r: Math.round(Math.max(0, r + Math.abs(rng.normal()) * 0.4) * 100) / 100,
      slip_entry_bps: Math.round(rng.range(2, 9) * 10) / 10,
      slip_exit_bps: Math.round(rng.range(2, 12) * 10) / 10,
      exit_reason: exit,
      p_target: Math.round(pTarget * 100) / 100,
      hit_target: hit,
      hold_min: hold,
    });
  }
  return out;
}

const mean = (xs: readonly number[]) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : 0);

/** Standard normal CDF (Abramowitz–Stegun 7.1.26). */
export function phi(x: number): number {
  const t = 1 / (1 + (0.3275911 * Math.abs(x)) / Math.SQRT2);
  const y =
    1 -
    ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) *
      t *
      Math.exp(-(x * x) / 2);
  return x >= 0 ? 0.5 * (1 + y) : 0.5 * (1 - y);
}

/** Daily closing equity, one per day of `days` (start equity first). */
export function dailyEquity(trades: readonly Trade[], days: readonly string[], start: number): number[] {
  const byDay = new Map<string, number>();
  for (const t of trades) byDay.set(t.exit_ts.slice(0, 10), (byDay.get(t.exit_ts.slice(0, 10)) ?? 0) + t.net);
  const eq = [start];
  for (const d of days) eq.push(eq[eq.length - 1]! + (byDay.get(d) ?? 0));
  return eq;
}

/** An `EvalSummary` from closed trades (docs/11 §3–4), ratios `null` below 30 trades. */
export function storedSummary(trades: readonly Trade[], days: readonly string[], start = 100_000): EvalSummary {
  const eq = dailyEquity(trades, days, start);
  const rets = eq.slice(1).map((e, i) => e / eq[i]! - 1);
  const m = mean(rets);
  const sd = Math.sqrt(rets.reduce((a, r) => a + (r - m) ** 2, 0) / Math.max(1, rets.length - 1));
  const enough = trades.length >= 30;
  const sr = sd > 0 ? m / sd : null;
  const downside = Math.sqrt(mean(rets.map((r) => Math.min(r, 0) ** 2)));
  const skew = sd > 0 ? mean(rets.map((r) => ((r - m) / sd) ** 3)) : 0;
  const kurt = sd > 0 ? mean(rets.map((r) => ((r - m) / sd) ** 4)) : 3;
  const psr =
    sr === null || rets.length < 2
      ? null
      : phi((sr * Math.sqrt(rets.length - 1)) / Math.sqrt(Math.max(1e-9, 1 - skew * sr + ((kurt - 1) / 4) * sr * sr)));
  let peak = eq[0]!;
  let dd = 0;
  for (const e of eq) {
    peak = Math.max(peak, e);
    dd = Math.max(dd, 1 - e / peak);
  }
  const overall = { ...stats('all', trades) };
  if (!enough) Object.assign(overall, { win_rate: null, payoff: null, profit_factor: null });
  if (days.length < 10) overall.expectancy_ci = null;
  const n = trades.length;
  const last = trades[trades.length - 1];
  return {
    as_of: last ? last.exit_ts : toTs(etInstant(days[0] ?? '2025-01-02', 16)),
    synthetic: true,
    sessions: days.length,
    start_equity: start,
    equity: Math.round(eq[eq.length - 1]! * 100) / 100,
    net_return: eq[eq.length - 1]! / start - 1,
    overall,
    max_drawdown: dd,
    max_drawdown_intraday: dd * 1.18,
    sharpe: enough && sr !== null ? sr * Math.sqrt(252) : null,
    sortino: enough && downside > 0 ? (m / downside) * Math.sqrt(252) : null,
    psr: enough ? psr : null,
    sharpe_note: enough
      ? `daily returns, ${days.length} sessions, risk-free rate 0`
      : 'Fewer than 30 trades: ratios are not reported.',
    exposure: 0.34,
    turnover: 3.1,
    fill_rate: n ? 0.93 : null,
    cost_share: n ? 0.11 : null,
    plans_proposed: Math.round(n * 2.6),
    plans_funded: Math.round(n * 1.25),
    plans_entered: n,
    abstentions: [
      { code: 'no_setup', count: Math.round(n * 4.1) },
      { code: 'negative_edge', count: Math.round(n * 1.3) },
      { code: 'low_confidence', count: Math.round(n * 0.7) },
      { code: 'costs_exceed_edge', count: Math.round(n * 0.4) },
      { code: 'regime_blocked', count: Math.round(n * 0.2) },
      { code: 'not_warm', count: 0 },
    ],
    rejections: [
      { code: 'spread_wide', count: Math.round(n * 0.5) },
      { code: 'max_open_positions', count: Math.round(n * 0.3) },
      { code: 'bucket_envelope', count: Math.round(n * 0.2) },
      { code: 'pump_risk', count: Math.round(n * 0.05) },
    ],
  };
}

/** `GroupStats` by a key (docs/11 §3 `groups(by)`), with `all` first; ratios null below 30 trades in a group. */
export function storedGroups(trades: readonly Trade[], by: string): GroupStats[] {
  const key = (t: Trade): string =>
    by === 'bucket'
      ? t.bucket
      : by === 'regime'
        ? t.regime
        : by === 'thesis'
          ? (t.thesis ?? 'none')
          : by === 'exit_reason'
            ? t.exit_reason
            : by === 'day'
              ? t.exit_ts.slice(0, 10)
              : (t.strategy?.id ?? 'manual');
  const groups = new Map<string, Trade[]>();
  for (const t of trades) groups.set(key(t), [...(groups.get(key(t)) ?? []), t]);
  const gate = (g: GroupStats): GroupStats =>
    g.trades >= 30 ? g : { ...g, win_rate: null, payoff: null, profit_factor: null, expectancy_ci: null };
  return [gate(stats('all', trades)), ...[...groups.entries()].sort().map(([k, ts]) => gate(stats(k, ts)))];
}

/** Equity after each trade (and the start), with drawdown from the running peak. */
export function storedEquity(trades: readonly Trade[], start = 100_000, firstDay = '2025-01-02'): PortfolioPoint[] {
  const pts: PortfolioPoint[] = [];
  let eq = start;
  let peak = start;
  pts.push({ ts: toTs(etInstant(firstDay, 9, 30)), equity: eq, cash: eq, gross_exposure: 0, drawdown: 0 });
  for (const t of [...trades].sort((a, b) => a.exit_ts.localeCompare(b.exit_ts))) {
    eq += t.net;
    peak = Math.max(peak, eq);
    pts.push({
      ts: t.exit_ts,
      equity: Math.round(eq * 100) / 100,
      cash: Math.round(eq * 100) / 100,
      gross_exposure: 0,
      drawdown: 1 - eq / peak,
    });
  }
  return pts;
}

/** A calibration report scaled to `n` resolved cases (bins keep the fixture's shape). */
export function storedCalibration(n: number): CalibrationReport {
  const base = calibrationReport(null as never);
  if (n === base.n) return base;
  const k = n / base.n;
  const bins = base.bins.map((b) => {
    const bn = Math.round(b.n * k);
    const half = bn > 0 ? Math.min(0.45, 0.82 / Math.sqrt(bn)) : 0;
    return {
      ...b,
      n: bn,
      ci: { lo: Math.max(0, b.observed - half), hi: Math.min(1, b.observed + half) },
    };
  });
  return {
    ...base,
    n: bins.reduce((a, b) => a + b.n, 0),
    bins,
    by_strategy: base.by_strategy.map((x) => ({ ...x, n: Math.round(x.n * k) })),
    status_counts: n < 20 ? [{ status: 'uncalibrated', count: n }] : base.status_counts,
  };
}

function config(id: string, seed: number, sessions: number, label: string, start: string): RunConfig {
  return { ...runConfig(id, seed, start, sessions, label) };
}

/** The stored runs every fresh fixture session starts with (completed paper runs). */
export function storedRuns(): StoredRun[] {
  const daysA = weekdays('2024-12-02', 20);
  const a = config('run_p4c8e2a7b1d3', 3, 20, 'Baseline paper, 20 sessions', daysA[0]!);
  a.config_hash = '9a41c7e2d0b85f36a1e4c9d27b60f8e3a5d1c4b7e9f20a6d8c3b5e7f1a9d2c40';
  const tradesA = storedTrades(3, 236, daysA);

  const daysB = weekdays('2024-12-30', 5);
  const b = config('run_q9w2e7r5t1y6', 11, 5, 'Tighter risk per trade', daysB[0]!);
  b.policy = { ...POLICY_DEFAULTS, risk_per_trade: 0.0025, max_open_positions: 5, max_spread_bps: 20 };
  b.config_hash = '4e2b9c71a0d35f8e6b1c7a94d2e0f5b38c6a1d9e7f4b2c05a8d3e6f1b9c7a240';
  const tradesB = storedTrades(11, 18, daysB);

  return [
    { info: runInfo(a, 'completed', tradesA.at(-1)!.exit_ts, 20, 48_211), trades: tradesA, days: daysA },
    { info: runInfo(b, 'completed', tradesB.at(-1)!.exit_ts, 5, 6_904), trades: tradesB, days: daysB },
  ].map((r) => ({ ...r, info: { ...r.info, created_wall: `${r.days[0]}T13:00:00.000Z` } }));
}
