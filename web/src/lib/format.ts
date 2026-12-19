/**
 * Every number the console shows goes through here (docs/12 §3.2 "Numbers", "Probabilities", "Missing").
 *
 * Rules: missing (`null`, `undefined`, `NaN`, ±Infinity) is `—`, never `0`; negative zero and values that round to
 * zero never show a sign; the minus sign is U+2212 so signed columns align; thousands separators are en-US.
 */
import type { CalibrationStatus, Prob } from './types.ts';

export const MISSING = '—';
export const MINUS = '−';

type Num = number | null | undefined;

const finite = (x: Num): x is number => typeof x === 'number' && Number.isFinite(x);

const nf = new Map<string, Intl.NumberFormat>();
function fmt(min: number, max = min, grouping = true): Intl.NumberFormat {
  const key = `${min}:${max}:${grouping}`;
  let f = nf.get(key);
  if (!f) {
    f = new Intl.NumberFormat('en-US', {
      minimumFractionDigits: min,
      maximumFractionDigits: max,
      useGrouping: grouping,
    });
    nf.set(key, f);
  }
  return f;
}

/** Formats |x| with `digits` decimals and puts back the sign unless the shown value is zero. */
function signed(x: number, digits: number, plus: boolean): string {
  const body = fmt(digits).format(Math.abs(x));
  const zero = Number(body.replace(/,/g, '')) === 0;
  if (zero) return body;
  if (x < 0) return `${MINUS}${body}`;
  return plus ? `+${body}` : body;
}

/** Decimals implied by a tick size: 0.01 → 2, 0.0001 → 4, 1 → 0. */
export function tickDecimals(tick: number): number {
  if (!(tick > 0)) return 2;
  for (let d = 0; d < 8; d++) {
    const scaled = tick * 10 ** d;
    if (Math.abs(scaled - Math.round(scaled)) < 1e-9) return d;
  }
  return 8;
}

/** The default tick of docs/03 §3: 0.01 at or above $1.00, 0.0001 below. */
export const defaultTick = (px: number): number => (Math.abs(px) >= 1 ? 0.01 : 0.0001);

/** A price rounded to its tick: `price(12.344, 0.01)` → `12.34`; sub-dollar prices get four decimals. */
export function price(x: Num, tick?: number): string {
  if (!finite(x)) return MISSING;
  const t = tick && tick > 0 ? tick : defaultTick(x);
  const d = tickDecimals(t);
  return signed(Math.round(x / t) * t, d, false);
}

/** A decimal ratio as a percentage: `pct(0.0123)` → `1.2%`. */
export function pct(x: Num, digits = 1): string {
  return finite(x) ? `${signed(x * 100, digits, false)}%` : MISSING;
}

/** Signed percentage: `+1.2%`, `−0.4%`, `0.0%`. */
export function pctSigned(x: Num, digits = 1): string {
  return finite(x) ? `${signed(x * 100, digits, true)}%` : MISSING;
}

export type Direction = 'up' | 'down' | 'flat';
/** Direction of a change for colour and mark; values that display as zero are flat. */
export function direction(x: Num, digits = 1): Direction | null {
  if (!finite(x)) return null;
  const shown = Math.round(Math.abs(x) * 100 * 10 ** digits);
  if (shown === 0) return 'flat';
  return x > 0 ? 'up' : 'down';
}
export const DIRECTION_MARK: Record<Direction, string> = { up: '▲', down: '▼', flat: '▪' };

/** A change with its direction mark, so meaning never rests on colour: `▲ +1.2%`. */
export function change(x: Num, digits = 1): string {
  const d = direction(x, digits);
  return d ? `${DIRECTION_MARK[d]} ${pctSigned(x, digits)}` : MISSING;
}

/** A multiple: `multiple(2.345)` → `2.3×`. */
export function multiple(x: Num, digits = 1): string {
  return finite(x) ? `${signed(x, digits, false)}×` : MISSING;
}

/** An R multiple, two decimals with sign: `+1.25R`, `−0.80R`. */
export function rMultiple(x: Num, digits = 2): string {
  return finite(x) ? `${signed(x, digits, true)}R` : MISSING;
}

/** Money with thousands separators, no currency sign: `money(100412.4)` → `100,412`. */
export function money(x: Num, digits = 0): string {
  return finite(x) ? signed(x, digits, false) : MISSING;
}

/** Signed money: `+412`, `−1,204`. */
export function moneySigned(x: Num, digits = 0): string {
  return finite(x) ? signed(x, digits, true) : MISSING;
}

/** An integer count with separators. */
export function int(x: Num): string {
  return finite(x) ? signed(Math.round(x), 0, false) : MISSING;
}

/** A plain decimal: `num(1.234, 2)` → `1.23`. */
export function num(x: Num, digits = 2): string {
  return finite(x) ? signed(x, digits, false) : MISSING;
}

/** Compact volume: `41,200` → `41.2K`, `1,250,000` → `1.25M`, `2.1e9` → `2.1B`. */
export function compact(x: Num): string {
  if (!finite(x)) return MISSING;
  const a = Math.abs(x);
  const units: [number, string][] = [
    [1e12, 'T'],
    [1e9, 'B'],
    [1e6, 'M'],
    [1e3, 'K'],
  ];
  for (const [size, unit] of units) {
    if (a >= size * 0.9995) {
      const v = x / size;
      const d = Math.abs(v) >= 100 ? 0 : Math.abs(v) >= 10 ? 1 : 2;
      const s = signed(v, d, false);
      return `${s.includes('.') ? s.replace(/\.?0+$/, '') : s}${unit}`;
    }
  }
  return signed(x, 0, false);
}

/** Basis points (input already in bps): `bps(12.34)` → `12.3 bps`. */
export function bps(x: Num, digits = 1): string {
  return finite(x) ? `${signed(x, digits, false)} bps` : MISSING;
}

/** A probability value alone, two decimals: `0.58`. */
export function probValue(x: Num): string {
  if (!finite(x)) return MISSING;
  return fmt(2).format(Math.min(1, Math.max(0, x)));
}

export const CALIBRATION_LABEL: Record<CalibrationStatus, string> = {
  calibrated: 'calibrated',
  shrunk: 'shrunk',
  uncalibrated: 'uncalibrated',
};

export interface ProbText {
  /** `0.58 ±0.07 · calibrated n=212` or `0.58 · uncalibrated`. */
  text: string;
  value: string;
  /** Uncalibrated probabilities are shown muted with an outline bar. */
  calibrated: boolean;
  half_width: number;
}

/** A probability with its calibration status (docs/12 §3.2). */
export function prob(p: Prob | null | undefined): ProbText {
  if (!p || !finite(p.p)) return { text: MISSING, value: MISSING, calibrated: false, half_width: 0 };
  const value = probValue(p.p);
  const half = finite(p.lo) && finite(p.hi) ? Math.max(0, (p.hi - p.lo) / 2) : 0;
  if (p.status === 'uncalibrated')
    return { text: `${value} · uncalibrated`, value, calibrated: false, half_width: half };
  return {
    text: `${value} ±${fmt(2).format(half)} · ${CALIBRATION_LABEL[p.status]} n=${int(p.n)}`,
    value,
    calibrated: true,
    half_width: half,
  };
}

/** Snake-case codes as readable words: `price_below_min` → `price below min`. */
export const codeText = (code: string): string => code.replace(/_/g, ' ');

/** Snake-case codes as upper-case status words: `partially_filled` → `PARTIALLY FILLED`. */
export const statusText = (code: string): string => codeText(code).toUpperCase();
