import { describe, expect, it } from 'vitest';
import type { Evidence, RiskCheck } from '../src/lib/types.ts';
import { checkText, evidenceView, orderChecks, orderEvidence, trailSteps } from '../src/ui/evidence/model.ts';

const ev = (key: string, over: Partial<Evidence> = {}): Evidence => ({
  key,
  value: 1,
  norm: 0.5,
  weight: 0.2,
  missing: false,
  note: null,
  ...over,
});

describe('risk checks', () => {
  const checks: RiskCheck[] = [
    { code: 'kill_switch', passed: true, value: 0, limit: 0, binding: null },
    { code: 'spread_wide', passed: false, value: 31.2, limit: 25, binding: null },
    { code: 'open_risk', passed: true, value: 1200, limit: 2000, binding: null },
    { code: 'position_cap', passed: false, value: 12_000, limit: 10_000, binding: null },
  ];
  it('lists failed first, keeping gate order otherwise', () => {
    expect(orderChecks(checks).map((c) => c.code)).toEqual(['spread_wide', 'position_cap', 'kill_switch', 'open_risk']);
  });
  it('formats value against limit by kind', () => {
    expect(checkText(checks[0]!)).toBeNull();
    expect(checkText(checks[1]!)).toEqual({ value: '31.2 bps', limit: '25.0 bps' });
    expect(checkText(checks[2]!)).toEqual({ value: '1,200', limit: '2,000' });
    expect(checkText({ code: 'liquidity_cap', passed: true, value: 10, limit: 47_262, binding: null })).toEqual({
      value: '10 sh',
      limit: '47,262 sh',
    });
    expect(checkText({ code: 'max_open_positions', passed: true, value: 3, limit: 8, binding: null })).toEqual({
      value: '3',
      limit: '8',
    });
  });
});

describe('evidence', () => {
  it('draws positive bars from the left and signed ones from the centre', () => {
    expect(evidenceView(ev('a')).bar).toEqual({ from: 0, to: 0.5 });
    expect(evidenceView(ev('b', { norm: -0.5 })).bar).toEqual({ from: 0.25, to: 0.5 });
    expect(evidenceView(ev('c', { norm: null })).bar).toBeNull();
  });
  it('marks missing values and informational weights', () => {
    const v = evidenceView(ev('m', { missing: true, value: null, weight: 0 }));
    expect(v.value).toBe('—');
    expect(v.missing).toBe(true);
    expect(v.weight).toBe('info');
  });
  it('orders by contribution, missing last', () => {
    const items = [ev('low', { norm: 0.1 }), ev('miss', { missing: true }), ev('high', { norm: 0.9 })];
    expect(orderEvidence(items).map((e) => e.key)).toEqual(['high', 'low', 'miss']);
  });
});

describe('plan trail', () => {
  it('marks every step not reached without data', () => {
    const s = trailSteps(null);
    expect(s.map((x) => x.id)).toEqual(['plan', 'allocation', 'decision', 'orders', 'fills', 'trade']);
    expect(s.every((x) => !x.reached && x.summary === 'Not reached')).toBe(true);
  });
});
