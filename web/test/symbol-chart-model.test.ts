import { describe, expect, it } from 'vitest';
import { BUCKETS } from '../fixtures/builders.ts';
import type { Bar, Fill, IndicatorSeries, InferenceResult, TradePlan } from '../src/lib/types.ts';
import {
  alignToBars,
  bucketGuides,
  chartEvents,
  entryPrice,
  indicatorOverlays,
  levelRows,
  openingRangeOverlays,
  paneSummary,
  parseTf,
  planLevels,
  probHistory,
  rsiPoints,
  rvPacePoints,
  stepTf,
  topIntradayKind,
} from '../src/pages/symbol/chart-model.ts';

const DAY = '2025-01-14';
/** One-minute bars from 09:25 ET (14:25Z) for `n` minutes. */
function bars(n: number, start = Date.parse('2025-01-14T14:25:00.000Z')): Bar[] {
  return Array.from({ length: n }, (_, i) => {
    const c = 10 + i * 0.01;
    return {
      ts: new Date(start + i * 60_000).toISOString(),
      o: c - 0.005,
      h: c + 0.02,
      l: c - 0.02,
      c,
      v: 1000,
      vwap: c,
      n: 10,
      session: start + i * 60_000 < Date.parse('2025-01-14T14:30:00.000Z') ? 'pre' : 'regular',
    };
  });
}

describe('timeframes', () => {
  it('parses and steps within the allowed set', () => {
    expect(parseTf('5m')).toBe('5m');
    expect(parseTf('2h', '15m')).toBe('15m');
    expect(stepTf('1m', 1)).toBe('5m');
    expect(stepTf('1m', -1)).toBe('1m');
    expect(stepTf('1d', 1)).toBe('1d');
    expect(stepTf('15m', 1, ['1m', '5m', '15m'])).toBe('15m');
    expect(stepTf('1d', -1, ['1m', '5m'])).toBe('1m');
  });
});

describe('alignment', () => {
  const b = bars(10);
  it('puts an event on the bar that contains it', () => {
    expect(alignToBars(b, '2025-01-14T14:27:30.000Z', '1m')).toBe('2025-01-14T14:27:00.000Z');
    expect(alignToBars(b, '2025-01-14T14:25:00.000Z', '1m')).toBe(b[0]!.ts);
  });
  it('drops events before the first bar or after the last bar closes', () => {
    expect(alignToBars(b, '2025-01-14T14:00:00.000Z', '1m')).toBeNull();
    expect(alignToBars(b, '2025-01-14T14:34:30.000Z', '1m')).toBe(b[9]!.ts);
    expect(alignToBars(b, '2025-01-14T14:35:00.000Z', '1m')).toBeNull();
    expect(alignToBars([], '2025-01-14T14:35:00.000Z', '1m')).toBeNull();
  });
});

describe('overlays', () => {
  const ind: IndicatorSeries = {
    ts: ['2025-01-14T14:25:00.000Z', '2025-01-14T14:26:00.000Z', '2025-01-14T14:27:00.000Z'],
    series: { vwap: [null, 10, 10.1], ema9: [10, 10, 10], ema20: [10, 10, 10] },
  };
  it('maps VWAP and EMAs, dropping points before the first drawn bar', () => {
    const o = indicatorOverlays(ind, '1m', '2025-01-14T14:26:00.000Z');
    expect(o.map((x) => x.id)).toEqual(['vwap', 'ema9', 'ema20']);
    expect(o[0]!.points).toEqual([
      { ts: '2025-01-14T14:26:00.000Z', value: 10 },
      { ts: '2025-01-14T14:27:00.000Z', value: 10.1 },
    ]);
    expect(indicatorOverlays(ind, '1d').map((x) => x.id)).toEqual(['ema9', 'ema20']);
    expect(indicatorOverlays(undefined, '1m')).toEqual([]);
  });
  it('draws the opening range from 09:45 only when it exists', () => {
    const b = bars(40);
    const o = openingRangeOverlays(b, { or_high: 10.3, or_low: 10.1 }, DAY, '1m');
    expect(o.map((x) => x.id)).toEqual(['or_high', 'or_low']);
    expect(o[0]!.points[0]!.ts).toBe('2025-01-14T14:45:00.000Z');
    expect(o[0]!.points.every((p) => p.value === 10.3)).toBe(true);
    expect(openingRangeOverlays(b, { or_high: null, or_low: null }, DAY, '1m')).toEqual([]);
    expect(openingRangeOverlays(b, { or_high: 1, or_low: 0 }, DAY, '1d')).toEqual([]);
  });
});

const plan = {
  id: 17,
  symbol: 3,
  created: '2025-01-14T14:31:10.000Z',
  strategy: { id: 'orb_long', version: 1 },
  status: 'working',
  entry: { type: 'stop_limit', trigger: 10.31, limit: 10.35 },
  ref_px: 10.2,
  stop_px: 10.05,
  targets: [
    { px: 10.8, frac: 0.5 },
    { px: 11.2, frac: 0.5 },
  ],
} as unknown as TradePlan;

describe('plan levels', () => {
  it('uses the limit, the trigger or the reference price as entry', () => {
    expect(entryPrice({ type: 'limit', px: 9.9 }, 10)).toBe(9.9);
    expect(entryPrice({ type: 'stop_limit', trigger: 10.3, limit: 10.4 }, 10)).toBe(10.3);
    expect(entryPrice({ type: 'market' }, 10)).toBe(10);
  });
  it('draws entry, stop and every target labelled with the plan id', () => {
    const l = planLevels(plan);
    expect(l.map((x) => [x.kind, x.price, x.label])).toEqual([
      ['entry', 10.31, '#17 entry'],
      ['stop', 10.05, '#17 stop'],
      ['target', 10.8, '#17 T1'],
      ['target', 11.2, '#17 T2'],
    ]);
    expect(levelRows(l).map((r) => r.value)).toEqual(['10.31', '10.05', '10.80', '11.20']);
    expect(planLevels(null)).toEqual([]);
  });
});

describe('markers and guides', () => {
  const b = bars(30);
  it('marks plans, fills, halts and catalysts of the symbol only, in time order', () => {
    const fill: Fill = {
      id: 1,
      order: 5,
      symbol: 3,
      side: 'buy',
      qty: 100,
      px: 10.32,
      fees: 0.5,
      ts: '2025-01-14T14:33:00.000Z',
      ref_px: 10.31,
      slippage_bps: 1,
    };
    const ev = chartEvents({
      bars: b,
      tf: '1m',
      symbol: 3,
      plans: [plan, { ...plan, id: 18, symbol: 4 }],
      fills: [fill, { ...fill, id: 2, symbol: 4 }],
      halts: [{ symbol: 3, start: '2025-01-14T14:40:00.000Z', end: null, code: 'volatility' }],
      catalysts: [
        {
          id: 1,
          symbol: 3,
          ts: '2025-01-14T10:00:00.000Z',
          kind: 'earnings',
          headline: 'x',
          credibility: 1,
          sentiment: 0,
        },
      ],
    });
    expect(ev.map((e) => e.kind)).toEqual(['plan', 'fill', 'halt']);
    expect(ev[0]!.ts).toBe('2025-01-14T14:31:00.000Z');
    expect(ev[1]!.text).toBe('B 100');
    expect(ev[1]!.shape).toBe('arrowUp');
    expect(ev[2]!.description).toMatch(/in force/);
  });
  it('draws bucket boundaries inside the bars only, skipping windows that wrap midnight', () => {
    const g = bucketGuides(BUCKETS, DAY, b, '1m');
    expect(g).toEqual(['2025-01-14T14:30:00.000Z']);
    const long = bars(120); // 09:25–11:24 ET
    expect(bucketGuides(BUCKETS, DAY, long, '1m')).toEqual(['2025-01-14T14:30:00.000Z', '2025-01-14T15:30:00.000Z']);
    expect(bucketGuides(BUCKETS, DAY, b, '1d')).toEqual([]);
    expect(bucketGuides(undefined, DAY, b, '1m')).toEqual([]);
  });
});

describe('panes', () => {
  it('summarises finite values', () => {
    expect(
      paneSummary(
        [
          { ts: 'a', value: 1 },
          { ts: 'b', value: null },
          { ts: 'c', value: 3 },
        ],
        String,
      ),
    ).toEqual({ last: '3', min: '1', max: '3', n: 2 });
    expect(paneSummary([], String).last).toBe('—');
  });
  it('reads RSI only when the engine sent it', () => {
    expect(rsiPoints({ ts: ['a'], series: { rsi: [55] } })).toEqual([{ ts: 'a', value: 55 }]);
    expect(rsiPoints({ ts: ['a'], series: {} })).toEqual([]);
  });
  it('follows the latest top day type through the history', () => {
    const mk = (as_of: string, p: number) =>
      ({
        as_of,
        intraday: [
          { kind: 'trend_up', prob: { p } },
          { kind: 'range', prob: { p: 1 - p } },
        ],
        multiday: [],
      }) as unknown as InferenceResult;
    const h = [mk('2025-01-14T15:00:00.000Z', 0.3), mk('2025-01-14T15:05:00.000Z', 0.7)];
    expect(topIntradayKind(h)).toBe('trend_up');
    expect(probHistory(h, 'trend_up').map((x) => x.value)).toEqual([0.3, 0.7]);
    expect(probHistory(h, null)).toEqual([]);
  });
  it('computes realised-variance pace ≈ 1 when bars move at the forecast volatility', () => {
    const sigma = 0.02;
    const step = sigma / Math.sqrt(390);
    const b: Bar[] = [];
    let c = 10;
    for (let i = 0; i < 60; i++) {
      const o = c;
      c = c * Math.exp(i % 2 ? step : -step);
      b.push({
        ts: new Date(Date.parse('2025-01-14T14:30:00.000Z') + i * 60_000).toISOString(),
        o,
        h: Math.max(o, c),
        l: Math.min(o, c),
        c,
        v: 1,
        vwap: c,
        n: 1,
        session: 'regular',
      });
    }
    const p = rvPacePoints(b, sigma, DAY);
    expect(p).toHaveLength(60);
    expect(p[0]!.value).toBeNull();
    expect(p[59]!.value).toBeCloseTo(1, 6);
    expect(rvPacePoints(b, null, DAY)).toEqual([]);
  });
});
