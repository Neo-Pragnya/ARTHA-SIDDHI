import { describe, expect, it } from 'vitest';
import {
  bps,
  change,
  compact,
  direction,
  int,
  MISSING,
  money,
  moneySigned,
  multiple,
  pct,
  pctSigned,
  price,
  prob,
  probValue,
  rMultiple,
  statusText,
  tickDecimals,
} from '../src/lib/format.ts';
import type { Prob } from '../src/lib/types.ts';

describe('missing values', () => {
  it('render as an em dash, never 0', () => {
    for (const f of [price, pct, pctSigned, multiple, rMultiple, money, compact, bps, int, probValue, change])
      for (const x of [null, undefined, Number.NaN, Number.POSITIVE_INFINITY]) expect(f(x as never)).toBe(MISSING);
    expect(prob(null).text).toBe(MISSING);
  });
});

describe('prices', () => {
  it('round to the tick', () => {
    expect(price(12.344, 0.01)).toBe('12.34');
    expect(price(12.345001, 0.01)).toBe('12.35');
    expect(price(1234.5, 0.01)).toBe('1,234.50');
    expect(price(10, 0.05)).toBe('10.00');
    expect(price(10.07, 0.05)).toBe('10.05');
  });
  it('use four decimals for sub-dollar ticks', () => {
    expect(price(0.12345)).toBe('0.1235');
    expect(price(0.5, 0.0001)).toBe('0.5000');
    expect(price(1)).toBe('1.00');
    expect(tickDecimals(0.0001)).toBe(4);
    expect(tickDecimals(1)).toBe(0);
  });
  it('never show negative zero', () => {
    expect(price(-0)).toBe('0.0000');
    expect(price(-0.001, 0.01)).toBe('0.00');
    expect(price(-1.5)).toBe('−1.50');
  });
});

describe('percentages and direction', () => {
  it('one decimal, decimals in', () => {
    expect(pct(0.0123)).toBe('1.2%');
    expect(pct(-0.0123)).toBe('−1.2%');
    expect(pctSigned(0.0123)).toBe('+1.2%');
    expect(pctSigned(-0)).toBe('0.0%');
    expect(pctSigned(-0.0004)).toBe('0.0%');
    expect(pct(0.25, 0)).toBe('25%');
  });
  it('pair change with a direction mark', () => {
    expect(change(0.012)).toBe('▲ +1.2%');
    expect(change(-0.012)).toBe('▼ −1.2%');
    expect(change(0.0001)).toBe('▪ 0.0%');
    expect(direction(-0)).toBe('flat');
    expect(direction(null)).toBeNull();
  });
});

describe('multiples, R, money, volume, bps', () => {
  it('multiples carry ×', () => {
    expect(multiple(2.345)).toBe('2.3×');
    expect(multiple(0)).toBe('0.0×');
  });
  it('R has two decimals and a sign', () => {
    expect(rMultiple(1.25)).toBe('+1.25R');
    expect(rMultiple(-0.8)).toBe('−0.80R');
    expect(rMultiple(-0.001)).toBe('0.00R');
  });
  it('money has separators', () => {
    expect(money(100412.4)).toBe('100,412');
    expect(money(-1204.5, 2)).toBe('−1,204.50');
    expect(moneySigned(412)).toBe('+412');
    expect(moneySigned(-0.2)).toBe('0');
    expect(int(1234.4)).toBe('1,234');
  });
  it('volume is compact', () => {
    expect(compact(41200)).toBe('41.2K');
    expect(compact(1250000)).toBe('1.25M');
    expect(compact(2.1e9)).toBe('2.1B');
    expect(compact(999)).toBe('999');
    expect(compact(120000)).toBe('120K');
    expect(compact(999_999)).toBe('1M');
    expect(compact(0)).toBe('0');
  });
  it('basis points', () => {
    expect(bps(12.34)).toBe('12.3 bps');
    expect(bps(-3)).toBe('−3.0 bps');
  });
});

describe('probabilities', () => {
  const p = (over: Partial<Prob>): Prob => ({
    p: 0.58,
    raw: 0.6,
    lo: 0.51,
    hi: 0.65,
    status: 'calibrated',
    n: 212,
    ...over,
  });
  it('show calibration status', () => {
    expect(prob(p({})).text).toBe('0.58 ±0.07 · calibrated n=212');
    expect(prob(p({})).calibrated).toBe(true);
    expect(prob(p({ status: 'shrunk', n: 40 })).text).toBe('0.58 ±0.07 · shrunk n=40');
    const u = prob(p({ status: 'uncalibrated' }));
    expect(u.text).toBe('0.58 · uncalibrated');
    expect(u.calibrated).toBe(false);
  });
  it('clamp the value', () => {
    expect(probValue(1.2)).toBe('1.00');
    expect(probValue(-0.1)).toBe('0.00');
  });
  it('status words', () => {
    expect(statusText('partially_filled')).toBe('PARTIALLY FILLED');
  });
});
