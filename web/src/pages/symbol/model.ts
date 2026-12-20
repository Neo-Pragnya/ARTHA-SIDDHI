/**
 * Pure logic of the Symbol screen (docs/12 §6.2): the whole `FeatureSet` grouped as in docs/06 §3–4 with missing and
 * stale marks, the symbol's plans and trades as table rows, and the Truth tab's comparison of what inference said at
 * the time with what the generator did (docs/05 §10, docs/07 §4–5), including lead time.
 */
import {
  compact,
  int,
  MINUS,
  MISSING,
  multiple,
  num,
  pct,
  pctSigned,
  price,
  prob as probText,
  probValue,
} from '../../lib/format.ts';
import { etInstant, formatTime, parseTs, toTs } from '../../lib/time.ts';
import type {
  DailyFeatures,
  FeatureSet,
  InferenceResult,
  IntradayFeatures,
  PatternKind,
  Prob,
  Trade,
  TradePlan,
  TradingDay,
  TruthSymbolDay,
  Ts,
} from '../../lib/types.ts';

// ─────────────────────────── tabs ───────────────────────────

export const SYMBOL_TABS = [
  { id: 'features', label: 'Features' },
  { id: 'plans', label: 'Plans' },
  { id: 'trades', label: 'Trades' },
  { id: 'catalysts', label: 'Catalysts' },
  { id: 'truth', label: 'Truth' },
] as const;

// ─────────────────────────── features ───────────────────────────

/** How a feature value is written. */
export type FeatureKind =
  | 'price'
  | 'pct'
  | 'pct_signed'
  | 'logret'
  | 'num'
  | 'num1'
  | 'int'
  | 'min'
  | 'bool'
  | 'multiple'
  | 'bps'
  | 'compact'
  | 'atr'
  | 'frac'
  | 'sign'
  | 'small';

export interface FeatureDef {
  key: string;
  label: string;
  kind: FeatureKind;
}

export interface FeatureGroupDef {
  id: string;
  label: string;
  scope: 'intraday' | 'daily';
  fields: FeatureDef[];
}

const f = (key: string, label: string, kind: FeatureKind): FeatureDef => ({ key, label, kind });

/** Groups follow the order of the tables in docs/06 §3 (intraday) and §4 (daily). */
export const FEATURE_GROUPS: readonly FeatureGroupDef[] = [
  {
    id: 'price',
    label: 'Price and returns',
    scope: 'intraday',
    fields: [
      f('last', 'Last close', 'price'),
      f('session_open', 'Session open', 'price'),
      f('prev_close', 'Previous close', 'price'),
      f('gap_pct', 'Gap', 'pct_signed'),
      f('ret_open', 'Return from open (log)', 'logret'),
      f('ret_5m', 'Return 5m (log)', 'logret'),
      f('ret_15m', 'Return 15m (log)', 'logret'),
      f('ret_30m', 'Return 30m (log)', 'logret'),
    ],
  },
  {
    id: 'range',
    label: 'Day range',
    scope: 'intraday',
    fields: [
      f('day_high', 'Day high', 'price'),
      f('day_low', 'Day low', 'price'),
      f('range_pos', 'Position in range', 'frac'),
      f('hod_age_min', 'Minutes since high', 'min'),
      f('lod_age_min', 'Minutes since low', 'min'),
    ],
  },
  {
    id: 'premarket',
    label: 'Pre-market and opening range',
    scope: 'intraday',
    fields: [
      f('premkt_high', 'Pre-market high', 'price'),
      f('premkt_low', 'Pre-market low', 'price'),
      f('premkt_volume', 'Pre-market volume', 'compact'),
      f('or_high', 'Opening range high', 'price'),
      f('or_low', 'Opening range low', 'price'),
      f('or_break', 'Opening range break', 'sign'),
    ],
  },
  {
    id: 'vwap',
    label: 'VWAP',
    scope: 'intraday',
    fields: [
      f('vwap', 'Session VWAP', 'price'),
      f('vwap_dist_atr', 'Distance from VWAP', 'atr'),
      f('vwap_slope', 'VWAP slope (bps/min)', 'num'),
      f('above_vwap_frac', 'Minutes above VWAP', 'frac'),
      f('vwap_cross_count', 'VWAP crosses', 'int'),
    ],
  },
  {
    id: 'volatility',
    label: 'Volatility and volume',
    scope: 'intraday',
    fields: [
      f('atr_5m', 'ATR(14) 5m', 'price'),
      f('rv_intraday', 'Realised volatility (ann.)', 'pct'),
      f('rv_pace', 'Realised-variance pace', 'multiple'),
      f('rvol_tod', 'Relative volume (time of day)', 'multiple'),
      f('dollar_volume', 'Dollar volume today', 'compact'),
    ],
  },
  {
    id: 'trend',
    label: 'Trend and momentum (5m)',
    scope: 'intraday',
    fields: [
      f('ema9_5m', 'EMA 9', 'price'),
      f('ema20_5m', 'EMA 20', 'price'),
      f('ema_trend', 'EMA trend', 'atr'),
      f('rsi_5m', 'RSI', 'num1'),
      f('adx_5m', 'ADX', 'num1'),
      f('macd_hist_5m', 'MACD histogram', 'num'),
      f('efficiency_30m', 'Efficiency ratio 30m', 'num'),
    ],
  },
  {
    id: 'structure',
    label: 'Structure',
    scope: 'intraday',
    fields: [
      f('higher_lows', 'Higher lows', 'int'),
      f('lower_highs', 'Lower highs', 'int'),
      f('last_pivot_high', 'Last pivot high', 'price'),
      f('last_pivot_low', 'Last pivot low', 'price'),
      f('pullback_depth', 'Pullback depth', 'frac'),
      f('high_30m', 'High 30m', 'price'),
      f('low_30m', 'Low 30m', 'price'),
      f('range_30m_atr', 'Range 30m', 'atr'),
    ],
  },
  {
    id: 'session',
    label: 'Quote and session',
    scope: 'intraday',
    fields: [
      f('spread_bps', 'Spread', 'bps'),
      f('minute_of_session', 'Minute of session', 'int'),
      f('frac_session', 'Fraction of session', 'frac'),
    ],
  },
  {
    id: 'd_returns',
    label: 'Daily returns',
    scope: 'daily',
    fields: [
      f('close', 'Close', 'price'),
      f('prev_close', 'Previous close', 'price'),
      f('ret_1d', 'Return 1d (log)', 'logret'),
      f('ret_5d', 'Return 5d (log)', 'logret'),
      f('ret_20d', 'Return 20d (log)', 'logret'),
      f('ret_z', 'Yesterday’s return z', 'num'),
    ],
  },
  {
    id: 'd_vol',
    label: 'Daily volatility',
    scope: 'daily',
    fields: [
      f('atr14', 'ATR(14)', 'price'),
      f('atr_pct', 'ATR %', 'pct'),
      f('hv20_cc', 'HV20 close-to-close', 'pct'),
      f('hv20_yz', 'HV20 Yang–Zhang', 'pct'),
      f('ewma_vol', 'EWMA volatility', 'pct'),
      f('rv_d1', 'Realised variance yesterday', 'small'),
      f('rv_w', 'Realised variance 5d mean', 'small'),
      f('rv_m', 'Realised variance 22d mean', 'small'),
    ],
  },
  {
    id: 'd_trend',
    label: 'Averages and trend',
    scope: 'daily',
    fields: [
      f('sma20', 'SMA 20', 'price'),
      f('sma50', 'SMA 50', 'price'),
      f('ema20', 'EMA 20', 'price'),
      f('sma20_slope', 'SMA 20 slope', 'atr'),
      f('adx14', 'ADX 14', 'num1'),
      f('rsi14', 'RSI 14', 'num1'),
    ],
  },
  {
    id: 'd_bands',
    label: 'Bands and squeeze',
    scope: 'daily',
    fields: [
      f('bb_pctb', 'Bollinger %b', 'num'),
      f('bb_width', 'Bollinger width', 'num'),
      f('bb_width_pctile', 'Width percentile (120d)', 'frac'),
      f('squeeze_on', 'Squeeze on', 'bool'),
      f('squeeze_days', 'Squeeze days', 'int'),
    ],
  },
  {
    id: 'd_range',
    label: 'Range and breakouts',
    scope: 'daily',
    fields: [
      f('donchian_high20', 'Donchian high 20', 'price'),
      f('donchian_low20', 'Donchian low 20', 'price'),
      f('dist_high20', 'Distance from 20d high', 'pct_signed'),
      f('nr7', 'Narrowest range of 7', 'bool'),
      f('range10_pct', 'Range 10d', 'pct'),
      f('up_streak', 'Up streak', 'int'),
      f('down_streak', 'Down streak', 'int'),
    ],
  },
  {
    id: 'd_liquidity',
    label: 'Liquidity and relative strength',
    scope: 'daily',
    fields: [
      f('adv20', 'Mean daily volume 20d', 'compact'),
      f('dollar_adv20', 'Mean dollar volume 20d', 'compact'),
      f('float_rotation_5d', 'Float rotation 5d', 'multiple'),
      f('rs20', 'Relative strength 20d', 'pct_signed'),
      f('beta60', 'Beta 60d', 'num'),
      f('sessions', 'Completed sessions', 'int'),
    ],
  },
];

/** Formats one feature value by its kind; missing is `—`. */
export function formatFeature(kind: FeatureKind, v: number | boolean | null | undefined): string {
  if (v === null || v === undefined) return MISSING;
  if (typeof v === 'boolean') return v ? 'yes' : 'no';
  if (!Number.isFinite(v)) return MISSING;
  switch (kind) {
    case 'price':
      return price(v);
    case 'pct':
      return pct(v);
    case 'pct_signed':
    case 'logret':
      return pctSigned(v, kind === 'logret' ? 2 : 1);
    case 'num':
      return num(v, 2);
    case 'num1':
      return num(v, 1);
    case 'int':
      return int(v);
    case 'min':
      return `${int(v)} min`;
    case 'bool':
      return v ? 'yes' : 'no';
    case 'multiple':
      return multiple(v, 2);
    case 'bps':
      return `${num(v, 1)} bps`;
    case 'compact':
      return compact(v);
    case 'atr':
      return `${num(v, 2)} ATR`;
    case 'frac':
      return num(v, 2);
    case 'sign':
      return v > 0 ? 'above' : v < 0 ? 'below' : 'inside';
    case 'small':
      return v !== 0 && Math.abs(v) < 0.01 ? v.toExponential(2).replace('-', MINUS) : num(v, 4);
  }
}

export interface FeatureRow {
  /** `intraday.vwap`, `daily.atr_pct`. */
  id: string;
  key: string;
  label: string;
  text: string;
  missing: boolean;
  /** Why the value is missing (tooltip). */
  why: string | null;
  stale: boolean;
}

export interface FeatureGroup {
  id: string;
  label: string;
  scope: 'intraday' | 'daily';
  rows: FeatureRow[];
  missing: number;
}

/** A plain reason for a missing value, from the data quality and the field's nature. */
export function missingReason(scope: 'intraday' | 'daily', key: string, fs: FeatureSet): string {
  const q = fs.quality;
  if (q.halted) return 'Symbol halted';
  if (scope === 'daily' && !q.warm) return `Not warm: ${fs.daily.sessions} sessions of history`;
  const m = fs.intraday.minute_of_session;
  if (scope === 'intraday') {
    if (m === null) return 'Outside the regular session';
    if (key.startsWith('or_') && m < 15) return 'Opening range forms until 09:45 ET';
    if (key.startsWith('premkt_')) return 'No pre-market bars today';
    if (/_30m/.test(key) && m < 30) return 'Needs 30 minutes of the session';
    if (/_5m$/.test(key) && m < 75) return 'Needs fifteen 5-minute bars';
  }
  return 'Not computed by the engine for this symbol';
}

/** The whole feature set as groups; keys the groups do not list land in an "Other" group so nothing is hidden. */
export function featureGroups(fs: FeatureSet): FeatureGroup[] {
  const stale = fs.quality.stale;
  const listed = { intraday: new Set<string>(), daily: new Set<string>() };
  const build = (scope: 'intraday' | 'daily', def: FeatureDef): FeatureRow => {
    listed[scope].add(def.key);
    const src = (scope === 'intraday' ? fs.intraday : fs.daily) as unknown as Record<
      string,
      number | boolean | null | undefined
    >;
    const v = src[def.key];
    const missing = v === null || v === undefined || (typeof v === 'number' && !Number.isFinite(v));
    return {
      id: `${scope}.${def.key}`,
      key: def.key,
      label: def.label,
      text: formatFeature(def.kind, v),
      missing,
      why: missing ? missingReason(scope, def.key, fs) : null,
      stale: stale && !missing,
    };
  };
  const groups: FeatureGroup[] = FEATURE_GROUPS.map((g) => {
    const rows = g.fields.map((d) => build(g.scope, d));
    return { id: g.id, label: g.label, scope: g.scope, rows, missing: rows.filter((r) => r.missing).length };
  });
  const other: FeatureRow[] = [];
  for (const scope of ['intraday', 'daily'] as const) {
    const src = scope === 'intraday' ? fs.intraday : fs.daily;
    for (const key of Object.keys(src as IntradayFeatures | DailyFeatures))
      if (!listed[scope].has(key)) other.push(build(scope, { key, label: key.replace(/_/g, ' '), kind: 'num' }));
  }
  if (other.length)
    groups.push({
      id: 'other',
      label: 'Other fields',
      scope: 'intraday',
      rows: other,
      missing: other.filter((r) => r.missing).length,
    });
  return groups;
}

/** Totals for the tab's header line. */
export function featureTotals(groups: readonly FeatureGroup[]): { fields: number; missing: number } {
  return {
    fields: groups.reduce((a, g) => a + g.rows.length, 0),
    missing: groups.reduce((a, g) => a + g.missing, 0),
  };
}

// ─────────────────────────── plans and trades of one symbol ───────────────────────────

/** The conservative expected net R of a plan (the interval's lower end). */
export const conservativeR = (p: TradePlan): number => p.outcome.exp_r_net_lo;

/** Plans of one symbol, newest first. */
export function plansOf(plans: readonly TradePlan[] | undefined, symbol: number | null | undefined): TradePlan[] {
  if (!plans || symbol === null || symbol === undefined) return [];
  return plans.filter((p) => p.symbol === symbol).sort((a, b) => b.created.localeCompare(a.created) || b.id - a.id);
}

/** Trades of one symbol, newest exit first (the list is already asked with `?symbol=`; the filter is a guard). */
export function tradesOf(trades: readonly Trade[] | undefined, symbol: number | null | undefined): Trade[] {
  if (!trades || symbol === null || symbol === undefined) return [];
  return trades.filter((t) => t.symbol === symbol).sort((a, b) => b.exit_ts.localeCompare(a.exit_ts) || b.id - a.id);
}

// ─────────────────────────── truth ───────────────────────────

/** The four clock times at which inference is scored (docs/11), as ET hour and minute. */
export const TRUTH_CHECKPOINTS: readonly [number, number][] = [
  [10, 0],
  [11, 0],
  [13, 0],
  [15, 30],
];

export const patternLabel = (k: PatternKind | null | undefined): string => (k ? k.replace(/_/g, ' ') : MISSING);

export interface Checkpoint {
  /** `10:00 ET`. */
  at: string;
  /** The snapshot used (latest at or before the checkpoint), or null before the first or after the last snapshot. */
  snapshotAt: Ts | null;
  top: PatternKind | null;
  topProb: Prob | null;
  /** Probability inference gave the true day type at that time. */
  trueProb: Prob | null;
  hit: boolean | null;
}

export interface TruthView {
  day: TradingDay;
  /** Snapshots of this day only, oldest first. */
  snapshots: number;
  checkpoints: Checkpoint[];
  /** Latest snapshot's top episode and the probability it gave the true episode. */
  episodeTop: PatternKind | null;
  episodeTopProb: Prob | null;
  episodeTrueProb: Prob | null;
  /** Minutes after 09:30 ET from which the top day type equalled the truth until the last snapshot; null if never. */
  leadMinutes: number | null;
  leadFrom: Ts | null;
}

const byP = <T extends { prob: Prob }>(xs: readonly T[]) => [...xs].sort((a, b) => b.prob.p - a.prob.p)[0];

/** Inference snapshots that belong to `day` (ET trading date), oldest first. */
export function snapshotsOfDay(history: readonly InferenceResult[], day: TradingDay): InferenceResult[] {
  const open = etInstant(day, 4, 0);
  const close = etInstant(day, 20, 0);
  return history
    .filter((h) => {
      const t = parseTs(h.as_of);
      return t !== null && t >= open && t <= close;
    })
    .sort((a, b) => a.as_of.localeCompare(b.as_of));
}

/** What inference said at the checkpoints next to what the generator did, with lead time. */
export function truthView(history: readonly InferenceResult[], truth: TruthSymbolDay): TruthView {
  const snaps = snapshotsOfDay(history, truth.day);
  const checkpoints: Checkpoint[] = TRUTH_CHECKPOINTS.map(([h, m]) => {
    const at = etInstant(truth.day, h, m);
    const lastAt = parseTs(snaps[snaps.length - 1]?.as_of) ?? Number.NEGATIVE_INFINITY;
    // A checkpoint later than every stored snapshot has not been reached (the session is still running).
    const s = at > lastAt ? null : ([...snaps].reverse().find((x) => (parseTs(x.as_of) ?? 0) <= at) ?? null);
    const top = s ? byP(s.intraday) : undefined;
    const tp = s?.intraday.find((x) => x.kind === truth.day_type)?.prob ?? null;
    return {
      at: formatTime(toTs(at)),
      snapshotAt: s?.as_of ?? null,
      top: top?.kind ?? null,
      topProb: top?.prob ?? null,
      trueProb: tp,
      hit: top ? top.kind === truth.day_type : null,
    };
  });
  const last = snaps[snaps.length - 1];
  const ep = last ? byP(last.multiday) : undefined;
  let leadFrom: Ts | null = null;
  for (let i = snaps.length - 1; i >= 0; i--) {
    if (byP(snaps[i]!.intraday)?.kind !== truth.day_type) break;
    leadFrom = snaps[i]!.as_of;
  }
  const open = etInstant(truth.day, 9, 30);
  return {
    day: truth.day,
    snapshots: snaps.length,
    checkpoints,
    episodeTop: ep?.kind ?? null,
    episodeTopProb: ep?.prob ?? null,
    episodeTrueProb: last?.multiday.find((x) => x.kind === truth.episode)?.prob ?? null,
    leadMinutes: leadFrom ? Math.round(((parseTs(leadFrom) ?? open) - open) / 60_000) : null,
    leadFrom,
  };
}

/** A minute of the session (from 09:30 ET) as wall time: `minuteToTime('2025-01-14', 12)` → `09:42 ET`. */
export function sessionMinuteTime(day: TradingDay, minute: number): string {
  return formatTime(toTs(etInstant(day, 9, 30) + minute * 60_000));
}

/** Text rows for the generator's side of the Truth tab. */
export function truthRows(t: TruthSymbolDay): { label: string; value: string }[] {
  return [
    { label: 'Day type', value: patternLabel(t.day_type) },
    { label: 'Episode', value: `${patternLabel(t.episode)} · day ${t.episode_day} of ${t.episode_len}` },
    { label: 'σ day used (open to close)', value: pct(t.sigma_day, 2) },
    { label: 'Gap', value: pctSigned(t.gap, 2) },
    { label: 'Catalyst', value: t.catalyst === null ? 'none' : `item ${t.catalyst}` },
    { label: 'High of day at', value: `${sessionMinuteTime(t.day, t.hod_min)} (minute ${t.hod_min})` },
    { label: 'Low of day at', value: `${sessionMinuteTime(t.day, t.lod_min)} (minute ${t.lod_min})` },
    { label: 'Halts', value: int(t.halts) },
    {
      label: 'Drift profile knots (τ, m)',
      value: t.knots.map(([tau, m]) => `(${num(tau, 2)}, ${num(m, 2)})`).join(' ') || MISSING,
    },
  ];
}

/** One probability as compact text with its status, for table cells. */
export const probShort = (p: Prob | null): string => (p ? probText(p).text : MISSING);
export const probBare = (p: Prob | null): string => (p ? probValue(p.p) : MISSING);

/**
 * The newer of a REST value and a live value by `as_of`; the REST value wins ties and is required (a live value
 * alone is not shown, so a failed or empty REST answer is never papered over by a push).
 */
export function newestByAsOf<T extends { as_of: Ts | null }>(
  rest: T | null | undefined,
  live: T | null | undefined,
): T | null {
  if (!rest) return null;
  if (!live) return rest;
  return (live.as_of ?? '') > (rest.as_of ?? '') ? live : rest;
}
