/**
 * Backtests (docs/04 §8, docs/11 §8). The list item carries `seeds_done` and `seeds_total`, so progress needs no
 * report; the report
 * itself answers `409 conflict` until every seed has finished. List items have no creation time; the engine lists
 * them newest first (queued and running ones first), and the console keeps that order.
 */
import { ApiError } from '../api.ts';
import { int } from '../format.ts';
import type { BacktestListItem } from '../types.ts';

export interface Progress {
  done: number;
  total: number;
  fraction: number;
  text: string;
}

/** Seeds finished out of seeds requested, with the words shown beside the bar. */
export function backtestProgress(
  item: Pick<BacktestListItem, 'status' | 'seeds_total' | 'seeds_done' | 'error'>,
): Progress {
  const total = item.seeds_total;
  const done = item.status === 'completed' ? total : Math.min(total, item.seeds_done);
  const fraction = total > 0 ? Math.min(1, done / total) : 0;
  const text =
    item.status === 'completed'
      ? `${int(total)} of ${int(total)} seeds`
      : item.status === 'failed'
        ? `failed after ${int(done)} of ${int(total)} seeds${item.error ? `: ${item.error}` : ''}`
        : item.status === 'queued'
          ? `queued · ${int(total)} seeds`
          : done === 0
            ? `starting · ${int(total)} seeds`
            : `${int(done)} of ${int(total)} seeds`;
  return { done, total, fraction, text };
}

/** True when a report request failed only because the backtest is still running (`409`). */
export const isStillRunning = (e: unknown): boolean => e instanceof ApiError && e.status === 409;

/** Position of each report in the engine's order (newest first), for a stable default sort. */
export function listOrder(items: readonly BacktestListItem[]): Map<string, number> {
  return new Map(items.map((b, i) => [b.report_id, i]));
}
