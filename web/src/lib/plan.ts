/** Small facts about a trade plan that several screens show the same way. */
import type { TradePlan } from './types.ts';

/**
 * The entry reference price E of docs/09 §4.1, in price units: the limit price, the trigger of a stop-limit, else
 * the plan's reference price (market entries).
 */
export function entryPrice(p: Pick<TradePlan, 'entry' | 'ref_px'>): number {
  if (p.entry.type === 'limit') return p.entry.px;
  if (p.entry.type === 'stop_limit') return p.entry.trigger;
  return p.ref_px;
}

/** A record id from the query string (`?plan=12`): a positive integer, else null (absent, empty or malformed). */
export function parseId(raw: string | null | undefined): number | null {
  if (!raw || !/^\d+$/.test(raw)) return null;
  const n = Number(raw);
  return Number.isSafeInteger(n) && n > 0 ? n : null;
}
