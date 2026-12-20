/**
 * Plans screen queries (docs/04 §6). Keys come from `runScope`, so the `plans`, `orders`, `decisions` and `trades`
 * channels refresh them (lib/live-core.ts INVALIDATIONS). Lists ask for the API maximum of 500 rows.
 */
import { useQueries, useQuery } from '@tanstack/react-query';
import { useCallback, useMemo } from 'react';
import { api, unwrap, useRunId } from '../../lib/api.ts';
import { runScope } from '../../lib/keys.ts';
import type { PlanTrailResponse, SymbolInfo } from '../../lib/types.ts';
import { useSymbols } from '../../ui/shell/queries.ts';

export const LIST_LIMIT = 500;

/** Symbol id → `SymbolInfo` for the run (ticker, tick, sector). */
export function useSymbolIndex(): Map<number, SymbolInfo> {
  const { data } = useSymbols();
  return useMemo(() => new Map((data ?? []).map((s) => [s.id, s])), [data]);
}

export function usePlans() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'plans', { limit: LIST_LIMIT }),
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/plans', { params: { path: { run_id: run }, query: { limit: LIST_LIMIT } } }),
      ),
  });
}

const trailQuery = (run: string, id: number) => ({
  queryKey: runScope(run, 'plan', id),
  queryFn: async (): Promise<PlanTrailResponse> =>
    unwrap(await api.GET('/runs/{run_id}/plans/{plan_id}', { params: { path: { run_id: run, plan_id: id } } })),
});

/** The whole trail of one plan: plan, allocation, decision, orders, fills, trade. */
export function usePlanTrail(id: number | null) {
  const run = useRunId();
  return useQuery({ ...trailQuery(run, id ?? 0), enabled: id !== null });
}

/**
 * Trails for several plans, for the list's quantity and binding-bound columns: `GET /plans` carries no allocation
 * (an API gap, see the WP-21 report), so each listed plan's trail is read; the cache is shared with the inspector.
 */
export function usePlanTrails(ids: readonly number[]): Map<number, PlanTrailResponse | undefined> {
  const run = useRunId();
  const combine = useCallback(
    (rs: { data?: PlanTrailResponse }[]) => new Map(ids.map((id, i) => [id, rs[i]?.data])),
    [ids],
  );
  return useQueries({ queries: ids.map((id) => trailQuery(run, id)), combine });
}

export function useAbstentions() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'abstentions', { limit: LIST_LIMIT }),
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/abstentions', {
          params: { path: { run_id: run }, query: { limit: LIST_LIMIT } },
        }),
      ),
  });
}

export function usePolicy() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'policy'),
    staleTime: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/policy', { params: { path: { run_id: run } } })),
  });
}
