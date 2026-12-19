import { describe, expect, it } from 'vitest';
import { withAlpha } from '../src/ui/charts/chartTheme.ts';
import {
  binRects,
  bucketSegments,
  extent,
  histogram,
  linear,
  niceTicks,
  probGeom,
  rampStep,
  reliabilityPoints,
  sparkPath,
} from '../src/ui/charts/geometry.ts';

describe('scales', () => {
  it('maps linearly and handles a flat domain', () => {
    const s = linear([0, 10], [0, 100]);
    expect(s(5)).toBe(50);
    expect(linear([3, 3], [0, 100])(3)).toBe(50);
    expect(linear([0, 1], [100, 0])(0.25)).toBe(75);
  });
  it('extent ignores missing values', () => {
    expect(extent([null, 3, Number.NaN, -1, undefined])).toEqual([-1, 3]);
    expect(extent([null])).toBeNull();
  });
});

describe('sparkPath', () => {
  it('draws across the box with y inverted', () => {
    expect(sparkPath([0, 1], 10, 10, 0)).toBe('M0 10L10 0');
  });
  it('breaks at missing values and handles empty input', () => {
    expect(sparkPath([1, null, 2, 3], 30, 10, 0)).toBe('M0 10M20 5L30 0');
    expect(sparkPath([], 10, 10)).toBe('');
    expect(sparkPath([null, null], 10, 10)).toBe('');
  });
  it('a single value draws a point in the middle', () => {
    expect(sparkPath([5], 10, 10, 0)).toBe('M0 5');
  });
});

describe('histogram', () => {
  it('bins with the top edge in the last bin', () => {
    const b = histogram([0, 1, 2, 3, 4], 2);
    expect(b.map((x) => x.n)).toEqual([2, 3]);
    expect(b[0]).toMatchObject({ lo: 0, hi: 2 });
  });
  it('drops values outside an explicit domain and widens a flat one', () => {
    expect(histogram([-5, 0.5, 9], 2, [0, 1]).map((x) => x.n)).toEqual([0, 1]);
    const flat = histogram([2, 2], 1);
    expect(flat[0]).toEqual({ lo: 1.5, hi: 2.5, n: 2 });
    expect(histogram([], 3)).toEqual([]);
  });
  it('bar rectangles are bottom-aligned and scaled to the tallest bin', () => {
    const r = binRects(
      [
        { lo: 0, hi: 1, n: 1 },
        { lo: 1, hi: 2, n: 2 },
      ],
      20,
      10,
      0,
    );
    expect(r).toEqual([
      { x: 0, y: 5, w: 10, h: 5 },
      { x: 10, y: 0, w: 10, h: 10 },
    ]);
  });
});

describe('probability geometry', () => {
  it('clamps fill and whisker', () => {
    expect(probGeom(0.5, 0.4, 0.6, 100)).toEqual({ fill: 50, lo: 40, hi: 60 });
    expect(probGeom(1.2, -0.1, null, 100)).toEqual({ fill: 100, lo: 0, hi: 100 });
  });
  it('ramp steps cover [0, 1]', () => {
    expect([0, 0.19, 0.2, 0.5, 0.79, 0.8, 1, 1.5, -1].map(rampStep)).toEqual([0, 0, 1, 2, 3, 4, 4, 4, 0]);
  });
  it('reliability points skip empty bins and size by count', () => {
    const pts = reliabilityPoints(
      [
        { mean_stated: 0.1, observed: 0.2, n: 100 },
        { mean_stated: 0.5, observed: 0.5, n: 25 },
        { mean_stated: 0.9, observed: 0, n: 0 },
      ],
      108,
      4,
    );
    expect(pts).toHaveLength(2);
    expect(pts[0]).toEqual({ x: 14, y: 84, r: 6, n: 100 });
    expect(pts[1]!.r).toBe(4);
  });
});

describe('bucket segments', () => {
  it('stacks used, reserved and free', () => {
    const { segments, over } = bucketSegments(25, 25, 100, 200);
    expect(segments.map((s) => [s.kind, s.x, s.w])).toEqual([
      ['used', 0, 50],
      ['reserved', 50, 50],
      ['free', 100, 100],
    ]);
    expect(over).toBe(false);
  });
  it('clamps an overrun and reports it; zero envelope draws nothing', () => {
    const { segments, over } = bucketSegments(80, 40, 100, 100);
    expect(segments.map((s) => s.w)).toEqual([80, 20, 0]);
    expect(over).toBe(true);
    expect(bucketSegments(0, 0, 0, 100).segments.map((s) => s.w)).toEqual([0, 0, 0]);
  });
});

describe('ticks and colours', () => {
  it('nice ticks', () => {
    expect(niceTicks(0, 10, 5)).toEqual([0, 2, 4, 6, 8, 10]);
    expect(niceTicks(0.1, 0.35, 5)).toEqual([0.1, 0.15, 0.2, 0.25, 0.3, 0.35]);
    expect(niceTicks(3, 3)).toEqual([3]);
  });
  it('alpha suffix', () => {
    expect(withAlpha('#aabbcc', 0.5)).toBe('#aabbcc80');
    expect(withAlpha('red', 0.5)).toBe('red');
  });
});
