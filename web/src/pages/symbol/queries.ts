/**
 * Queries for one symbol, shared by Symbol and Desk: detail, bars, indicators, features, inference and its history,
 * catalysts, halts, the policy's bucket windows, plans for the symbol, fills, trades and truth. Keys come from
 * `runScope`, so the live layer's ids channels invalidate plans, fills and trades.
 */
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, unwrap, useRunId } from '../../lib/api.ts';
import { runScope } from '../../lib/keys.ts';
import type { Timeframe, TradingDay } from '../../lib/types.ts';

const path = (run: string, ticker: string) => ({ path: { run_id: run, ticker } });

export function useSymbolDetail(ticker: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'symbol', ticker),
    enabled: !!ticker,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/symbols/{ticker}', { params: path(run, ticker) })),
  });
}

export function useBars(ticker: string, tf: Timeframe) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'bars', ticker, tf),
    enabled: !!ticker,
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/symbols/{ticker}/bars', {
          params: { ...path(run, ticker), query: { tf, limit: tf === '1d' ? 250 : 1000 } },
        }),
      ),
  });
}

/** Indicators aligned to the bars; `version` (e.g. the scan time) refreshes the overlays without moving the bars. */
export function useIndicators(ticker: string, tf: Timeframe, version?: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'indicators', ticker, tf, version ?? ''),
    enabled: !!ticker,
    placeholderData: (prev) => prev,
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/symbols/{ticker}/indicators', {
          params: { ...path(run, ticker), query: { tf, set: 'vwap,ema,rsi,volume,rv_pace' } },
        }),
      ),
  });
}

export function useFeatures(ticker: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'features', ticker),
    enabled: !!ticker,
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/symbols/{ticker}/features', { params: path(run, ticker) })),
  });
}

export function useInference(ticker: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'inference', ticker),
    enabled: !!ticker,
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/symbols/{ticker}/inference', { params: path(run, ticker) })),
  });
}

export function useInferenceHistory(ticker: string, from?: string, to?: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'inference-history', ticker, from ?? '', to ?? ''),
    enabled: !!ticker,
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/symbols/{ticker}/inference/history', {
          params: { ...path(run, ticker), query: { from, to } },
        }),
      ),
  });
}

export function useCatalysts(ticker: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'catalysts', ticker),
    enabled: !!ticker,
    queryFn: async () =>
      unwrap(await api.GET('/runs/{run_id}/symbols/{ticker}/catalysts', { params: path(run, ticker) })),
  });
}

export function useHalts() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'halts'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/halts', { params: { path: { run_id: run } } })),
  });
}

/** Plans of one symbol (`?symbol=`). */
export function useSymbolPlans(ticker: string) {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'plans', { symbol: ticker }),
    enabled: !!ticker,
    queryFn: async () =>
      unwrap(
        await api.GET('/runs/{run_id}/plans', {
          params: { path: { run_id: run }, query: { symbol: ticker, limit: 500 } },
        }),
      ),
  });
}

/** Fills of one symbol (`?symbol=`), newest first, one page of 500. */
export function useFills(ticker: string) {
  const run = useRunId();
  const query = { symbol: ticker, limit: 500 };
  return useQuery({
    queryKey: runScope(run, 'fills', query),
    enabled: !!ticker,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/fills', { params: { path: { run_id: run }, query } })),
  });
}

/** Closed trades of one symbol (`?symbol=`), newest first, one page of 500. */
export function useSymbolTrades(ticker: string) {
  const run = useRunId();
  const query = { symbol: ticker, limit: 500 };
  return useQuery({
    queryKey: runScope(run, 'trades', query),
    enabled: !!ticker,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/trades', { params: { path: { run_id: run }, query } })),
  });
}

/** Hidden labels for one symbol-day; `reveal` asks the server to reveal a day the clock has not passed. */
export function useTruth(ticker: string, day: TradingDay | null, reveal: boolean) {
  const run = useRunId();
  const qc = useQueryClient();
  return useQuery({
    queryKey: runScope(run, 'truth', ticker, day ?? '', reveal),
    enabled: !!ticker && !!day,
    retry: false,
    queryFn: async () => {
      const data = unwrap(
        await api.GET('/runs/{run_id}/truth/symbols/{ticker}', {
          params: { ...path(run, ticker), query: { day: day ?? undefined, reveal: reveal ? 'true' : undefined } },
        }),
      );
      // A reveal marks the run (stored); the run badge and the evaluation notice read the mark from the run.
      if (reveal) void qc.invalidateQueries({ queryKey: runScope(run, 'run') });
      return data;
    },
  });
}
