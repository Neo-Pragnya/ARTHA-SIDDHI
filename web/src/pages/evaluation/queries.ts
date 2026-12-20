/**
 * Evaluation reads (docs/04 §8): summary, groups, calibration, trades and the equity series of one run. Keys are
 * run-scoped; the `trades` ids channel invalidates `trades`, `evaluation*` and `calibration` (live-core INVALIDATIONS).
 */
import { useQuery } from '@tanstack/react-query';
import { api, unwrap } from '../../lib/api.ts';
import { CURRENT, runScope } from '../../lib/keys.ts';
import { useChannels } from '../../lib/live.ts';
import type { EvaluationGroupBy, RunId } from '../../lib/types.ts';

const path = (run: RunId) => ({ params: { path: { run_id: run } } });

/** Keeps the active run's evaluation fresh: closed trades push ids on the `trades` channel. */
export function useEvaluationLive(run: RunId): void {
  useChannels(run === CURRENT ? ['trades'] : []);
}

export function useEvalSummary(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'evaluation'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/evaluation', path(run))),
  });
}

export function useGroups(run: RunId, by: EvaluationGroupBy) {
  return useQuery({
    queryKey: runScope(run, 'evaluation-groups', by),
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/evaluation/groups', { params: { path: { run_id: run }, query: { by } } })),
    placeholderData: (prev) => prev,
  });
}

export function useCalibration(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'calibration'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/evaluation/calibration', path(run))),
  });
}

export function useEquity(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'portfolio-history', { every: '5m' }),
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/portfolio/history', {
          params: { path: { run_id: run }, query: { every: '5m' } },
        }),
      ),
  });
}

/** The daily equity series (`every=day`: one point per session close), for the daily results. */
export function useSessionEquity(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'portfolio-history', { every: 'day' }),
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/portfolio/history', {
          params: { path: { run_id: run }, query: { every: 'day' } },
        }),
      ),
  });
}

export function useRun(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'run'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}', path(run))),
  });
}
