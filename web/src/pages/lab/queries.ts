/**
 * Lab reads and commands (docs/04 §3, §8): runs, per-run summaries, defaults, creating and deleting runs,
 * backtests (polled while running) and truth reports.
 */
import { useMutation, useQueries, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorText, refreshAfterChange, unwrap } from '../../lib/api.ts';
import { globalKeys, runScope } from '../../lib/keys.ts';
import type { BacktestListItem, CreateBacktestBody, CreateRunBody, RunId } from '../../lib/types.ts';
import { announce } from '../../ui/store.ts';

/** Poll interval while a backtest runs (ms). */
export const POLL_MS = 1000;

export function useRuns() {
  return useQuery({
    queryKey: globalKeys.runs(),
    queryFn: async () => unwrap(await api.GET('/runs')),
  });
}

/** One summary per run, for the headline column (the list endpoint carries none). */
export function useRunSummaries(ids: readonly RunId[]) {
  return useQueries({
    queries: ids.map((run) => ({
      queryKey: runScope(run, 'evaluation'),
      queryFn: async () => unwrap(await api.GET('/runs/{run_id}/evaluation', { params: { path: { run_id: run } } })),
      staleTime: 60_000,
    })),
  });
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

export function useBacktests() {
  return useQuery({
    queryKey: globalKeys.backtests,
    queryFn: async () => unwrap(await api.GET('/backtests')),
    refetchInterval: (q) => (q.state.data?.some((b) => b.status === 'running') ? POLL_MS * 2 : false),
  });
}

/** One report, polled every second while it is running. */
export function useBacktest(id: string | null) {
  return useQuery({
    queryKey: globalKeys.backtest(id ?? '-'),
    enabled: !!id,
    queryFn: async () => unwrap(await api.GET('/backtests/{report_id}', { params: { path: { report_id: id ?? '' } } })),
    refetchInterval: (q) => (q.state.data?.status === 'running' ? POLL_MS : false),
  });
}

/** Reports of running backtests, for their progress in the list. */
export function useRunningReports(items: readonly BacktestListItem[]) {
  return useQueries({
    queries: items
      .filter((i) => i.status === 'running')
      .map((i) => ({
        queryKey: globalKeys.backtest(i.report_id),
        queryFn: async () =>
          unwrap(await api.GET('/backtests/{report_id}', { params: { path: { report_id: i.report_id } } })),
        refetchInterval: (q: { state: { data?: { status: string } } }) =>
          q.state.data?.status === 'running' ? POLL_MS : false,
      })),
  });
}

export function useStartBacktest() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateBacktestBody) => unwrap(await api.POST('/backtests', { body })),
    onSuccess: (r) => {
      announce(`Backtest ${r.report_id} started.`);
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
