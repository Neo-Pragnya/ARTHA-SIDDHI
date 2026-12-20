/**
 * Geometry for the statistics charts (`stats.tsx`): signed bars around a zero line, a scatter with axes, and a
 * 5–95 % range bar with its median. Pure, so the maths is unit-tested and the components only draw.
 */
import { clamp, extent, linear, niceTicks } from './geometry.ts';

const round = (x: number) => Math.round(x * 100) / 100;

export interface SignedRect {
  x: number;
  y: number;
  w: number;
  h: number;
  sign: 1 | -1 | 0;
}

/**
 * Bars for signed values in `width × height`: positive bars rise from the zero line, negative bars hang below it.
 * The zero line sits where 0 falls in [min(0, lo), max(0, hi)]; returns the bars and that line's y.
 */
export function signedBars(
  values: readonly number[],
  width: number,
  height: number,
  gap = 1,
): { bars: SignedRect[]; zero: number } {
  if (values.length === 0) return { bars: [], zero: height / 2 };
  const lo = Math.min(0, ...values);
  const hi = Math.max(0, ...values);
  const y = linear(lo === hi ? [-1, 1] : [lo, hi], [height, 0]);
  const zero = y(0);
  // Few values keep narrow bars (at most a sixteenth of the width each), centred, so three sessions are three
  // slim bars in the middle rather than blocks along the left edge.
  const bw = Math.min(width / values.length, width / 16);
  const left = (width - bw * values.length) / 2;
  const bars = values.map((v, i) => {
    const top = Math.min(y(v), zero);
    return {
      x: round(left + i * bw + gap / 2),
      y: round(top),
      w: round(Math.max(0.5, bw - gap)),
      h: round(Math.max(v === 0 ? 0 : 0.5, Math.abs(y(v) - zero))),
      sign: (v > 0 ? 1 : v < 0 ? -1 : 0) as 1 | -1 | 0,
    };
  });
  return { bars, zero: round(zero) };
}

export interface Plot {
  /** Inner drawing box. */
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  sx: (v: number) => number;
  sy: (v: number) => number;
  xTicks: number[];
  yTicks: number[];
}

/** A plot box with room for tick labels (`padL` left, `padB` bottom) and nice ticks over the domains. */
export function plotBox(
  xDomain: readonly [number, number],
  yDomain: readonly [number, number],
  width: number,
  height: number,
  padL = 32,
  padB = 18,
  pad = 6,
): Plot {
  const x0 = padL;
  const x1 = width - pad;
  const y0 = height - padB;
  const y1 = pad;
  return {
    x0,
    x1,
    y0,
    y1,
    sx: linear(xDomain, [x0, x1]),
    sy: linear(yDomain, [y0, y1]),
    xTicks: niceTicks(xDomain[0], xDomain[1], 5),
    yTicks: niceTicks(yDomain[0], yDomain[1], 4),
  };
}

/** A domain covering the finite values and `include` (e.g. 0), padded by `padFrac` of the span. */
export function domainOf(values: readonly number[], include: readonly number[] = [], padFrac = 0.05): [number, number] {
  const e = extent([...values, ...include]) ?? [0, 1];
  const span = e[1] - e[0] || 1;
  return [e[0] - span * padFrac, e[1] + span * padFrac];
}

export interface RangeGeom {
  lo: number;
  hi: number;
  median: number;
  zero: number | null;
}

/** A 5–95 % band and median across `width` for `domain`; zero's position when it lies inside the domain. */
export function rangeGeom(
  spread: { p05: number; median: number; p95: number },
  domain: readonly [number, number],
  width: number,
  pad = 4,
): RangeGeom {
  const s = linear(domain, [pad, width - pad]);
  const at = (v: number) => round(clamp(s(v), pad, width - pad));
  const zeroIn = domain[0] <= 0 && domain[1] >= 0;
  return {
    lo: at(Math.min(spread.p05, spread.p95)),
    hi: at(Math.max(spread.p05, spread.p95)),
    median: at(spread.median),
    zero: zeroIn ? at(0) : null,
  };
}

/**
 * Geometry of an across-seed band: the 5–95 % area as one polygon and the median as a polyline, in a `width` ×
 * `height` box with `pad` pixels above and below; x is the session index spread evenly, y spans the band's range
 * (always including 1, the starting cash). Values are equity ÷ starting cash.
 */
export function bandGeom(
  points: readonly { p05: number; p50: number; p95: number }[],
  width: number,
  height: number,
  pad = 6,
): { area: string; median: string; base: number; lo: number; hi: number } {
  const lo = Math.min(1, ...points.map((p) => p.p05));
  const hi = Math.max(1, ...points.map((p) => p.p95));
  const span = hi - lo || 1e-6;
  const x = (i: number) => (points.length <= 1 ? width / 2 : (i / (points.length - 1)) * width);
  const y = (v: number) => pad + (1 - (v - lo) / span) * (height - 2 * pad);
  const top = points.map((p, i) => `${x(i).toFixed(1)},${y(p.p95).toFixed(1)}`);
  const bottom = points.map((p, i) => `${x(i).toFixed(1)},${y(p.p05).toFixed(1)}`).reverse();
  return {
    area: [...top, ...bottom].join(' '),
    median: points.map((p, i) => `${x(i).toFixed(1)},${y(p.p50).toFixed(1)}`).join(' '),
    base: y(1),
    lo,
    hi,
  };
}
