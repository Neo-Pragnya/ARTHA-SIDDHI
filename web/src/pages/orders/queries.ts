/**
 * Orders screen queries and the cancel command (docs/04 §7). The `orders` channel refreshes `orders`, `order` and
 * `fills` (lib/live-core.ts INVALIDATIONS).
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorText, refreshAfterChange, unwrap, useRunId } from '../../lib/api.ts';
import { runScope } from '../../lib/keys.ts';
import { announce } from '../../ui/store.ts';
import { LIST_LIMIT } from '../plans/queries.ts';

export function useOrders() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'orders', { limit: LIST_LIMIT }),
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/orders', { params: { path: { run_id: run }, query: { limit: LIST_LIMIT } } }),
      ),
  });
}

/** One order with its fills. */
export function useOrder(id: number | null) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'order', id ?? 0),
    enabled: id !== null,
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/orders/{order_id}', { params: { path: { run_id: run, order_id: id ?? 0 } } }),
      ),
  });
}

/** Cancel a working order; the result arrives on the `orders` channel. */
export function useCancelOrder() {
  const run = useRunId();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: number) =>
      unwrap(
        await api.POST('/runs/{run_id}/orders/{order_id}/cancel', {
          params: { path: { run_id: run, order_id: id } },
          body: {},
        }),
      ),
    onSuccess: (_d, id) => {
      announce(`Cancel requested for order ${id}; it applies at the next step.`);
      void refreshAfterChange(qc, [runScope(run, 'orders'), runScope(run, 'order', id)]);
    },
    onError: (e, id) => announce(`Could not cancel order ${id}: ${errorText(e)}`),
  });
}
