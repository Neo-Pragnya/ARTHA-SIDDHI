import { describe, expect, it } from 'vitest';
import { backtestProgress, isStillRunning, listOrder } from '../src/lib/adapt/backtests.ts';
import { acceptsClock, endedText } from '../src/lib/adapt/clock.ts';
import { appliesAfter } from '../src/lib/adapt/commands.ts';
import { sessionBars, sessionCloses } from '../src/lib/adapt/evaluation.ts';
import { evidenceKey, uniqueEvidence } from '../src/lib/adapt/evidence.ts';
import { barsOf } from '../src/lib/adapt/live.ts';
import { ApiError } from '../src/lib/api.ts';
import type { BacktestListItem, Bar, ChannelFrame } from '../src/lib/types.ts';

const bar = (ts: string): Bar => ({ ts, o: 1, h: 1, l: 1, c: 1, v: 1, vwap: 1, n: 1, session: 'regular' });

describe('command acknowledgements', () => {
  it('uses applies_after, else the last clock seen', () => {
    expect(appliesAfter({ accepted: true, applies_after: '2025-01-02T15:00:00.000Z' }, 'x')).toBe(
      '2025-01-02T15:00:00.000Z',
    );
    expect(appliesAfter({ accepted: true, applies_after: null }, '2025-01-02T14:31:00.000Z')).toBe(
      '2025-01-02T14:31:00.000Z',
    );
    expect(appliesAfter({ accepted: true, applies_after: null }, undefined)).toBeNull();
  });
});

describe('backtests', () => {
  const item: BacktestListItem = {
    report_id: 'bt_a',
    label: null,
    status: 'running',
    seeds: 12,
    seeds_total: 12,
    seeds_done: 0,
    net_median: null,
    expectancy_r: null,
    error: null,
  };
  it('derives progress from seeds_done alone', () => {
    expect(backtestProgress(item).text).toBe('starting · 12 seeds');
    expect(backtestProgress({ ...item, seeds_done: 3 })).toMatchObject({
      done: 3,
      fraction: 0.25,
      text: '3 of 12 seeds',
    });
    expect(backtestProgress({ ...item, status: 'completed', seeds_done: 12 }).fraction).toBe(1);
    expect(backtestProgress({ ...item, status: 'failed', seeds_done: 5, error: 'disk full' }).text).toBe(
      'failed after 5 of 12 seeds: disk full',
    );
  });
  it('treats 409 as still running and keeps the engine order', () => {
    expect(isStillRunning(new ApiError(409, null))).toBe(true);
    expect(isStillRunning(new ApiError(404, null))).toBe(false);
    expect([...listOrder([item, { ...item, report_id: 'bt_b' }])]).toEqual([
      ['bt_a', 0],
      ['bt_b', 1],
    ]);
  });
});

describe('clock', () => {
  it('accepts clock commands only while the run is live', () => {
    expect(acceptsClock('running')).toBe(true);
    expect(acceptsClock('paused')).toBe(true);
    expect(acceptsClock(undefined)).toBe(true);
    expect(acceptsClock('completed')).toBe(false);
    expect(acceptsClock('interrupted')).toBe(false);
    expect(endedText('completed')).toMatch(/completed/);
    expect(endedText('running')).toBeNull();
  });
});

describe('live frames', () => {
  it('reads bars from a bar frame and from the subscribe snapshot', () => {
    const one = { ch: 'bars.1m:ZABC', type: 'bar', seq: 3, data: bar('a') } as ChannelFrame;
    const snap = { ch: 'bars.1m:ZABC', type: 'snapshot', seq: 3, data: { bars: [bar('a'), bar('b')] } } as ChannelFrame;
    expect(barsOf(one).map((b) => b.ts)).toEqual(['a']);
    expect(barsOf(snap).map((b) => b.ts)).toEqual(['a', 'b']);
    expect(barsOf({ ch: 'clock', type: 'state', seq: 1, data: {} } as unknown as ChannelFrame)).toEqual([]);
  });
});

describe('session bars', () => {
  const pt = (ts: string, equity: number) => ({ ts, equity, cash: equity, gross_exposure: 0, drawdown: 0 });
  it('gives every session a bar, trades from the day groups', () => {
    const points = [
      pt('2025-01-02T21:00:00.000Z', 100_000),
      pt('2025-01-03T21:00:00.000Z', 100_000),
      pt('2025-01-06T20:55:00.000Z', 100_100),
      pt('2025-01-06T21:00:00.000Z', 100_216.59),
    ];
    const groups = [
      { key: 'all', trades: 2 },
      { key: '2025-01-06', trades: 2 },
    ] as unknown as Parameters<typeof sessionBars>[2];
    expect(sessionBars(points, 100_000, groups)).toEqual([
      { key: '2025-01-02', day: '2025-01-02', value: 0, trades: 0 },
      { key: '2025-01-03', day: '2025-01-03', value: 0, trades: 0 },
      { key: '2025-01-06', day: '2025-01-06', value: 216.59, trades: 2 },
    ]);
  });
  it('takes the last point of each ET day and ignores bad times', () => {
    expect(sessionCloses([pt('bad', 1), pt('2025-01-02T15:00:00.000Z', 5), pt('2025-01-02T14:00:00.000Z', 4)])).toEqual(
      [{ day: '2025-01-02', equity: 5 }],
    );
  });
});

describe('evidence', () => {
  const ev = (key: string, value: number | null) => ({ key, value, norm: null, weight: 1, missing: false, note: null });
  it('drops exact repeats and keeps differing items that share a key', () => {
    const items = [ev('a', 1), ev('b', 2), ev('a', 1), ev('a', 3)];
    expect(uniqueEvidence(items).map((e) => [e.key, e.value])).toEqual([
      ['a', 1],
      ['b', 2],
      ['a', 3],
    ]);
    expect(evidenceKey(ev('a', 1), 2)).toBe('a#2');
  });
});

describe('barAxis', () => {
  it('places points on the chart bar index, closing overnight gaps', async () => {
    const { barAxis } = await import('../src/pages/symbol/chart-model.ts');
    const bars = ['2026-03-02T20:58:00Z', '2026-03-02T20:59:00Z', '2026-03-03T14:30:00Z', '2026-03-03T14:31:00Z'];
    const at = barAxis(bars);
    expect(at(Date.parse('2026-03-02T20:58:00Z'))).toBe(0);
    // Overnight time sits on the last bar before it, not halfway across the pane.
    expect(at(Date.parse('2026-03-03T02:00:00Z'))).toBeCloseTo(1 / 3);
    expect(at(Date.parse('2026-03-03T14:30:30Z'))).toBeCloseTo(2 / 3);
    expect(at(Date.parse('2026-03-03T14:31:00Z'))).toBe(1);
    expect(at(Date.parse('2026-03-01T00:00:00Z'))).toBeNull();
    expect(barAxis([])(0)).toBeNull();
  });
});
