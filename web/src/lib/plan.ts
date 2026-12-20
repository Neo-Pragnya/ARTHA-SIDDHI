/** Small facts about a trade plan that several screens show the same way. */
import type { PlanResolution, TradePlan } from './types.ts';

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

/**
 * A shadow resolution in a few words: `target +1.48 R`, `stop −1.00 R`, `timeout +0.12 R`, `not entered`, or
 * `unresolved` while the tracker still follows the plan (no resolution yet).
 */
export function shadowResultText(r: Pick<PlanResolution, 'outcome' | 'r'> | null | undefined): string {
  if (!r) return 'unresolved';
  if (r.outcome === 'not_entered') return 'not entered';
  const sign = r.r > 0 ? '+' : r.r < 0 ? '−' : '';
  return `${r.outcome} ${sign}${Math.abs(r.r).toFixed(2)} R`;
}
