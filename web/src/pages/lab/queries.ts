/**
 * Lab reads and commands (docs/04 §3, §8): runs, per-run summaries, defaults, creating and deleting runs,
 * backtests (polled while running) and truth reports.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { isStillRunning } from '../../lib/adapt/backtests.ts';
import { api, errorText, refreshAfterChange, unwrap, unwrapEnvelope } from '../../lib/api.ts';
import { globalKeys, runScope } from '../../lib/keys.ts';
import { usePagedList } from '../../lib/paged.ts';
import type { CreateBacktestBody, CreateRunBody, RunId } from '../../lib/types.ts';
import { announce } from '../../ui/store.ts';

/** Poll interval while a backtest runs (ms). */
export const POLL_MS = 1000;

/** Every stored run, page by page (`meta.total` counts them all). */
export function useRuns() {
  return usePagedList(globalKeys.runs(), async (offset, limit) =>
    unwrapEnvelope(await api.GET('/runs', { params: { query: { offset, limit } } })),
  );
}

export function useSummary(run: RunId | null) {
  return useQuery({
    queryKey: runScope(run ?? '-', 'evaluation'),
    enabled: !!run,
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/evaluation', { params: { path: { run_id: run ?? '' } } })),
  });
}

export function useRunInfoOf(run: RunId | null) {
  return useQuery({
    queryKey: runScope(run ?? '-', 'run'),
    enabled: !!run,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}', { params: { path: { run_id: run ?? '' } } })),
  });
}

export function useDefaults() {
  return useQuery({
    queryKey: globalKeys.defaults,
    staleTime: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET('/config/defaults')),
  });
}

export function useCreateRun() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateRunBody) => unwrap(await api.POST('/runs', { body })),
    onSuccess: (info) => {
      announce(`Paper run ${info.config.id} created; it is now the active run.`);
      void refreshAfterChange(qc, [globalKeys.runs(), globalKeys.meta, ['current']]);
    },
  });
}

export function useDeleteRun() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (run: RunId) => unwrap(await api.DELETE('/runs/{run_id}', { params: { path: { run_id: run } } })),
    onSuccess: (_d, run) => {
      announce(`Run ${run} deleted.`);
      void refreshAfterChange(qc, [globalKeys.runs()]);
    },
    onError: (e) => announce(`Delete failed: ${errorText(e)}`),
  });
}

/** Backtests page by page, polled while one is queued or running. */
export function useBacktests() {
  return usePagedList(
    globalKeys.backtests,
    async (offset, limit) => unwrapEnvelope(await api.GET('/backtests', { params: { query: { offset, limit } } })),
    {
      refetchInterval: (items) =>
        items?.some((b) => b.status === 'running' || b.status === 'queued') ? POLL_MS * 2 : false,
    },
  );
}

/**
 * One report. The engine answers `409` until every seed has finished, so while that is the answer the report is
 * asked for again every second (progress comes from the list item, `lib/adapt/backtests.ts`).
 */
export function useBacktest(id: string | null) {
  return useQuery({
    queryKey: globalKeys.backtest(id ?? '-'),
    enabled: !!id,
    queryFn: async () => unwrap(await api.GET('/backtests/{report_id}', { params: { path: { report_id: id ?? '' } } })),
    refetchInterval: (q) => (q.state.data?.status === 'running' || isStillRunning(q.state.error) ? POLL_MS : false),
  });
}

export function useStartBacktest() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateBacktestBody) => unwrap(await api.POST('/backtests', { body })),
    onSuccess: (r) => {
      announce(
        r.sweep_id
          ? `Sweep ${r.sweep_id} started: ${r.report_ids.length} reports, one per grid point.`
          : `Backtest ${r.report_id} started.`,
      );
      void refreshAfterChange(qc, [globalKeys.backtests]);
    },
  });
}

export function useDeleteBacktest() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE('/backtests/{report_id}', { params: { path: { report_id: id } } })),
    onSuccess: (_d, id) => {
      announce(`Backtest ${id} deleted.`);
      void refreshAfterChange(qc, [globalKeys.backtests]);
    },
    onError: (e) => announce(`Delete failed: ${errorText(e)}`),
  });
}

export function useTruth(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'truth', 'report'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/truth/report', { params: { path: { run_id: run } } })),
  });
}
