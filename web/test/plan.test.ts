import { describe, expect, it } from 'vitest';
import { entryPrice, parseId } from '../src/lib/plan.ts';

describe('entryPrice', () => {
  it('uses the limit, the stop-limit trigger or the reference price as E', () => {
    expect(entryPrice({ entry: { type: 'limit', px: 10 }, ref_px: 9 })).toBe(10);
    expect(entryPrice({ entry: { type: 'stop_limit', trigger: 11, limit: 11.1 }, ref_px: 9 })).toBe(11);
    expect(entryPrice({ entry: { type: 'market' }, ref_px: 9 })).toBe(9);
  });
});

describe('parseId', () => {
  it('accepts positive integers only', () => {
    expect(parseId('12')).toBe(12);
    expect(parseId('')).toBeNull();
    expect(parseId(null)).toBeNull();
    expect(parseId('0')).toBeNull();
    expect(parseId('1.5')).toBeNull();
    expect(parseId('x')).toBeNull();
  });
});
