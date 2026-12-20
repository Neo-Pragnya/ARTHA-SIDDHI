/**
 * Queries and commands the shell needs: run info, clock (REST fallback before the `clock` channel speaks), portfolio
 * (same), symbols for the command menu, clock commands and the kill switch.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ApiError, api, errorText, refreshAfterChange, unwrap, useRunId } from '../../lib/api.ts';
import { CURRENT, globalKeys, runScope } from '../../lib/keys.ts';
import { useChannels, useLive } from '../../lib/live.ts';
import type { ClockCommand, ClockState, ClockTick, PortfolioSnapshot } from '../../lib/types.ts';
import { announce } from '../store.ts';

export function useRunInfo() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'run'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}', { params: { path: { run_id: run } } })),
  });
}

/** `GET /meta`: build facts, the active run, and the server's notice (two sentences for an exercise run). */
export function useMeta() {
  return useQuery({
    queryKey: globalKeys.meta,
    queryFn: async () => unwrap(await api.GET('/meta')),
  });
}

/** True when the console is on the active run and the engine has none (`GET /runs/current` answers 404). */
export function useNoActiveRun(): boolean {
  const run = useRunId();
  const info = useRunInfo();
  return run === CURRENT && info.error instanceof ApiError && info.error.status === 404;
}

/** True when viewing a stored run (`?run=`): the console is read-only. */
export function useReadOnly(): boolean {
  return useRunId() !== CURRENT;
}

/** Clock: live channel when subscribed and speaking, else the REST value. */
export function useClock(): { clock: (ClockTick & Partial<ClockState>) | undefined; error: unknown } {
  const run = useRunId();
  const live = run === CURRENT;
  useChannels(live ? ['clock'] : []);
  const tick = useLive<ClockTick>('clock');
  const q = useQuery({
    queryKey: runScope(run, 'clock'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/clock', { params: { path: { run_id: run } } })),
  });
  return { clock: live && tick ? { ...q.data, ...tick } : q.data, error: q.error };
}

export function usePortfolio(): { portfolio: PortfolioSnapshot | undefined; error: unknown } {
  const run = useRunId();
  const live = run === CURRENT;
  useChannels(live ? ['portfolio'] : []);
  const snap = useLive<PortfolioSnapshot>('portfolio');
  const q = useQuery({
    queryKey: runScope(run, 'portfolio'),
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/portfolio', { params: { path: { run_id: run } } })),
  });
  return { portfolio: live && snap ? snap : q.data, error: q.error };
}

export function useSymbols() {
  const run = useRunId();
  return useQuery({
    queryKey: runScope(run, 'symbols'),
    staleTime: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/symbols', { params: { path: { run_id: run } } })),
  });
}

const CLOCK_WORDS: Record<ClockCommand['action'], string> = {
  play: 'Clock playing',
  pause: 'Clock paused',
  step: 'Stepped',
  stop: 'Run stopped',
};

export function useClockCommand() {
  const run = useRunId();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: ClockCommand) =>
      unwrap(await api.POST('/runs/{run_id}/clock', { params: { path: { run_id: run } }, body })),
    onSuccess: (_d, body) => {
      announce(
        body.speed && body.action !== 'step'
          ? `${CLOCK_WORDS[body.action]} at ${body.speed}×`
          : CLOCK_WORDS[body.action],
      );
      void refreshAfterChange(qc, [runScope(run, 'clock')]);
    },
    onError: (e) => announce(`Clock command failed: ${errorText(e)}`),
  });
}

export function useKillSwitch() {
  const run = useRunId();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: { engage: boolean; reason: string }) =>
      unwrap(await api.POST('/runs/{run_id}/kill-switch', { params: { path: { run_id: run } }, body })),
    onSuccess: (_d, body) => {
      announce(
        body.engage ? 'Kill switch engaged: new entries stop and positions are closed.' : 'Kill switch re-armed.',
      );
      void refreshAfterChange(qc, [runScope(run, 'portfolio')]);
    },
  });
}
