import { describe, expect, it } from 'vitest';
import { storedCalibration, storedGroups, storedSummary, storedTrades, weekdays } from '../fixtures/lab-data.ts';
import {
  binSummary,
  calibrationScores,
  coverage,
  dailyBars,
  excursions,
  gate,
  groupCells,
  headlineTiles,
  median,
  parseGroupBy,
  rDistribution,
  SMALL,
  splitGroups,
} from '../src/pages/evaluation/model.ts';
import { domainOf, plotBox, rangeGeom, signedBars } from '../src/ui/charts/stats-geometry.ts';

const days = weekdays('2024-12-02', 20);
const many = storedTrades(3, 120, days);
const few = storedTrades(5, 12, days.slice(0, 3));

describe('gate', () => {
  it('hides ratios below 30 trades, shows missing as —', () => {
    expect(gate(0.5, 29, String)).toMatchObject({ state: 'small', text: SMALL });
    expect(gate(null, 30, String)).toMatchObject({ state: 'missing', text: '—' });
    expect(gate(0.5, 30, (x) => x.toFixed(2))).toEqual({ state: 'ok', text: '0.50', why: null });
    expect(gate(Number.NaN, 40, String).state).toBe('missing');
  });
});

describe('headlineTiles', () => {
  it('shows ratios with their sample size when n ≥ 30', () => {
    const tiles = headlineTiles(storedSummary(many, days));
    expect(tiles.map((t) => t.id)).toEqual(['net', 'trades', 'win', 'exp', 'pf', 'dd', 'sharpe', 'psr']);
    for (const t of tiles) expect(t.detail).toMatch(/n=|session|of 120 trades/);
    expect(tiles.find((t) => t.id === 'win')!.state).toBe('ok');
    expect(tiles.find((t) => t.id === 'exp')!.detail).toMatch(/^5–95% .*R … .*R · n=120 trades$/);
  });
  it('says "n too small" for every ratio below 30 trades, but keeps counts and money', () => {
    const tiles = headlineTiles(storedSummary(few, days.slice(0, 3)));
    for (const id of ['win', 'exp', 'pf', 'sharpe', 'psr']) {
      const t = tiles.find((x) => x.id === id)!;
      expect(t.state, id).toBe('small');
      expect(t.value).toBe(SMALL);
      expect(t.detail).toBe('n=12 trades · needs 30');
    }
    expect(tiles.find((t) => t.id === 'trades')!.value).toBe('12');
    expect(tiles.find((t) => t.id === 'net')!.state).toBe('ok');
  });
  it('explains a missing interval by the session count', () => {
    const s = storedSummary(many.slice(0, 40), days.slice(0, 5));
    s.overall.expectancy_ci = null;
    expect(headlineTiles(s).find((t) => t.id === 'exp')!.detail).toMatch(/no interval: 5 sessions \(needs 10\)/);
  });
});

describe('groups and coverage', () => {
  it('splits the all row and sorts daily bars', () => {
    const g = storedGroups(many, 'day');
    const { all, groups } = splitGroups(g);
    expect(all!.trades).toBe(120);
    expect(groups.reduce((a, x) => a + x.trades, 0)).toBe(120);
    const bars = dailyBars(g);
    expect(bars.map((b) => b.day)).toEqual([...bars.map((b) => b.day)].sort());
  });
  it('gates group ratios by the group size', () => {
    const g = storedGroups(few, 'strategy')[1]!;
    expect(groupCells(g).winRate.state).toBe('small');
    expect(groupCells(g).ci).toBeNull();
  });
  it('parses the grouping from the URL', () => {
    expect(parseGroupBy('bucket')).toBe('bucket');
    expect(parseGroupBy('nope')).toBe('strategy');
    expect(parseGroupBy(null)).toBe('strategy');
  });
  it('builds the plan funnel and code shares', () => {
    const c = coverage(storedSummary(many, days));
    expect(c.funnel.map((f) => f.label)).toEqual(['Proposed', 'Funded', 'Entered']);
    expect(c.funnel[0]!.share).toBe('100.0%');
    const abst = c.rows.filter((r) => r.kind === 'abstention');
    expect(abst[0]!.count).toBeGreaterThanOrEqual(abst[1]!.count);
    expect(abst.reduce((a, r) => a + (r.share ?? 0), 0)).toBeCloseTo(1);
    expect(c.rows.findIndex((r) => r.kind === 'rejection')).toBe(abst.length);
  });
});

describe('distributions', () => {
  it('counts values outside the R domain instead of dropping them', () => {
    const t = [...few.slice(0, 2)].map((x, i) => ({ ...x, r: i ? 9 : -9 }));
    const d = rDistribution([...t, few[3]!]);
    expect(d.below).toBe(1);
    expect(d.above).toBe(1);
    expect(d.bins.reduce((a, b) => a + b.n, 0)).toBe(1);
  });
  it('medians and excursions', () => {
    expect(median([3, 1, 2])).toBe(2);
    expect(median([1, 2, 3, 4])).toBe(2.5);
    expect(median([])).toBeNull();
    expect(excursions(few)).toHaveLength(few.length);
  });
});

describe('calibration', () => {
  it('scores against the baseline with words and marks', () => {
    const rows = calibrationScores(storedCalibration(212));
    expect(rows[0]).toMatchObject({ label: 'Brier score', value: '0.221', baseline: '0.242', mark: '✓' });
    expect(rows[1]!.verdict).toBe('better than baseline');
  });
  it('shows — for an empty report and counts empty bins', () => {
    const c = storedCalibration(0);
    expect(calibrationScores(c)[0]!.value).toBe('—');
    expect(binSummary(storedCalibration(212).bins)).toEqual({ filled: 7, empty: 3, total: 212 });
  });
});

describe('stats geometry', () => {
  it('puts positive bars above and negative bars below the zero line', () => {
    const { bars, zero } = signedBars([2, -1, 0], 30, 30);
    expect(zero).toBe(20);
    expect(bars[0]!.y + bars[0]!.h).toBeCloseTo(20);
    expect(bars[1]!.y).toBeCloseTo(20);
    expect(bars[1]!.h).toBeCloseTo(10);
    expect(bars[2]!.h).toBe(0);
    expect(signedBars([], 10, 10).bars).toEqual([]);
  });
  it('keeps few bars slim and centred', () => {
    const { bars } = signedBars([1, -1, 2], 480, 100);
    expect(bars.every((b) => b.w <= 30)).toBe(true);
    const mid = (bars[0]!.x + bars[2]!.x + bars[2]!.w) / 2;
    expect(mid).toBeCloseTo(240, 0);
  });
  it('pads domains and includes zero', () => {
    expect(domainOf([1, 3], [0], 0)).toEqual([0, 3]);
    const p = plotBox([0, 10], [0, 1], 100, 50, 10, 10, 0);
    expect(p.sx(0)).toBe(10);
    expect(p.sy(1)).toBe(0);
  });
  it('maps a spread to a band with a median and zero mark', () => {
    const g = rangeGeom({ p05: -1, median: 0.5, p95: 2 }, [-2, 2], 108);
    expect(g.lo).toBe(29);
    expect(g.hi).toBe(104);
    expect(g.zero).toBe(54);
    expect(rangeGeom({ p05: 1, median: 2, p95: 3 }, [0.5, 4], 100).zero).toBeNull();
  });
});

describe('calibrationNote', () => {
  it('lists non-zero statuses with n, and a dash when absent', async () => {
    const { calibrationNote } = await import('../src/pages/evaluation/model.ts');
    expect(calibrationNote(undefined)).toBe('P(target) status: —');
    const c = {
      n: 5,
      status_counts: [
        { status: 'shrunk', count: 5 },
        { status: 'calibrated', count: 0 },
      ],
    } as never;
    expect(calibrationNote(c)).toBe('P(target) status: 5 shrunk · n=5');
  });
});
