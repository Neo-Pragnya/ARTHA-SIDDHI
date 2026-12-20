import { describe, expect, it } from 'vitest';
import { POLICY_DEFAULTS } from '../fixtures/builders.ts';
import { bucketRows, configRows, formatConfigValue, paramRows } from '../src/pages/settings/model.ts';

describe('formatConfigValue', () => {
  it('chooses units from the key name', () => {
    expect(formatConfigValue('risk_per_trade', 0.005)).toBe('0.50%');
    expect(formatConfigValue('max_gross_frac', 0.7)).toBe('70.0%');
    expect(formatConfigValue('max_spread_bps', 25)).toBe('25.0 bps');
    expect(formatConfigValue('max_data_age_s', 120)).toBe('120 s');
    expect(formatConfigValue('cooldown_after_stop_min', 30)).toBe('30 min');
    expect(formatConfigValue('max_orders_per_min', 30)).toBe('30 per min');
    expect(formatConfigValue('min_price', 5)).toBe('$5.00');
    expect(formatConfigValue('flat_by', [15, 50])).toBe('15:50 ET');
    expect(formatConfigValue('allow_short', false)).toBe('no');
    expect(formatConfigValue('restricted_catalysts', ['offering', 'press_release'])).toBe('offering, press release');
    expect(formatConfigValue('scripts', [])).toBe('none');
    expect(formatConfigValue('version', 3)).toBe('v3');
    expect(formatConfigValue('taf_per_share', 0.000166)).toBe('0.000166');
    expect(formatConfigValue('initial_regime', null)).toBe('—');
  });
});

describe('configRows', () => {
  it('lists scalars, skips nested objects, marks changes from the defaults', () => {
    const p = { ...POLICY_DEFAULTS, risk_per_trade: 0.0025 };
    const rows = configRows(p, POLICY_DEFAULTS, ['exec']);
    expect(rows.some((r) => r.key === 'buckets')).toBe(false);
    expect(rows.some((r) => r.key === 'exec')).toBe(false);
    const changed = rows.filter((r) => r.changedFrom !== null);
    expect(changed).toEqual([{ key: 'risk_per_trade', label: 'risk per trade', value: '0.25%', changedFrom: '0.50%' }]);
    expect(configRows(p).every((r) => r.changedFrom === null)).toBe(true);
  });
});

describe('bucketRows and params', () => {
  it('reads windows, weights and entry rules', () => {
    const rows = bucketRows(POLICY_DEFAULTS);
    expect(rows[1]).toMatchObject({ label: 'open', window: '09:30–10:30 ET', weight: '25/110 (22.7%)', enabled: true });
    expect(rows.find((r) => r.id === 'observation')!.entries).toBe('no (observe only)');
  });
  it('sorts parameters by name', () => {
    expect(paramRows({ min_rvol: 1.5, max_p: 0.35 })).toEqual([
      { key: 'max_p', value: '0.35' },
      { key: 'min_rvol', value: '1.5' },
    ]);
  });
});
