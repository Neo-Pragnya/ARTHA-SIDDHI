/**
 * Pure derivations for the price chart shared by Desk and Symbol (docs/12 §6.1–6.2): timeframes, overlays (VWAP,
 * EMA 9/20, opening range), plan levels, markers aligned to bars (plans, fills, halts, catalysts), bucket guides
 * and the small panes under the Symbol chart. No React, no fetching.
 */
import { MISSING, price } from '../../lib/format.ts';
import { entryPrice } from '../../lib/plan.ts';
import { etInstant, formatTime, parseTs, toTs } from '../../lib/time.ts';
import type {
  Bar,
  BucketWindow,
  CatalystItem,
  Fill,
  Halt,
  IndicatorSeries,
  InferenceResult,
  IntradayFeatures,
  PatternKind,
  Timeframe,
  TradePlan,
  TradingDay,
  Ts,
} from '../../lib/types.ts';
import type { ChartMarker, ChartPriceLine, Overlay } from '../../ui/charts/PriceChart.tsx';

// ─────────────────────────── timeframes ───────────────────────────

export const TIMEFRAMES: readonly Timeframe[] = ['1m', '5m', '15m', '1d'];
export const TIMEFRAME_LABEL: Record<Timeframe, string> = { '1m': '1m', '5m': '5m', '15m': '15m', '1d': '1D' };

/** `?tf=` → timeframe (unknown values fall back to `fallback`). */
export function parseTf(s: string | null | undefined, fallback: Timeframe = '1m'): Timeframe {
  return (TIMEFRAMES as readonly string[]).includes(s ?? '') ? (s as Timeframe) : fallback;
}

/** `[` and `]`: the previous or next timeframe, stopping at the ends. */
export function stepTf(tf: Timeframe, delta: -1 | 1, allowed: readonly Timeframe[] = TIMEFRAMES): Timeframe {
  const i = allowed.indexOf(tf);
  if (i < 0) return allowed[0] ?? tf;
  return allowed[Math.max(0, Math.min(allowed.length - 1, i + delta))]!;
}

// ─────────────────────────── alignment ───────────────────────────

/**
 * The open time of the bar that contains `ts`: the latest bar whose open is at or before it. `null` before the first
 * bar or more than one bar interval after the last (markers in the future are not drawn).
 */
export function alignToBars(bars: readonly Bar[], ts: Ts, tf: Timeframe): Ts | null {
  const t = parseTs(ts);
  if (t === null || bars.length === 0) return null;
  const first = parseTs(bars[0]!.ts) ?? 0;
  if (t < first) return null;
  let lo = 0;
  let hi = bars.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if ((parseTs(bars[mid]!.ts) ?? 0) <= t) lo = mid;
    else hi = mid - 1;
  }
  const bar = bars[lo]!;
  const span = tf === '1d' ? 24 * 60 : tf === '15m' ? 15 : tf === '5m' ? 5 : 1;
  if (lo === bars.length - 1 && t >= (parseTs(bar.ts) ?? 0) + span * 60_000) return null;
  return bar.ts;
}

// ─────────────────────────── overlays ───────────────────────────

/**
 * VWAP, EMA 9 and EMA 20 from the indicators response (series that are absent are skipped); points before `from`
 * (the first bar drawn) are dropped so the overlays never widen the time axis.
 */
export function indicatorOverlays(ind: IndicatorSeries | undefined, tf: Timeframe, from?: Ts): Overlay[] {
  if (!ind) return [];
  const start = from ? (parseTs(from) ?? 0) : Number.NEGATIVE_INFINITY;
  const defs: { key: string; label: string; tone: Overlay['tone']; dashed?: boolean }[] = [
    { key: 'vwap', label: 'VWAP', tone: 'accent' },
    { key: 'ema9', label: 'EMA 9', tone: 'p-2' },
    { key: 'ema20', label: 'EMA 20', tone: 'p-4', dashed: true },
  ];
  const out: Overlay[] = [];
  for (const d of defs) {
    if (d.key === 'vwap' && tf === '1d') continue;
    const values = ind.series[d.key];
    if (!values) continue;
    out.push({
      id: d.key,
      label: d.label,
      tone: d.tone,
      dashed: d.dashed,
      points: ind.ts.map((ts, i) => ({ ts, value: values[i] ?? null })).filter((p) => (parseTs(p.ts) ?? 0) >= start),
    });
  }
  return out;
}

/**
 * The opening range as two flat lines from the end of its window (09:45 ET) to the last bar of the day; nothing
 * before the range exists or on the daily timeframe.
 */
export function openingRangeOverlays(
  bars: readonly Bar[],
  f: Pick<IntradayFeatures, 'or_high' | 'or_low'> | null | undefined,
  day: TradingDay | null | undefined,
  tf: Timeframe,
): Overlay[] {
  if (!f || f.or_high === null || f.or_low === null || !day || tf === '1d') return [];
  const from = etInstant(day, 9, 45);
  const pts = bars.filter((b) => (parseTs(b.ts) ?? 0) >= from && b.ts.slice(0, 10) === toTs(from).slice(0, 10));
  if (pts.length === 0) return [];
  const line = (v: number) => pts.map((b) => ({ ts: b.ts, value: v }));
  return [
    { id: 'or_high', label: 'OR high', tone: 'muted', dashed: true, points: line(f.or_high) },
    { id: 'or_low', label: 'OR low', tone: 'muted', dashed: true, points: line(f.or_low) },
  ];
}

// ─────────────────────────── plan levels ───────────────────────────

/** Entry, stop and every target as price lines labelled with the plan id. */
export function planLevels(plan: TradePlan | null | undefined): ChartPriceLine[] {
  if (!plan) return [];
  const id = `#${plan.id}`;
  const lines: ChartPriceLine[] = [
    { price: entryPrice(plan), kind: 'entry', label: `${id} entry` },
    { price: plan.stop_px, kind: 'stop', label: `${id} stop` },
  ];
  plan.targets.forEach((t, i) => {
    lines.push({ price: t.px, kind: 'target', label: plan.targets.length > 1 ? `${id} T${i + 1}` : `${id} target` });
  });
  return lines;
}

/** Text rows for the levels legend (the accessible equivalent of the price lines). */
export function levelRows(lines: readonly ChartPriceLine[], tick?: number): { label: string; value: string }[] {
  return lines.map((l) => ({ label: l.label ?? l.kind, value: price(l.price, tick) }));
}

// ─────────────────────────── markers ───────────────────────────

export interface MarkerInput {
  bars: readonly Bar[];
  tf: Timeframe;
  symbol: number | null | undefined;
  plans?: readonly TradePlan[];
  fills?: readonly Fill[];
  halts?: readonly Halt[];
  catalysts?: readonly CatalystItem[];
}

export interface ChartEvent extends ChartMarker {
  kind: 'plan' | 'fill' | 'halt' | 'catalyst';
  /** Plain sentence for the events list. */
  description: string;
  /** The event's own time (not the bar it is drawn on). */
  at: Ts;
}

/** Markers for plans, fills, halts and catalysts of one symbol, drawn on the bar that contains each event. */
export function chartEvents(m: MarkerInput): ChartEvent[] {
  const out: ChartEvent[] = [];
  const add = (at: Ts, e: Omit<ChartEvent, 'ts' | 'at'>) => {
    const ts = alignToBars(m.bars, at, m.tf);
    if (ts) out.push({ ...e, ts, at });
  };
  for (const p of m.plans ?? []) {
    if (p.symbol !== m.symbol) continue;
    add(p.created, {
      kind: 'plan',
      position: 'aboveBar',
      shape: 'circle',
      tone: 'accent',
      text: `P${p.id}`,
      description: `Plan ${p.id} (${p.strategy.id}) proposed, ${p.status}`,
    });
  }
  for (const f of m.fills ?? []) {
    if (f.symbol !== m.symbol) continue;
    const buy = f.side === 'buy';
    add(f.ts, {
      kind: 'fill',
      position: buy ? 'belowBar' : 'aboveBar',
      shape: buy ? 'arrowUp' : 'arrowDown',
      tone: buy ? 'up' : 'down',
      text: `${buy ? 'B' : 'S'} ${f.qty}`,
      description: `${buy ? 'Bought' : 'Sold'} ${f.qty} at ${price(f.px)} (order ${f.order})`,
    });
  }
  for (const h of m.halts ?? []) {
    if (h.symbol !== m.symbol) continue;
    add(h.start, {
      kind: 'halt',
      position: 'aboveBar',
      shape: 'square',
      tone: 'warn',
      text: 'HALT',
      description: `Trading halt (${h.code.replace(/_/g, ' ')}) ${h.end ? `until ${formatTime(h.end)}` : 'in force'}`,
    });
  }
  for (const c of m.catalysts ?? []) {
    if (c.symbol !== m.symbol) continue;
    add(c.ts, {
      kind: 'catalyst',
      position: 'belowBar',
      shape: 'circle',
      tone: 'p-3',
      text: 'C',
      description: `Catalyst (${c.kind}): ${c.headline}`,
    });
  }
  return out.sort((a, b) => (parseTs(a.at) ?? 0) - (parseTs(b.at) ?? 0));
}

// ─────────────────────────── bucket guides ───────────────────────────

/**
 * Bucket boundaries of `day` inside the bars' range (vertical guides). Windows that wrap midnight (overnight) and
 * the daily timeframe give none; a boundary is drawn on the bar that contains it.
 */
export function bucketGuides(
  windows: readonly BucketWindow[] | undefined,
  day: TradingDay | null | undefined,
  bars: readonly Bar[],
  tf: Timeframe,
): Ts[] {
  if (!windows || !day || tf === '1d' || bars.length === 0) return [];
  const minutes = new Set<number>();
  for (const w of windows) {
    const s = w.start[0] * 60 + w.start[1];
    const e = w.end[0] * 60 + w.end[1];
    if (e <= s) continue;
    minutes.add(s);
    minutes.add(e);
  }
  const first = parseTs(bars[0]!.ts) ?? 0;
  const out = new Set<Ts>();
  for (const m of [...minutes].sort((a, b) => a - b)) {
    const at = etInstant(day, Math.floor(m / 60), m % 60);
    if (at <= first) continue;
    const ts = alignToBars(bars, toTs(at), tf);
    if (ts) out.add(ts);
  }
  return [...out];
}

// ─────────────────────────── panes ───────────────────────────

export interface PanePoint {
  ts: Ts;
  value: number | null;
}

/** Last, minimum and maximum of a pane's finite values, as display text. */
export function paneSummary(points: readonly PanePoint[], fmt: (x: number) => string) {
  const v = points.map((p) => p.value).filter((x): x is number => x !== null && Number.isFinite(x));
  if (v.length === 0) return { last: MISSING, min: MISSING, max: MISSING, n: 0 };
  return { last: fmt(v[v.length - 1]!), min: fmt(Math.min(...v)), max: fmt(Math.max(...v)), n: v.length };
}

/** RSI pane points from the indicators response (empty when the engine did not send `rsi`). */
export function rsiPoints(ind: IndicatorSeries | undefined): PanePoint[] {
  const rsi = ind?.series.rsi;
  if (!ind || !rsi) return [];
  return ind.ts.map((ts, i) => ({ ts, value: rsi[i] ?? null }));
}

/** The kind with the highest probability in the latest snapshot. */
export function topIntradayKind(history: readonly InferenceResult[]): PatternKind | null {
  const last = history[history.length - 1];
  if (!last || last.intraday.length === 0) return null;
  return [...last.intraday].sort((a, b) => b.prob.p - a.prob.p)[0]!.kind;
}

/** Probability history of one hypothesis kind, oldest first. */
export function probHistory(history: readonly InferenceResult[], kind: PatternKind | null): PanePoint[] {
  if (!kind) return [];
  return history.map((h) => ({
    ts: h.as_of,
    value: h.intraday.find((x) => x.kind === kind)?.prob.p ?? h.multiday.find((x) => x.kind === kind)?.prob.p ?? null,
  }));
}

/**
 * Realised-variance pace from one-minute bars of the regular session: Σ r² so far ÷ (σ_day² × elapsed fraction),
 * with a flat intraday profile. An approximation for the pane only; the engine's `rv_pace` (seasonal profile) is
 * shown beside it.
 */
export function rvPacePoints(bars: readonly Bar[], sigmaDay: number | null | undefined, day: TradingDay): PanePoint[] {
  if (!sigmaDay || !(sigmaDay > 0)) return [];
  const open = etInstant(day, 9, 30);
  const reg = bars.filter((b) => b.session === 'regular' && (parseTs(b.ts) ?? 0) >= open);
  const out: PanePoint[] = [];
  let ss = 0;
  for (let i = 0; i < reg.length; i++) {
    const b = reg[i]!;
    const prev = i === 0 ? b.o : reg[i - 1]!.c;
    if (prev > 0 && b.c > 0) ss += Math.log(b.c / prev) ** 2;
    const frac = (i + 1) / 390;
    out.push({ ts: b.ts, value: i < 4 ? null : ss / (sigmaDay * sigmaDay * frac) });
  }
  return out;
}

/**
 * Position on the chart's own axis: the index of the last bar at or before `t`, as a fraction of the bar count.
 * The price chart spaces bars evenly and closes the gaps between sessions, so a pane drawn on clock time would not
 * line up with it (a weekend took most of the width). Null outside the bars.
 */
export function barAxis(barTimes: readonly Ts[]): (t: number) => number | null {
  const ms = barTimes.map((x) => parseTs(x) ?? 0);
  const n = ms.length;
  return (t) => {
    if (n === 0 || t < ms[0]! || t > ms[n - 1]! + 60_000) return null;
    let lo = 0;
    let hi = n - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (ms[mid]! <= t) lo = mid;
      else hi = mid - 1;
    }
    return n > 1 ? lo / (n - 1) : 0;
  };
}
