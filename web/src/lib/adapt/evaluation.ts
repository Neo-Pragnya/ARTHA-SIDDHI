/**
 * Daily results for Evaluation (docs/11 §4). `groups?by=day` has a row only for days with closed trades, so a
 * session without trades would vanish from the bar chart. The engine's daily equity series
 * (`portfolio/history?every=day`, one point per session close) gives each session a bar: its change in equity, with
 * the trade count from the day groups. `sessionCloses` keeps the last point per ET day, so a finer series works too.
 */
import { parseTs, tradingDayOf } from '../time.ts';
import type { GroupStats, Money, PortfolioPoint } from '../types.ts';

export interface SessionBar {
  key: string;
  day: string;
  /** Change in equity over the session (dollars). */
  value: number;
  trades: number;
}

/** The last point of each ET trading day, oldest first (works on a 5-minute or a per-session series). */
export function sessionCloses(points: readonly PortfolioPoint[]): { day: string; equity: Money }[] {
  const byDay = new Map<string, { ms: number; equity: Money }>();
  for (const p of points) {
    const ms = parseTs(p.ts);
    if (ms === null) continue;
    const day = tradingDayOf(ms);
    const prev = byDay.get(day);
    if (!prev || ms >= prev.ms) byDay.set(day, { ms, equity: p.equity });
  }
  return [...byDay.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([day, v]) => ({ day, equity: v.equity }));
}

/** One bar per session: equity change against the previous close (the first against the starting equity). */
export function sessionBars(
  points: readonly PortfolioPoint[],
  startEquity: Money,
  dayGroups: readonly GroupStats[] = [],
): SessionBar[] {
  const trades = new Map(dayGroups.filter((g) => g.key !== 'all').map((g) => [g.key, g.trades]));
  let prev = startEquity;
  return sessionCloses(points).map(({ day, equity }) => {
    const bar = { key: day, day, value: Math.round((equity - prev) * 100) / 100, trades: trades.get(day) ?? 0 };
    prev = equity;
    return bar;
  });
}
