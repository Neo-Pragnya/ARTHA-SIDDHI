/**
 * Plans screen queries (docs/04 §6). Keys come from `runScope`, so the `plans`, `orders`, `decisions` and `trades`
 * channels refresh them (lib/live-core.ts INVALIDATIONS). Lists ask for the API maximum of 500 rows.
 */
import { useQueries, useQuery } from '@tanstack/react-query';
import { useCallback } from 'react';
import { api, unwrap, unwrapEnvelope, useRunId } from '../../lib/api.ts';
import { runScope } from '../../lib/keys.ts';
import { usePagedList } from '../../lib/paged.ts';
import { MAX_PAGE } from '../../lib/queries.ts';
import type { PlanTrailResponse, TradingDay } from '../../lib/types.ts';

export const LIST_LIMIT = MAX_PAGE;

/**
 * Plans of the run: `shadow=` from the Real / Shadow / All filter and `day=` when one session is in view (the server
 * filters both, so the 500-row page holds the plans asked for).
 */
export function usePlans(shadow: 'exclude' | 'only' | 'include' = 'exclude', day: TradingDay | null = null) {
  const run = useRunId();
  const query = { shadow, ...(day ? { day } : {}) };
  return usePagedList(runScope(run, 'plans', query), async (offset, limit) =>
    unwrapEnvelope(
      await api.GET('/runs/{run_id}/plans', { params: { path: { run_id: run }, query: { ...query, offset, limit } } }),
    ),
  );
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
 * Trails for several plans. The list items carry the allocation (`qty`, `binding`), so this is used only for shadow
 * plans, whose resolution (target, stop, timeout, not entered) is in the trail; the cache is shared with the inspector.
 */
export function usePlanTrails(ids: readonly number[]): Map<number, PlanTrailResponse | undefined> {
  const run = useRunId();
  const combine = useCallback(
    (rs: { data?: PlanTrailResponse }[]) => new Map(ids.map((id, i) => [id, rs[i]?.data])),
    [ids],
  );
  return useQueries({ queries: ids.map((id) => trailQuery(run, id)), combine });
}

/** Abstentions of the run, `day=` when one session is in view. */
export function useAbstentions(day: TradingDay | null = null) {
  const run = useRunId();
  const query = day ? { day } : {};
  return usePagedList(runScope(run, 'abstentions', query), async (offset, limit) =>
    unwrapEnvelope(
      await api.GET('/runs/{run_id}/abstentions', {
        params: { path: { run_id: run }, query: { ...query, offset, limit } },
      }),
    ),
  );
}
