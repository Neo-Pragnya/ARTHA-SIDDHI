/**
 * Settings reads and the one command (docs/04 §6): the run's policy and strategy registry, the defaults to diff
 * against, and enabling/disabling a strategy (a recorded command, applied at the next step).
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorText, refreshAfterChange, unwrap } from '../../lib/api.ts';
import { runScope } from '../../lib/keys.ts';
import { formatTime } from '../../lib/time.ts';
import type { RunId } from '../../lib/types.ts';
import { announce } from '../../ui/store.ts';

const path = (run: RunId) => ({ params: { path: { run_id: run } } });

export function usePolicy(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'policy'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/policy', path(run))),
  });
}

export function useStrategies(run: RunId) {
  return useQuery({
    queryKey: runScope(run, 'strategies'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/strategies', path(run))),
  });
}

export function useToggleStrategy(run: RunId) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (v: { id: string; enabled: boolean }) =>
      unwrap(
        await api.POST('/runs/{run_id}/strategies/{strategy_id}', {
          params: { path: { run_id: run, strategy_id: v.id } },
          body: { enabled: v.enabled },
        }),
      ),
    onSuccess: (ack, v) => {
      announce(`${v.id} ${v.enabled ? 'enabled' : 'disabled'}; applies after ${formatTime(ack.applies_after)}.`);
      void refreshAfterChange(qc, [runScope(run, 'strategies')]);
    },
    onError: (e, v) => announce(`Could not change ${v.id}: ${errorText(e)}`),
  });
}
