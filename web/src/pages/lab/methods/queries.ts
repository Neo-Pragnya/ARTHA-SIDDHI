/**
 * Reads for the backtest methods (docs/04 §8a): the settable keys with their defaults, one sweep's summary (polled
 * while a point is still queued or running, which the server answers `409`), and the comparison of two reports.
 */
import { useQuery } from '@tanstack/react-query';
import { isStillRunning } from '../../../lib/adapt/backtests.ts';
import { ApiError, api, unwrap } from '../../../lib/api.ts';
import { POLL_MS } from '../queries.ts';

export const methodKeys = {
  configKeys: ['global', 'config-keys'] as const,
  sweep: (id: string) => ['global', 'sweep', id] as const,
  compare: (a: string, b: string, unpaired: boolean) => ['global', 'compare', a, b, unpaired] as const,
};

/** `GET /config/keys`: every dotted key `--set` accepts, with its default value. */
export function useConfigKeys() {
  return useQuery({
    queryKey: methodKeys.configKeys,
    staleTime: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET('/config/keys', { params: { query: { limit: 500 } } })),
  });
}

/**
 * True while a sweep may still be running: `409`, or `404` while some backtest is queued or running. The engine
 * writes the sweep file only when its last point has finished and answers `404` ("not found (or not finished)")
 * before that, although its contract text says `409`; the console accepts both (docs/plan/contract-changes.md).
 */
export function sweepPending(error: unknown, backtestsRunning: boolean): boolean {
  return isStillRunning(error) || (backtestsRunning && error instanceof ApiError && error.status === 404);
}

export function useSweep(id: string | null, backtestsRunning: boolean) {
  return useQuery({
    queryKey: methodKeys.sweep(id ?? '-'),
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET('/backtests/sweeps/{sweep_id}', { params: { path: { sweep_id: id ?? '' } } })),
    refetchInterval: (q) => (sweepPending(q.state.error, backtestsRunning) ? POLL_MS : false),
  });
}

export function useComparison(pair: [string, string] | null, unpaired: boolean) {
  return useQuery({
    queryKey: methodKeys.compare(pair?.[0] ?? '-', pair?.[1] ?? '-', unpaired),
    enabled: !!pair,
    queryFn: async () =>
      unwrap(
        await api.GET('/backtests/compare', {
          params: { query: { a: pair?.[0], b: pair?.[1], ...(unpaired ? { unpaired: true } : {}) } },
        }),
      ),
    refetchInterval: (q) => (isStillRunning(q.state.error) ? POLL_MS : false),
  });
}
