import { describe, expect, it } from 'vitest';
import {
  chartTime,
  etInstant,
  etOffsetMinutes,
  formatClock,
  formatDateTime,
  formatDay,
  formatDuration,
  formatTime,
  minutesBetween,
  tradingDayOf,
} from '../src/lib/time.ts';

describe('New York display', () => {
  it('formats in ET regardless of the process zone', () => {
    expect(formatTime('2025-01-14T15:42:05.000Z')).toBe('10:42 ET');
    expect(formatTime('2025-01-14T15:42:05.000Z', { seconds: true })).toBe('10:42:05 ET');
    expect(formatClock('2025-01-14T15:42:00.000Z')).toBe('Tue 14 Jan 10:42:00 ET');
    expect(formatDateTime('2025-07-01T13:30:00.000Z')).toBe('1 Jul 09:30 ET');
    expect(formatDay('2025-01-14')).toBe('Tue 14 Jan 2025');
  });
  it('missing and invalid input is a dash', () => {
    expect(formatTime(null)).toBe('—');
    expect(formatClock('nope')).toBe('—');
    expect(formatDay('2025/01/14')).toBe('—');
    expect(formatDuration(null)).toBe('—');
  });
  it('midnight is 00, not 24', () => {
    expect(formatTime('2025-01-14T05:00:00.000Z')).toBe('00:00 ET');
  });
});

describe('daylight saving', () => {
  it('offset is −300 in winter and −240 in summer', () => {
    expect(etOffsetMinutes(Date.parse('2025-01-14T15:00:00Z'))).toBe(-300);
    expect(etOffsetMinutes(Date.parse('2025-07-14T15:00:00Z'))).toBe(-240);
  });
  it('the open is 09:30 ET on both sides of the spring change (9 March 2025)', () => {
    expect(new Date(etInstant('2025-03-07', 9, 30)).toISOString()).toBe('2025-03-07T14:30:00.000Z');
    expect(new Date(etInstant('2025-03-10', 9, 30)).toISOString()).toBe('2025-03-10T13:30:00.000Z');
    expect(formatTime('2025-03-09T06:59:00.000Z')).toBe('01:59 ET');
    expect(formatTime('2025-03-09T07:00:00.000Z')).toBe('03:00 ET');
  });
  it('the autumn change (2 November 2025) repeats 01:00–02:00', () => {
    expect(formatTime('2025-11-02T05:30:00.000Z')).toBe('01:30 ET');
    expect(formatTime('2025-11-02T06:30:00.000Z')).toBe('01:30 ET');
    expect(new Date(etInstant('2025-11-03', 9, 30)).toISOString()).toBe('2025-11-03T14:30:00.000Z');
  });
  it('trading day follows the New York date', () => {
    expect(tradingDayOf(Date.parse('2025-01-15T03:00:00Z'))).toBe('2025-01-14');
  });
  it('chart time reads New York wall clock on a UTC axis', () => {
    const t = chartTime('2025-01-14T14:30:00.000Z');
    expect(new Date(t * 1000).toISOString()).toBe('2025-01-14T09:30:00.000Z');
    const s = chartTime('2025-07-14T13:30:00.000Z');
    expect(new Date(s * 1000).toISOString()).toBe('2025-07-14T09:30:00.000Z');
  });
});

describe('durations', () => {
  it('minutes between and formatted', () => {
    expect(minutesBetween('2025-01-14T14:30:00Z', '2025-01-14T15:35:00Z')).toBe(65);
    expect(formatDuration(65)).toBe('1h 05m');
    expect(formatDuration(42)).toBe('42m');
  });
});
