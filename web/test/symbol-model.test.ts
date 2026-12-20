import { describe, expect, it } from 'vitest';
import { FixtureSession } from '../fixtures/session.ts';
import { inferenceHistory, rsiSeries } from '../fixtures/symbol-depth.ts';
import type { FeatureSet, InferenceResult, PatternKind, Prob, TruthSymbolDay } from '../src/lib/types.ts';
import {
  FEATURE_GROUPS,
  featureGroups,
  featureTotals,
  formatFeature,
  missingReason,
  newestByAsOf,
  plansOf,
  sessionMinuteTime,
  snapshotsOfDay,
  tradesOf,
  truthRows,
  truthView,
} from '../src/pages/symbol/model.ts';

const session = new FixtureSession(7);
const sym = session.market.syms.find((s) => !s.spec.info.is_benchmark)!;
const fs = session.market.features(sym.spec.info.id)!;

describe('features', () => {
  it('groups cover every field of the wire type exactly once', () => {
    const groups = featureGroups(fs);
    const ids = groups.flatMap((g) => g.rows.map((r) => r.id));
    expect(new Set(ids).size).toBe(ids.length);
    const expected = [
      ...Object.keys(fs.intraday).map((k) => `intraday.${k}`),
      ...Object.keys(fs.daily).map((k) => `daily.${k}`),
    ];
    expect([...ids].sort()).toEqual(expected.sort());
    expect(groups.some((g) => g.id === 'other')).toBe(false);
  });
  it('lists unknown fields in an Other group instead of hiding them', () => {
    const extra = { ...fs, intraday: { ...fs.intraday, brand_new: 1.5 } } as unknown as FeatureSet;
    const other = featureGroups(extra).find((g) => g.id === 'other');
    expect(other?.rows.map((r) => r.id)).toEqual(['intraday.brand_new']);
  });
  it('marks missing values with a reason and never shows 0 for them', () => {
    const groups = featureGroups(fs);
    const vs = groups.flatMap((g) => g.rows).find((r) => r.key === 'vwap_slope')!;
    expect(vs.missing).toBe(true);
    expect(vs.text).toBe('—');
    expect(vs.why).toBeTruthy();
    expect(featureTotals(groups).missing).toBe(groups.reduce((a, g) => a + g.missing, 0));
  });
  it('marks present values stale when the data is stale', () => {
    const stale = { ...fs, quality: { ...fs.quality, stale: true } };
    const rows = featureGroups(stale).flatMap((g) => g.rows);
    expect(rows.filter((r) => !r.missing).every((r) => r.stale)).toBe(true);
    expect(rows.filter((r) => r.missing).every((r) => !r.stale)).toBe(true);
  });
  it('formats by kind', () => {
    expect(formatFeature('price', 12.344)).toBe('12.34');
    expect(formatFeature('pct_signed', 0.0123)).toBe('+1.2%');
    expect(formatFeature('logret', -0.00123)).toBe('−0.12%');
    expect(formatFeature('bool', true)).toBe('yes');
    expect(formatFeature('sign', -1)).toBe('below');
    expect(formatFeature('atr', 0.456)).toBe('0.46 ATR');
    expect(formatFeature('min', 12)).toBe('12 min');
    expect(formatFeature('num', null)).toBe('—');
    expect(formatFeature('num', Number.NaN)).toBe('—');
    expect(formatFeature('small', 0.000412)).toBe('4.12e−4');
    expect(formatFeature('small', 0)).toBe('0.0000');
  });
  it('explains why a value is missing', () => {
    const early = { ...fs, intraday: { ...fs.intraday, minute_of_session: 5 } };
    expect(missingReason('intraday', 'or_high', early)).toMatch(/09:45/);
    const closed = { ...fs, intraday: { ...fs.intraday, minute_of_session: null } };
    expect(missingReason('intraday', 'vwap', closed)).toMatch(/Outside/);
    const cold = { ...fs, quality: { ...fs.quality, warm: false } };
    expect(missingReason('daily', 'sma50', cold)).toMatch(/Not warm/);
  });
  it('groups follow docs/06 order with intraday first', () => {
    expect(FEATURE_GROUPS[0]!.scope).toBe('intraday');
    expect(FEATURE_GROUPS[FEATURE_GROUPS.length - 1]!.scope).toBe('daily');
  });
});

describe('plans, trades and live values', () => {
  it('keeps only the symbol and sorts newest first', () => {
    const a = session.account;
    const id = a.plans[0]?.symbol ?? 0;
    const mine = plansOf(a.plans, id);
    expect(mine.every((p) => p.symbol === id)).toBe(true);
    expect(mine.map((p) => p.created)).toEqual([...mine.map((p) => p.created)].sort().reverse());
    expect(plansOf(undefined, 1)).toEqual([]);
    expect(tradesOf(a.trades, null)).toEqual([]);
  });
  it('prefers a strictly newer live value but never shows live alone', () => {
    const a = { as_of: '2025-01-14T15:20:00.000Z', v: 1 };
    const b = { as_of: '2025-01-14T15:21:00.000Z', v: 2 };
    expect(newestByAsOf(a, b)).toBe(b);
    expect(newestByAsOf(b, a)).toBe(b);
    expect(newestByAsOf(a, { ...a, v: 3 })).toBe(a);
    expect(newestByAsOf(null, b)).toBeNull();
  });
});

const P = (p: number): Prob => ({ p, raw: p, lo: p - 0.1, hi: p + 0.1, status: 'shrunk', n: 50 });
function snap(as_of: string, top: PatternKind): InferenceResult {
  const kinds: PatternKind[] = ['spike_fade', 'trend_up', 'plunge_recover', 'trend_down', 'range'];
  return {
    symbol: 1,
    as_of,
    regime: { as_of, probs: [0.25, 0.25, 0.25, 0.25], state: 'chop', model_version: 1, warm: true },
    intraday: kinds.map((kind) => ({ kind, prob: P(kind === top ? 0.6 : 0.1), evidence: [] })),
    multiday: [
      { kind: 'rally', prob: P(0.5), evidence: [] },
      { kind: 'consolidation', prob: P(0.2), evidence: [] },
    ],
    vol: { sigma_day: 0.02, sigma_rem: 0.01, sigma_min: 0.001, ewma: null, har: null, method: 'ewma' },
    abstain: null,
    model_version: 1,
  };
}
const truth: TruthSymbolDay = {
  symbol: 1,
  day: '2025-01-14',
  episode: 'consolidation',
  episode_day: 2,
  episode_len: 6,
  day_type: 'trend_up',
  knots: [
    [0, 0],
    [1, 1.2],
  ],
  sigma_day: 0.021,
  gap: 0.002,
  catalyst: null,
  hod_min: 380,
  lod_min: 12,
  halts: 0,
  scripted: false,
};

describe('truth', () => {
  const history = [
    snap('2025-01-13T20:00:00.000Z', 'range'), // previous day: ignored
    snap('2025-01-14T14:50:00.000Z', 'range'), // 09:50
    snap('2025-01-14T15:30:00.000Z', 'trend_up'), // 10:30
    snap('2025-01-14T16:00:00.000Z', 'range'), // 11:00
    snap('2025-01-14T17:00:00.000Z', 'trend_up'), // 12:00
    snap('2025-01-14T19:00:00.000Z', 'trend_up'), // 14:00
    snap('2025-01-14T20:55:00.000Z', 'trend_up'), // 15:55
  ];
  it('keeps only the day’s snapshots', () => {
    expect(snapshotsOfDay(history, '2025-01-14')).toHaveLength(6);
  });
  it('reads each checkpoint from the latest snapshot at or before it', () => {
    const v = truthView(history, truth);
    expect(v.checkpoints.map((c) => c.at)).toEqual(['10:00 ET', '11:00 ET', '13:00 ET', '15:30 ET']);
    expect(v.checkpoints.map((c) => c.top)).toEqual(['range', 'range', 'trend_up', 'trend_up']);
    expect(v.checkpoints.map((c) => c.hit)).toEqual([false, false, true, true]);
    expect(v.checkpoints[0]!.trueProb?.p).toBeCloseTo(0.1);
  });
  it('leaves checkpoints after the last snapshot unreached', () => {
    const v = truthView(history.slice(0, 3), truth); // last snapshot 10:30
    expect(v.checkpoints.map((c) => c.top)).toEqual(['range', null, null, null]);
  });
  it('measures lead time from the start of the final unbroken run on the true type', () => {
    const v = truthView(history, truth);
    expect(v.leadFrom).toBe('2025-01-14T17:00:00.000Z');
    expect(v.leadMinutes).toBe(150);
    expect(truthView(history.slice(0, 4), truth).leadMinutes).toBeNull();
  });
  it('reports the episode at the latest snapshot', () => {
    const v = truthView(history, truth);
    expect(v.episodeTop).toBe('rally');
    expect(v.episodeTrueProb?.p).toBeCloseTo(0.2);
  });
  it('has no checkpoints filled when nothing was stored', () => {
    const v = truthView([], truth);
    expect(v.snapshots).toBe(0);
    expect(v.checkpoints.every((c) => c.top === null && c.hit === null)).toBe(true);
  });
  it('writes the generator side in plain rows', () => {
    const rows = truthRows(truth);
    expect(rows.find((r) => r.label === 'Episode')?.value).toBe('consolidation · day 2 of 6');
    expect(rows.find((r) => r.label === 'Low of day at')?.value).toBe('09:42 ET (minute 12)');
    expect(sessionMinuteTime('2025-01-14', 390)).toBe('16:00 ET');
  });
});

describe('fixture additions', () => {
  it('RSI stays within 0–100 and starts after its window', () => {
    const bars = session.market.bars(sym.spec.info.id, '1m', 200);
    const r = rsiSeries(bars);
    expect(r).toHaveLength(bars.length);
    expect(r.slice(0, 14).every((x) => x === null)).toBe(true);
    expect(r.slice(14).every((x) => x !== null && x >= 0 && x <= 100)).toBe(true);
  });
  it('inference history is ordered, ends with the current inference and never passes the clock', () => {
    const h = inferenceHistory(session, sym.spec.info.id);
    expect(h.length).toBeGreaterThan(5);
    const ts = h.map((x) => Date.parse(x.as_of));
    expect(ts).toEqual([...ts].sort((a, b) => a - b));
    expect(Math.max(...ts)).toBeLessThanOrEqual(session.market.now);
    for (const x of h) expect(x.intraday.reduce((a, y) => a + y.prob.p, 0)).toBeCloseTo(1, 6);
    expect(h[h.length - 1]).toEqual(session.market.inference(sym.spec.info.id));
  });
});
