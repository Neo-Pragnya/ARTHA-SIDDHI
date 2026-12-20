import { describe, expect, it } from 'vitest';
import type { InferenceResult, MarketRegime, Prob, RiskDecision, ScreenerRow, TradePlan } from '../src/lib/types.ts';
import {
  buildOrder,
  byProbability,
  EMPTY_ORDER,
  effectiveSelection,
  evidenceChoice,
  filterScreener,
  inspectorPlans,
  levelsPlan,
  matchDecision,
  parseScreenerTab,
  parseTag,
  regimeSlices,
  scoreFrac,
  tabCounts,
  tabRows,
  tagCounts,
  tagText,
} from '../src/pages/desk/model.ts';

const row = (ticker: string, over: Partial<ScreenerRow> = {}): ScreenerRow => ({
  symbol: ticker.charCodeAt(1),
  as_of: '2025-01-14T15:20:00.000Z',
  eligible: true,
  rejections: [],
  score: 50,
  rank: 1,
  tags: [],
  components: [],
  pump_risk: null,
  ticker,
  last: 10,
  change_pct: 0.01,
  gap_pct: 0.01,
  rvol: 1.5,
  atr_pct: 0.03,
  dollar_volume: 1e7,
  spread_bps: 3,
  top_pattern: 'trend_up',
  top_pattern_p: 0.4,
  has_plan: false,
  has_position: false,
  spark: [],
  ...over,
});

const prob = (p: number): Prob => ({ p, raw: p, lo: p - 0.05, hi: p + 0.05, status: 'calibrated', n: 100 });

const plan = (id: number, over: Partial<TradePlan> = {}): TradePlan =>
  ({
    id,
    symbol: 1,
    created: `2025-01-14T15:${String(10 + id).padStart(2, '0')}:00.000Z`,
    strategy: { id: 'orb_long', version: 1 },
    bucket: 'open',
    side: 'long',
    thesis: 'trend_up',
    entry: { type: 'stop_limit', trigger: 10.1, limit: 10.15 },
    ref_px: 10,
    stop_px: 9.8,
    targets: [{ px: 10.7, frac: 1 }],
    expiry: '2025-01-14T15:40:00.000Z',
    time_stop: '2025-01-14T17:20:00.000Z',
    r_per_share: 0.3,
    est_cost_per_share: 0.01,
    outcome: { p_target: prob(0.5), exp_r_net_lo: 0.1 } as TradePlan['outcome'],
    invalidation: [],
    evidence: [{ key: 'plan.k', value: 1, norm: 1, weight: 1, missing: false, note: null }],
    status: 'proposed',
    ...over,
  }) as TradePlan;

const rows = [
  row('ZAAA', { rank: 2, tags: ['gap_up', 'high_rvol'] }),
  row('ZBBB', { rank: 1, tags: ['high_rvol'], has_position: true }),
  row('ZCCC', { eligible: false, rank: null, rejections: ['spread_wide'], tags: ['pump_risk'] }),
];

describe('screener tabs and filters', () => {
  it('splits candidates, rejected and held', () => {
    expect(tabRows(rows, 'candidates').map((r) => r.ticker)).toEqual(['ZAAA', 'ZBBB']);
    expect(tabRows(rows, 'rejected').map((r) => r.ticker)).toEqual(['ZCCC']);
    expect(tabRows(rows, 'held').map((r) => r.ticker)).toEqual(['ZBBB']);
    expect(tabCounts(rows)).toEqual({ candidates: 2, rejected: 1, held: 1 });
  });
  it('filters by tag and by every text term (ticker, tags, codes)', () => {
    expect(filterScreener(rows, '', 'high_rvol').map((r) => r.ticker)).toEqual(['ZAAA', 'ZBBB']);
    expect(filterScreener(rows, 'zc spread', null).map((r) => r.ticker)).toEqual(['ZCCC']);
    expect(filterScreener(rows, 'pump-pattern', null).map((r) => r.ticker)).toEqual(['ZCCC']);
    expect(filterScreener(rows, 'gap high', null).map((r) => r.ticker)).toEqual(['ZAAA']);
    expect(filterScreener(rows, 'nothing', null)).toEqual([]);
  });
  it('counts tags in the fixed order and words pump risk carefully', () => {
    expect(tagCounts(rows)).toEqual([
      { tag: 'gap_up', n: 1 },
      { tag: 'high_rvol', n: 2 },
      { tag: 'pump_risk', n: 1 },
    ]);
    expect(tagText('pump_risk')).toBe('pump-pattern risk');
    expect(tagText('near_high')).toBe('near high');
  });
  it('parses URL values defensively', () => {
    expect(parseScreenerTab('held')).toBe('held');
    expect(parseScreenerTab('bogus')).toBe('candidates');
    expect(parseTag('squeeze')).toBe('squeeze');
    expect(parseTag('nope')).toBeNull();
  });
  it('selects the top-ranked candidate when the URL names none', () => {
    expect(effectiveSelection(rows, null)).toBe('ZBBB');
    expect(effectiveSelection(rows, 'ZCCC')).toBe('ZCCC');
    expect(effectiveSelection([], null)).toBeNull();
  });
  it('maps scores to a bar fraction', () => {
    expect(scoreFrac(53.7)).toBeCloseTo(0.537);
    expect(scoreFrac(-4)).toBe(0);
    expect(scoreFrac(140)).toBe(1);
  });
});

describe('inspector', () => {
  it('builds the regime bar in state order, normalised', () => {
    const r: MarketRegime = {
      as_of: '2025-01-14T15:20:00.000Z',
      probs: [0.2, 0.4, 0.2, 0.2],
      state: 'chop',
      model_version: 1,
      warm: true,
    };
    const s = regimeSlices(r);
    expect(s.map((x) => x.state)).toEqual(['bull', 'chop', 'bear', 'stress']);
    expect(s[1]!.from).toBeCloseTo(0.2);
    expect(s[3]!.from).toBeCloseTo(0.8);
    expect(regimeSlices(null)).toEqual([]);
  });
  it('orders hypotheses by probability, keeping ties in wire order', () => {
    const hs = [
      { kind: 'range' as const, prob: prob(0.2), evidence: [] },
      { kind: 'trend_up' as const, prob: prob(0.5), evidence: [] },
      { kind: 'spike_fade' as const, prob: prob(0.2), evidence: [] },
    ];
    expect(byProbability(hs).map((h) => h.kind)).toEqual(['trend_up', 'range', 'spike_fade']);
  });
  it('draws the hovered plan, else the selected one', () => {
    const ps = [plan(1), plan(2)];
    expect(levelsPlan(ps, 2, '1')?.id).toBe(2);
    expect(levelsPlan(ps, null, '1')?.id).toBe(1);
    expect(levelsPlan(ps, 9, null)).toBeNull();
  });
  it('lists plans in play before finished ones', () => {
    const ps = [plan(1, { status: 'closed' }), plan(2, { status: 'open' }), plan(3, { status: 'proposed' })];
    expect(inspectorPlans(ps).map((p) => p.id)).toEqual([2, 3, 1]);
  });
  it('chooses evidence by URL, then selected plan, then top hypothesis, then score', () => {
    const inf = {
      intraday: [
        { kind: 'range', prob: prob(0.2), evidence: [] },
        { kind: 'trend_up', prob: prob(0.6), evidence: [] },
      ],
      multiday: [{ kind: 'rally', prob: prob(0.3), evidence: [] }],
    } as unknown as InferenceResult;
    const ctx = { plans: [plan(4)], inference: inf, row: rows[0], plan: null };
    expect(evidenceChoice('multiday:rally', ctx)?.title).toBe('rally (episode)');
    expect(evidenceChoice(null, { ...ctx, plan: '4' })?.id).toBe('plan:4');
    expect(evidenceChoice(null, ctx)?.id).toBe('intraday:trend_up');
    expect(evidenceChoice('plan:99', { ...ctx, inference: null })?.id).toBe('score');
    expect(evidenceChoice('pump', ctx)?.id).toBe('intraday:trend_up');
  });
});

describe('manual order', () => {
  it('requires a whole positive quantity and the prices its type needs', () => {
    const r = buildOrder('ZAAA', { ...EMPTY_ORDER, qty: '1.5', type: 'stop_limit' }, 10);
    expect(r.body).toBeNull();
    expect(Object.keys(r.errors).sort()).toEqual(['px', 'qty', 'trigger']);
  });
  it('keeps the protective stop on the right side of the entry', () => {
    expect(buildOrder('ZAAA', { ...EMPTY_ORDER, qty: '10', px: '10', stopPx: '10.5' }, 10).errors.stopPx).toMatch(
      /below/,
    );
    expect(
      buildOrder('ZAAA', { ...EMPTY_ORDER, side: 'sell', qty: '10', px: '10', stopPx: '9' }, 10).errors.stopPx,
    ).toMatch(/above/);
    expect(buildOrder('ZAAA', { ...EMPTY_ORDER, type: 'market', qty: '5', stopPx: '11' }, 10).errors.stopPx).toMatch(
      /below/,
    );
  });
  it('builds the wire body for each type', () => {
    expect(buildOrder('ZAAA', { ...EMPTY_ORDER, qty: '100', px: '12.34', stopPx: '11.9' }, 12).body).toEqual({
      ticker: 'ZAAA',
      side: 'buy',
      qty: 100,
      kind: { type: 'limit', px: 12.34 },
      stop_px: 11.9,
    });
    expect(buildOrder('ZAAA', { ...EMPTY_ORDER, type: 'market', qty: '5' }, 10).body?.kind).toEqual({
      type: 'market',
    });
    expect(
      buildOrder('ZAAA', { ...EMPTY_ORDER, type: 'stop_limit', qty: '5', trigger: '10.1', px: '10.2' }, 10).body?.kind,
    ).toEqual({ type: 'stop_limit', stop: 10.1, limit: 10.2 });
    expect(buildOrder('ZAAA', { ...EMPTY_ORDER, type: 'stop', qty: '5', trigger: '9.5' }, 10).body?.stop_px).toBeNull();
  });
  it('matches the newest manual decision for the symbol after the command, ignoring earlier ones', () => {
    const d = (id: number, as_of: string, symbol = 7, type: 'manual' | 'exit' = 'manual'): RiskDecision => ({
      id,
      subject: { type, symbol },
      as_of,
      approved: true,
      checks: [],
      policy_version: 1,
    });
    const ds = [
      d(1, '2025-01-14T15:19:00.000Z'),
      d(2, '2025-01-14T15:20:00.000Z'),
      d(3, '2025-01-14T15:20:00.000Z', 8),
      d(4, '2025-01-14T15:21:00.000Z', 7, 'exit'),
    ];
    expect(matchDecision(ds, 7, '2025-01-14T15:20:00.000Z')?.id).toBe(2);
    expect(matchDecision(ds, 7, '2025-01-14T15:20:00.000Z', new Set([2]))).toBeNull();
    // No time from the acknowledgement or the clock (the engine answers `applies_after: null` while paused):
    // the newest decision not on screen before the order was sent.
    expect(matchDecision(ds, 7, null, new Set([1]))?.id).toBe(2);
    expect(matchDecision(ds, 7, null, new Set([1, 2]))).toBeNull();
    expect(matchDecision(undefined, 7, '2025-01-14T15:20:00.000Z')).toBeNull();
  });
});
