/**
 * Geometry for the small SVG charts (docs/12 §1 "Other charts"): scales, paths, bins and bar segments. Pure, so the
 * maths is unit-tested and the components only draw.
 */

export type Scale = (x: number) => number;

/** Linear map from `domain` to `range`; a zero-width domain maps to the middle of the range. */
export function linear(domain: readonly [number, number], range: readonly [number, number]): Scale {
  const [d0, d1] = domain;
  const [r0, r1] = range;
  if (d1 === d0) return () => (r0 + r1) / 2;
  const k = (r1 - r0) / (d1 - d0);
  return (x) => r0 + (x - d0) * k;
}

export const clamp = (x: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, x));

const round = (x: number) => Math.round(x * 100) / 100;

/** Extent of the finite values, or null when there are none. */
export function extent(values: readonly (number | null | undefined)[]): [number, number] | null {
  let lo = Number.POSITIVE_INFINITY;
  let hi = Number.NEGATIVE_INFINITY;
  for (const v of values)
    if (typeof v === 'number' && Number.isFinite(v)) {
      if (v < lo) lo = v;
      if (v > hi) hi = v;
    }
  return lo <= hi ? [lo, hi] : null;
}

/**
 * A polyline through the values across `width × height` with `pad` inset; missing values break the line (a new
 * `M`). Empty string when fewer than one finite value.
 */
export function sparkPath(values: readonly (number | null)[], width: number, height: number, pad = 1): string {
  const ext = extent(values);
  if (!ext || values.length === 0) return '';
  const x = linear([0, Math.max(1, values.length - 1)], [pad, width - pad]);
  const y = linear(ext, [height - pad, pad]);
  let d = '';
  let pen = false;
  values.forEach((v, i) => {
    if (v === null || !Number.isFinite(v)) {
      pen = false;
      return;
    }
    d += `${pen ? 'L' : 'M'}${round(x(i))} ${round(y(v))}`;
    pen = true;
  });
  return d;
}

export interface Bin {
  lo: number;
  hi: number;
  n: number;
}

/** Equal-width bins over the finite values (or over `domain` when given); the last bin includes its upper edge. */
export function histogram(values: readonly number[], bins: number, domain?: [number, number]): Bin[] {
  const finite = values.filter((v) => Number.isFinite(v));
  const ext = domain ?? extent(finite);
  if (!ext || bins < 1) return [];
  let [lo, hi] = ext;
  if (lo === hi) {
    lo -= 0.5;
    hi += 0.5;
  }
  const w = (hi - lo) / bins;
  const out: Bin[] = Array.from({ length: bins }, (_, i) => ({ lo: lo + i * w, hi: lo + (i + 1) * w, n: 0 }));
  for (const v of finite) {
    if (v < lo || v > hi) continue;
    const i = Math.min(bins - 1, Math.floor((v - lo) / w));
    out[i]!.n++;
  }
  return out;
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Bar rectangles for bins, bottom-aligned in `width × height` with a 1-unit gap. */
export function binRects(bins: readonly Bin[], width: number, height: number, gap = 1): Rect[] {
  if (bins.length === 0) return [];
  const max = Math.max(1, ...bins.map((b) => b.n));
  const bw = width / bins.length;
  const y = linear([0, max], [height, 0]);
  return bins.map((b, i) => ({
    x: round(i * bw + gap / 2),
    y: round(y(b.n)),
    w: round(Math.max(0, bw - gap)),
    h: round(height - y(b.n)),
  }));
}

export interface ProbGeom {
  fill: number;
  lo: number;
  hi: number;
}

/** A probability bar of `width`: fill to p, whisker from lo to hi; all clamped to [0, 1]. */
export function probGeom(p: number, lo: number | null, hi: number | null, width: number): ProbGeom {
  const s = (v: number) => round(clamp(v, 0, 1) * width);
  return { fill: s(p), lo: s(lo ?? p), hi: s(hi ?? p) };
}

/** Which ramp step (0–4) a probability falls in. */
export const rampStep = (p: number): 0 | 1 | 2 | 3 | 4 => clamp(Math.floor(clamp(p, 0, 0.9999) * 5), 0, 4) as 0;

export interface ReliabilityPoint {
  x: number;
  y: number;
  r: number;
  n: number;
}

/** Points of a reliability diagram in a `size` square: x = mean stated, y = observed, radius by √n. */
export function reliabilityPoints(
  bins: readonly { mean_stated: number; observed: number; n: number }[],
  size: number,
  pad = 4,
): ReliabilityPoint[] {
  const s = linear([0, 1], [pad, size - pad]);
  const sy = linear([0, 1], [size - pad, pad]);
  const maxN = Math.max(1, ...bins.map((b) => b.n));
  return bins
    .filter((b) => b.n > 0)
    .map((b) => ({
      x: round(s(clamp(b.mean_stated, 0, 1))),
      y: round(sy(clamp(b.observed, 0, 1))),
      r: round(2 + 4 * Math.sqrt(b.n / maxN)),
      n: b.n,
    }));
}

export interface Segment {
  kind: 'used' | 'reserved' | 'free';
  x: number;
  w: number;
  value: number;
}

/**
 * Stacked used / reserved / free segments of a bucket envelope across `width`. Values are clamped so the stack never
 * exceeds the envelope; `over` reports an overrun (used + reserved > envelope).
 */
export function bucketSegments(
  used: number,
  reserved: number,
  envelope: number,
  width: number,
): { segments: Segment[]; over: boolean } {
  const env = Math.max(0, envelope);
  const u = clamp(used, 0, env);
  const r = clamp(reserved, 0, env - u);
  const f = env - u - r;
  const s = env > 0 ? width / env : 0;
  const segments: Segment[] = [
    { kind: 'used', x: 0, w: round(u * s), value: used },
    { kind: 'reserved', x: round(u * s), w: round(r * s), value: reserved },
    { kind: 'free', x: round((u + r) * s), w: round(f * s), value: f },
  ];
  return { segments, over: used + reserved > env + 1e-9 };
}

/** About `count` round tick values covering [min, max]. */
export function niceTicks(min: number, max: number, count = 5): number[] {
  if (!Number.isFinite(min) || !Number.isFinite(max)) return [];
  if (min === max) return [min];
  const span = max - min;
  const raw = span / Math.max(1, count);
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? 10 * mag;
  const out: number[] = [];
  for (let v = Math.ceil(min / step) * step; v <= max + step * 1e-9; v += step) out.push(Number(v.toPrecision(12)));
  return out;
}
