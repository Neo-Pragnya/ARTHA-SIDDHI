/**
 * Portfolio screen queries and the close command (docs/04 §7). The snapshot comes live from the `portfolio`
 * channel (`usePortfolio` in the shell); positions and the ledger refresh on the `orders` and `trades` channels.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorText, refreshAfterChange, unwrap, useRunId } from '../../lib/api.ts';
import { runScope } from '../../lib/keys.ts';
import { announce } from '../../ui/store.ts';
import { LIST_LIMIT } from '../plans/queries.ts';

export function usePositions() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'positions'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/positions', { params: { path: { run_id: run } } })),
  });
}

export function useLedger() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'ledger', { limit: LIST_LIMIT }),
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/ledger', { params: { path: { run_id: run }, query: { limit: LIST_LIMIT } } }),
      ),
  });
}

/** Close a position at market through the gate; the fill arrives by event. */
export function useClosePosition() {
  const run = useRunId();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (ticker: string) =>
      unwrap(
        await api.POST('/runs/{run_id}/positions/{ticker}/close', {
          params: { path: { run_id: run, ticker } },
          body: {},
        }),
      ),
    onSuccess: (_d, ticker) => {
      announce(`Close requested for ${ticker}; it applies at the next step.`);
      void refreshAfterChange(qc, [
        runScope(run, 'positions'),
        runScope(run, 'portfolio'),
        runScope(run, 'ledger'),
        runScope(run, 'orders'),
      ]);
    },
    onError: (e, ticker) => announce(`Could not close ${ticker}: ${errorText(e)}`),
  });
}
