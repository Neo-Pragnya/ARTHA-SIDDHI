/**
 * Time display (docs/12 §3.2 "Time"): every time is shown in America/New_York with the suffix `ET`, whatever the
 * browser's own zone. Wire times are RFC 3339 UTC strings (`Ts`); trading days are `YYYY-MM-DD` strings.
 */
import { MISSING } from './format.ts';
import type { TradingDay, Ts } from './types.ts';

export const ZONE = 'America/New_York';

const parts = new Intl.DateTimeFormat('en-US', {
  timeZone: ZONE,
  hourCycle: 'h23',
  year: 'numeric',
  month: 'numeric',
  day: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  weekday: 'short',
});

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

export interface EtParts {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
  second: number;
  weekday: string;
}

/** Parses a wire time to epoch milliseconds, or null when absent or invalid. */
export function parseTs(ts: Ts | null | undefined): number | null {
  if (!ts) return null;
  const ms = Date.parse(ts);
  return Number.isFinite(ms) ? ms : null;
}

/** The wall-clock parts of an instant in New York. */
export function etParts(ms: number): EtParts {
  const out: Record<string, string> = {};
  for (const p of parts.formatToParts(new Date(ms))) out[p.type] = p.value;
  return {
    year: Number(out.year),
    month: Number(out.month),
    day: Number(out.day),
    hour: Number(out.hour) % 24,
    minute: Number(out.minute),
    second: Number(out.second),
    weekday: out.weekday ?? '',
  };
}

/** New York's offset from UTC at an instant, in minutes (−300 in winter, −240 in summer). */
export function etOffsetMinutes(ms: number): number {
  const p = etParts(ms);
  const asUtc = Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute, p.second);
  return Math.round((asUtc - Math.floor(ms / 1000) * 1000) / 60000);
}

const two = (n: number) => String(n).padStart(2, '0');

/** `10:42 ET`, or `10:42:05 ET` with seconds. */
export function formatTime(ts: Ts | null | undefined, opts: { seconds?: boolean; suffix?: boolean } = {}): string {
  const ms = parseTs(ts);
  if (ms === null) return MISSING;
  const p = etParts(ms);
  const t = `${two(p.hour)}:${two(p.minute)}${opts.seconds ? `:${two(p.second)}` : ''}`;
  return opts.suffix === false ? t : `${t} ET`;
}

/** `14 Jan 10:42 ET`. */
export function formatDateTime(ts: Ts | null | undefined): string {
  const ms = parseTs(ts);
  if (ms === null) return MISSING;
  const p = etParts(ms);
  return `${p.day} ${MONTHS[p.month - 1]} ${two(p.hour)}:${two(p.minute)} ET`;
}

/** The global bar's virtual clock: `Tue 14 Jan 10:42:00 ET`. */
export function formatClock(ts: Ts | null | undefined): string {
  const ms = parseTs(ts);
  if (ms === null) return MISSING;
  const p = etParts(ms);
  return `${p.weekday} ${p.day} ${MONTHS[p.month - 1]} ${two(p.hour)}:${two(p.minute)}:${two(p.second)} ET`;
}

/** A trading day: `Tue 14 Jan 2025`. */
export function formatDay(day: TradingDay | null | undefined): string {
  if (!day || !/^\d{4}-\d{2}-\d{2}$/.test(day)) return MISSING;
  const [y, m, d] = day.split('-').map(Number) as [number, number, number];
  const wd = new Date(Date.UTC(y, m - 1, d)).getUTCDay();
  return `${WEEKDAYS[wd]} ${d} ${MONTHS[m - 1]} ${y}`;
}

/** The New York trading date of an instant, `YYYY-MM-DD`. */
export function tradingDayOf(ms: number): TradingDay {
  const p = etParts(ms);
  return `${p.year}-${two(p.month)}-${two(p.day)}`;
}

/** The instant of a New York wall-clock time on a trading day (handles both DST offsets). */
export function etInstant(day: TradingDay, hour: number, minute = 0): number {
  const [y, m, d] = day.split('-').map(Number) as [number, number, number];
  const guess = Date.UTC(y, m - 1, d, hour, minute);
  // Two passes: the offset at the guessed instant, then at the corrected instant (DST changes happen at 02:00).
  let ms = guess - etOffsetMinutes(guess) * 60000;
  ms = guess - etOffsetMinutes(ms) * 60000;
  return ms;
}

/** Milliseconds to a wire time string. */
export const toTs = (ms: number): Ts => new Date(ms).toISOString();

/**
 * Chart time for Lightweight Charts, which draws its axis in UTC: the instant shifted by New York's offset, in
 * seconds, so the axis reads New York wall-clock time.
 */
export function chartTime(ts: Ts | number): number {
  const ms = typeof ts === 'number' ? ts : (parseTs(ts) ?? 0);
  return Math.floor(ms / 1000) + etOffsetMinutes(ms) * 60;
}

/** Whole minutes between two wire times (b − a), or null. */
export function minutesBetween(a: Ts | null | undefined, b: Ts | null | undefined): number | null {
  const x = parseTs(a);
  const y = parseTs(b);
  return x === null || y === null ? null : Math.round((y - x) / 60000);
}

/** A duration in minutes as `1h 05m` or `42m`. */
export function formatDuration(min: number | null | undefined): string {
  if (min === null || min === undefined || !Number.isFinite(min)) return MISSING;
  const m = Math.max(0, Math.round(min));
  return m >= 60 ? `${Math.floor(m / 60)}h ${two(m % 60)}m` : `${m}m`;
}
