/**
 * Desk queries: the latest scan (REST, then newer scans from the `screener` channel), the market regime (REST, then
 * the `regime` channel), one symbol's live features and inference (`symbol:TICKER`), recent risk decisions and the
 * manual order command.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, refreshAfterChange, unwrap, useRunId } from '../../lib/api.ts';
import { CURRENT, runScope } from '../../lib/keys.ts';
import { useChannels, useLive } from '../../lib/live.ts';
import type {
  CommandAck,
  FeatureSet,
  InferenceResult,
  ManualOrderBody,
  MarketRegime,
  ScreenerSnapshot,
  SymbolLive,
} from '../../lib/types.ts';
import { newestByAsOf } from '../symbol/model.ts';

const selFeatures = (v: SymbolLive | undefined) => v?.features ?? null;
const selInference = (v: SymbolLive | undefined) => v?.inference ?? null;

/** The scan to show: the REST answer, replaced by a strictly newer pushed scan. */
export function useScreener() {
  const run = useRunId();
  const live = run === CURRENT;
  useChannels(live ? ['screener', 'quotes', 'plans', 'orders', 'decisions'] : []);
  const pushed = useLive<ScreenerSnapshot>('screener');
  const q = useQuery({
    queryKey: runScope(run, 'screener'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/screener', { params: { path: { run_id: run } } })),
  });
  const snapshot = live ? newestByAsOf(q.data, pushed) : (q.data ?? null);
  return { snapshot, query: q };
}

export function useRegime() {
  const run = useRunId();
  const live = run === CURRENT;
  useChannels(live ? ['regime'] : []);
  const pushed = useLive<MarketRegime>('regime');
  const q = useQuery({
    queryKey: runScope(run, 'regime'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/regime', { params: { path: { run_id: run } } })),
  });
  return { regime: live ? newestByAsOf(q.data, pushed) : (q.data ?? null), query: q };
}

/** Features and inference of one symbol: REST, then newer values from `symbol:TICKER`. */
export function useSymbolState(ticker: string | null) {
  const run = useRunId();
  const live = run === CURRENT && !!ticker;
  const t = ticker ?? '';
  useChannels(live ? [`symbol:${t}`] : []);
  const lf = useLive<SymbolLive, FeatureSet | null>(`symbol:${t}`, selFeatures);
  const li = useLive<SymbolLive, InferenceResult | null>(`symbol:${t}`, selInference);
  const params = { params: { path: { run_id: run, ticker: t } } };
  const f = useQuery({
    queryKey: runScope(run, 'features', t),
    enabled: !!ticker,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/symbols/{ticker}/features', params)),
  });
  const i = useQuery({
    queryKey: runScope(run, 'inference', t),
    enabled: !!ticker,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/symbols/{ticker}/inference', params)),
  });
  return {
    features: live ? newestByAsOf(f.data, lf) : (f.data ?? null),
    inference: live ? newestByAsOf(i.data, li) : (i.data ?? null),
    featuresQuery: f,
    inferenceQuery: i,
  };
}

/** The newest risk decisions (the `decisions` channel invalidates this key). */
export function useDecisions() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'decisions', { limit: 100 }),
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/decisions', { params: { path: { run_id: run }, query: { limit: 100 } } })),
  });
}

/** Sends a manual paper order through the gate; the decision arrives later on the `decisions` channel. */
export function usePlaceOrder() {
  const run = useRunId();
  const qc = useQueryClient();
  return useMutation({
    // The cast works around `api.ts` typing the data of POSTs that take a body as `never` (reported to WP-01).
    mutationFn: async (body: ManualOrderBody): Promise<CommandAck> =>
      unwrap(
        await api.POST('/runs/{run_id}/orders', { params: { path: { run_id: run } }, body }),
      ) as unknown as CommandAck,
    onSuccess: () => {
      void refreshAfterChange(qc, [runScope(run, 'decisions'), runScope(run, 'orders')]);
    },
  });
}
