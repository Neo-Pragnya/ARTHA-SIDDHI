/**
 * Run resources read by more than one screen, so every screen shares one cache entry and one fetch: the policy,
 * open positions, closed trades and the symbol index. Pass `run` to read a specific run; by default the run in view
 * (`?run=` or the active paper run).
 */
import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import { useSymbols } from '../ui/shell/queries.ts';
import { api, unwrap, useRunId } from './api.ts';
import { runScope } from './keys.ts';
import type { RunId, SymbolInfo } from './types.ts';

/** The API's largest page (docs/04 §1). */
export const MAX_PAGE = 500;

function useRun(run?: RunId): RunId {
  const current = useRunId();
  return run ?? current;
}

/** The run's policy; it changes only with a new run, so it stays fresh for five minutes. */
export function usePolicy(run?: RunId) {
  const r = useRun(run);
  return useQuery({
    queryKey: runScope(r, 'policy'),
    staleTime: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/policy', { params: { path: { run_id: r } } })),
  });
}

/** Open positions of the run. */
export function usePositions(run?: RunId) {
  const r = useRun(run);
  return useQuery({
    queryKey: runScope(r, 'positions'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/positions', { params: { path: { run_id: r } } })),
  });
}

/** Closed trades, newest first, up to one page of 500 (the endpoint has no symbol filter; callers filter). */
export function useTrades(run?: RunId) {
  const r = useRun(run);
  return useQuery({
    queryKey: runScope(r, 'trades', { limit: MAX_PAGE }),
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/trades', { params: { path: { run_id: r }, query: { limit: MAX_PAGE } } })),
  });
}

/** Symbols of the run by id, for turning `symbol` ids in plans, orders and trades into tickers. */
export function useSymbolIndex(): Map<number, SymbolInfo> {
  const { data } = useSymbols();
  return useMemo(() => new Map((data ?? []).map((s) => [s.id, s])), [data]);
}
