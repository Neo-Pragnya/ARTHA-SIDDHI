import { describe, expect, it } from 'vitest';
import { FixtureSession } from '../fixtures/session.ts';
import type {
  Abstention,
  AllocationDecision,
  Policy,
  RiskCheck,
  RiskCode,
  SizingBound,
  TradePlan,
} from '../src/lib/types.ts';
import {
  ABSTAIN_CODES,
  ABSTAIN_MEANING,
  abstentionHeadline,
  abstentionKey,
  abstentionSummary,
  entryShort,
  entryText,
  evidenceLine,
  filterPlans,
  hrefWithRun,
  missingStepText,
  PIPELINE,
  parseAbstainCode,
  parseStatus,
  planDay,
  plansOfScope,
  rewardRisk,
  sizingNotes,
  sizingRows,
  smallestBound,
  statusCounts,
  targetText,
  trailOrders,
} from '../src/pages/plans/model.ts';
import { CHECK_COMPARATOR, checkConsistent, RISK_CODE_MEANING, shownComparator } from '../src/ui/evidence/model.ts';

const session = new FixtureSession(7);
const plans = session.account.plans;
const plan = (over: Partial<TradePlan> = {}): TradePlan => ({ ...plans[0]!, ...over });

const alloc = (over: Partial<AllocationDecision> = {}): AllocationDecision => ({
  plan: 1,
  as_of: '2025-01-14T15:00:00.000Z',
  rank: 1,
  utility: 0.2,
  qty: 100,
  notional: 2000,
  risk: 20,
  binding: 'cash',
  qty_by_risk: 400,
  qty_by_cash: 100,
  qty_by_position_cap: 500,
  qty_by_liquidity: 9000,
  qty_by_bucket: 300,
  kelly_scale: 1,
  ...over,
});

const policy = { min_notional: 500 } as Policy;

describe('pipeline', () => {
  it('counts every status, zero when absent', () => {
    const c = statusCounts(plans);
    expect(Object.keys(c)).toEqual([...PIPELINE]);
    expect(Object.values(c).reduce((a, b) => a + b, 0)).toBe(plans.length);
  });
  it('parses statuses from the query string', () => {
    expect(parseStatus('working')).toBe('working');
    expect(parseStatus('bogus')).toBeNull();
    expect(parseStatus(null)).toBeNull();
  });
  it('filters by day, strategy, bucket and status', () => {
    const day = planDay(plans[0]!);
    expect(day).toBe('2025-01-14');
    expect(plansOfScope(plans, { strategy: null, bucket: null, day })).toHaveLength(plans.length);
    expect(plansOfScope(plans, { strategy: null, bucket: null, day: '2025-01-15' })).toHaveLength(0);
    expect(plansOfScope(plans, { strategy: 'nope', bucket: null, day: null })).toHaveLength(0);
    const rejected = filterPlans(plans, { status: 'rejected', strategy: null, bucket: null, day: null });
    expect(rejected.every((p) => p.status === 'rejected')).toBe(true);
  });
});

describe('prices', () => {
  it('reads entries in words and short form', () => {
    expect(entryText({ type: 'limit', px: 12.344 })).toBe('limit 12.34');
    expect(entryText({ type: 'stop_limit', trigger: 12.3, limit: 12.35 })).toBe('stop 12.30 · limit 12.35');
    expect(entryText({ type: 'market' })).toBe('market');
    expect(entryShort({ type: 'stop_limit', trigger: 12.3, limit: 12.35 })).toBe('stp 12.30');
    expect(entryShort({ type: 'market' })).toBe('mkt');
  });
  it('reads targets and reward to risk', () => {
    expect(targetText([{ px: 12.8, frac: 1 }])).toBe('12.80');
    expect(
      targetText([
        { px: 12.8, frac: 0.5 },
        { px: 13.1, frac: 0.5 },
      ]),
    ).toBe('12.80 (50%) · 13.10 (50%)');
    expect(targetText([])).toBe('—');
    expect(rewardRisk(plan({ entry: { type: 'limit', px: 10 }, targets: [{ px: 12, frac: 1 }], r_per_share: 1 }))).toBe(
      2,
    );
    expect(rewardRisk(plan({ r_per_share: 0 }))).toBeNull();
  });
});

describe('why this size', () => {
  it('finds the smallest bound with the docs/09 tie order', () => {
    expect(smallestBound(alloc())).toEqual({ bound: 'cash', qty: 100 });
    expect(smallestBound(alloc({ qty_by_risk: 100 })).bound).toBe('risk');
    expect(smallestBound(alloc({ qty_by_bucket: 100, qty_by_liquidity: 100 })).bound).toBe('cash');
  });
  it('lists six bounds with the binding one marked', () => {
    const rows = sizingRows(alloc());
    expect(rows.map((r) => r.id)).toEqual(['risk', 'kelly', 'cash', 'position_cap', 'liquidity', 'bucket']);
    expect(rows.filter((r) => r.binding).map((r) => r.id)).toEqual(['cash']);
    expect(rows.find((r) => r.id === 'cash')!.smallest).toBe(true);
  });
  it('marks risk and Kelly together when Kelly binds', () => {
    const rows = sizingRows(alloc({ binding: 'kelly', qty_by_risk: 50, qty: 50, kelly_scale: 0.4 }));
    expect(rows.filter((r) => r.binding).map((r) => r.id)).toEqual(['risk', 'kelly']);
    expect(rows.find((r) => r.id === 'kelly')!.value).toBe('0.40×');
  });
  it('marks the bound that allows no shares when zero binds', () => {
    const rows = sizingRows(alloc({ binding: 'zero', qty: 0, qty_by_bucket: -3 }));
    expect(rows.filter((r) => r.binding).map((r) => r.id)).toEqual(['bucket']);
  });
  it('explains the size and warns on inconsistencies', () => {
    const p = plan({ entry: { type: 'limit', px: 20 }, r_per_share: 0.15, est_cost_per_share: 0.05 });
    const ok = sizingNotes(alloc(), p, policy);
    expect(ok).toHaveLength(1);
    expect(ok[0]!.text).toMatch(/cash bound set 100 shares/);
    const wrongQty = sizingNotes(alloc({ qty: 120 }), p, policy);
    expect(wrongQty.some((n) => n.tone === 'warn' && /differs from the smallest bound/.test(n.text))).toBe(true);
    const wrongBinding = sizingNotes(alloc({ binding: 'bucket' }), p, policy);
    expect(wrongBinding.some((n) => /marked binding bound is bucket envelope/.test(n.text))).toBe(true);
    const tiny = sizingNotes(alloc({ qty: 2, qty_by_cash: 2, risk: 0.4 }), p, policy);
    expect(tiny.some((n) => /below the minimum notional/.test(n.text))).toBe(true);
    const badRisk = sizingNotes(alloc({ risk: 99 }), p, policy);
    expect(badRisk.some((n) => /Recorded risk/.test(n.text))).toBe(true);
  });
  it('says why a plan was not funded, from the bound that reached zero', () => {
    const p = plan({ entry: { type: 'limit', px: 20 }, r_per_share: 0.15, est_cost_per_share: 0.05 });
    const why = (binding: SizingBound) => sizingNotes(alloc({ qty: 0, risk: 0, binding }), p, policy)[0]!.text;
    expect(why('kelly')).toMatch(/Kelly sizing found no edge/);
    expect(why('bucket')).toBe('Not funded: zero quantity, bucket envelope used up.');
    expect(why('min_notional')).toMatch(/below the minimum notional/);
    expect(why('slots')).toMatch(/no open-position slot left/);
    expect(why('zero')).toMatch(/loss per share is zero or negative/);
  });
  it('agrees with the fixture allocations', () => {
    for (const a of session.account.allocations.values()) {
      const rows = sizingRows(a);
      expect(rows.some((r) => r.binding) || a.binding === 'zero').toBe(true);
    }
  });
});

describe('trail steps', () => {
  it('says why a step is empty from the status', () => {
    expect(missingStepText('orders', 'rejected')).toMatch(/rejected/);
    expect(missingStepText('fills', 'expired')).toMatch(/expired unfilled/);
    expect(missingStepText('trade', 'open')).toMatch(/still open/);
    expect(missingStepText('trade', 'expired')).toMatch(/never opened/);
    expect(missingStepText('allocation', 'proposed')).toMatch(/next allocation pass/);
  });
  it('orders the plan orders entry first', () => {
    const p = plans.find((x) => x.status === 'closed')!;
    const orders = session.account.orders.filter((o) => o.intent.plan === p.id).reverse();
    expect(trailOrders({ orders })[0]!.intent.role).toBe('entry');
  });
});

describe('abstentions', () => {
  const ab = (code: Abstention['code'], strategy = 'orb_long', as_of = '2025-01-14T15:00:00.000Z'): Abstention => ({
    symbol: 3,
    as_of,
    strategy: { id: strategy, version: 1 },
    code,
    detail: [{ key: 'outcome.exp_r_net_lo', value: -0.04, norm: 0.2, weight: 1, missing: false, note: null }],
    plan: null,
  });
  it('has a meaning for every code', () => {
    expect(ABSTAIN_CODES).toHaveLength(10);
    for (const c of ABSTAIN_CODES) expect(ABSTAIN_MEANING[c].length).toBeGreaterThan(10);
    expect(parseAbstainCode('no_setup')).toBe('no_setup');
    expect(parseAbstainCode('x')).toBeNull();
  });
  it('summarises by code, most frequent first', () => {
    const s = abstentionSummary([ab('no_setup'), ab('negative_edge', 'vwap'), ab('no_setup', 'vwap')]);
    expect(s[0]).toEqual({ code: 'no_setup', count: 2, strategies: ['orb_long', 'vwap'] });
    expect(s[1]!.code).toBe('negative_edge');
  });
  it('answers why nothing was proposed', () => {
    expect(abstentionHeadline(0, [])).toMatch(/No plans and no abstentions/);
    expect(abstentionHeadline(3, [])).toMatch(/every forming setup became a plan/);
    expect(abstentionHeadline(1, [ab('no_setup'), ab('no_setup')])).toBe(
      '2 abstentions against 1 plan; most often no setup (2).',
    );
    expect(abstentionHeadline(0, [ab('no_setup'), ab('no_setup')], 2)).toBe(
      '2 abstentions against 0 plans; most often no setup (2).',
    );
    expect(abstentionHeadline(0, [ab('no_setup'), ab('no_setup')], 640)).toBe(
      'The first 2 abstentions against 0 plans; most often no setup (2). 640 abstentions in all; load more below the table to count the rest.',
    );
  });
  it('keys and summarises evidence', () => {
    expect(abstentionKey(ab('halted'))).toBe('2025-01-14T15:00:00.000Z|3|orb_long|halted');
    expect(evidenceLine(ab('halted').detail)).toBe('outcome.exp_r_net_lo −0.04');
    expect(evidenceLine([])).toBe('—');
  });
});

describe('risk-code meanings and comparators', () => {
  const all: RiskCode[] = session.account.decisions[0]!.checks.map((c) => c.code);
  it('has a plain-language meaning for all 27 codes', () => {
    expect(all).toHaveLength(27);
    for (const c of all) expect(RISK_CODE_MEANING[c]).toMatch(/\.$/);
  });
  it('checks the recorded result against value and limit', () => {
    const c = (code: RiskCode, passed: boolean, value: number, limit: number): RiskCheck => ({
      code,
      passed,
      value,
      limit,
      binding: null,
    });
    expect(checkConsistent(c('spread_wide', false, 31.5, 25))).toBe(true);
    // Loss checks: positive loss fractions against positive limits; they pass at the limit (docs/09 §5).
    expect(checkConsistent(c('daily_loss_limit', true, 0.015, 0.015))).toBe(true);
    expect(checkConsistent(c('daily_loss_limit', true, -0.004, 0.015))).toBe(true);
    expect(checkConsistent(c('daily_loss_limit', false, 0.0151, 0.015))).toBe(true);
    expect(checkConsistent(c('drawdown_limit', true, 0.06, 0.06))).toBe(true);
    expect(shownComparator(c('daily_loss_limit', true, 0.01, 0.015))).toBe('≤');
    expect(checkConsistent(c('spread_wide', true, 31.5, 25))).toBe(false);
    expect(checkConsistent(c('max_open_positions', false, 8, 8))).toBe(true);
    expect(checkConsistent(c('zero_quantity', false, 0, 0))).toBe(true);
    expect(checkConsistent(c('price_below_min', true, 5, 5))).toBe(true);
    expect(checkConsistent(c('kill_switch', true, 0, 0))).toBeNull();
    expect(shownComparator(c('spread_wide', false, 31.5, 25))).toBe('>');
    expect(shownComparator(c('spread_wide', true, 12, 25))).toBe('≤');
    expect(Object.keys(CHECK_COMPARATOR)).toHaveLength(18);
  });
  it('finds every fixture decision consistent', () => {
    for (const d of session.account.decisions)
      for (const ch of d.checks) expect(checkConsistent(ch), `${d.id} ${ch.code}`).not.toBe(false);
  });
});

describe('links', () => {
  it('keeps the viewed run', () => {
    expect(hrefWithRun('/orders', { plan: '7' }, '?run=run_abc&x=1')).toBe('/orders?plan=7&run=run_abc');
    expect(hrefWithRun('/symbol/ZABC', {}, '')).toBe('/symbol/ZABC');
  });
});
