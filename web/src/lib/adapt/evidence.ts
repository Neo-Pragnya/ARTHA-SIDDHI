/**
 * Evidence lists (docs/03 §5). Plans from the engine repeat some items exactly (on 2026-12-19 a range-break plan
 * listed `intraday.ret_open_sigma`, `intraday.last_minus_vwap` and `intraday.range_30m_atr` twice with the same
 * values). The console shows each item once; items that share a key but differ are all kept.
 */
import type { Evidence } from '../types.ts';

/** The list without exact repeats (same key, value, norm, weight, missing flag and note), first one kept. */
export function uniqueEvidence(items: readonly Evidence[]): Evidence[] {
  const seen = new Set<string>();
  return items.filter((e) => {
    const id = JSON.stringify([e.key, e.value, e.norm, e.weight, e.missing, e.note]);
    if (seen.has(id)) return false;
    seen.add(id);
    return true;
  });
}

/** A React key for an evidence item that stays unique when two items share a key. */
export const evidenceKey = (e: Evidence, index: number): string => `${e.key}#${index}`;
