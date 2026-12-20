/**
 * The case routes (docs/04 §8a): the case list (paged, `meta.total`), one case, running it (stored runs and the
 * expectation table), and Step through (started paused as the active paper run, then stepped to the decisive moment).
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adaptCaseDetail, adaptCaseRun } from '../../../lib/adapt/cases.ts';
import { api, refreshAfterChange, unwrap, unwrapEnvelope } from '../../../lib/api.ts';
import { globalKeys, runScope } from '../../../lib/keys.ts';
import { usePagedList } from '../../../lib/paged.ts';
import type { ClockState, ClockStep, RunId, SymbolInfo } from '../../../lib/types.ts';
import { announce } from '../../../ui/store.ts';
import { type Moment, nextStep } from './model.ts';

export const caseKeys = {
  list: ['global', 'cases'] as const,
  one: (id: string) => ['global', 'case', id] as const,
};

/** Every case, page by page (the library has 160; one page of 500 holds them, `meta.total` counts them). */
export function useCases() {
  return usePagedList(caseKeys.list, async (offset, limit) =>
    unwrapEnvelope(await api.GET('/cases', { params: { query: { offset, limit } } })),
  );
}

export function useCase(id: string | null) {
  return useQuery({
    queryKey: caseKeys.one(id ?? '-'),
    enabled: !!id,
    queryFn: async () =>
      adaptCaseDetail(unwrap(await api.GET('/cases/{case_id}', { params: { path: { case_id: id ?? '' } } }))),
  });
}

/** Runs a case to the end as stored runs and returns the expectation table (`POST /cases/{id}/run`). */
export function useRunCase() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      adaptCaseRun(
        unwrap(await api.POST('/cases/{case_id}/run', { params: { path: { case_id: id } }, body: { paused: false } })),
      ),
    onSuccess: (r) => {
      const res = r.result;
      announce(
        res
          ? `Case ${r.case_id} ${res.passed ? 'passed' : 'failed'}: ${res.expectations.filter((e) => e.passed).length} of ${res.expectations.length} expectations met.`
          : `Case ${r.case_id} ran.`,
      );
      void refreshAfterChange(qc, [caseKeys.list, caseKeys.one(r.case_id), globalKeys.runs()]);
    },
    onError: (e, id) => announce(`Case ${id} could not run: ${e instanceof Error ? e.message : String(e)}`),
  });
}

/** The symbols of a run, for turning the case's symbol number into a ticker. */
export function useRunSymbols(run: RunId | null) {
  return useQuery({
    queryKey: runScope(run ?? '-', 'symbols'),
    enabled: !!run,
    staleTime: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET('/runs/{run_id}/symbols', { params: { path: { run_id: run ?? '' } } })),
  });
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function clock(): Promise<ClockState> {
  return unwrap(await api.GET('/runs/{run_id}/clock', { params: { path: { run_id: 'current' } } }));
}

/** Sends one step and waits (up to ~2 s) until the clock has moved, since commands apply after they are accepted. */
async function stepOnce(step: ClockStep, before: ClockState): Promise<ClockState> {
  unwrap(
    await api.POST('/runs/{run_id}/clock', { params: { path: { run_id: 'current' } }, body: { action: 'step', step } }),
  );
  for (let i = 0; i < 40; i++) {
    const c = await clock();
    if (c.now !== before.now || c.status !== before.status || c.sessions_done !== before.sessions_done) return c;
    await sleep(50);
  }
  return clock();
}

/** At most this many steps (a full session is 78 scans); a guard, never reached by a case of one or two sessions. */
export const MAX_STEPS = 400;

export interface StepThroughResult {
  caseId: string;
  runId: RunId;
  ticker: string | null;
  steps: number;
  reached: boolean;
}

/**
 * Step through: starts the case paused as the active paper run (`409` while another paper run is live, `422` for a
 * unit case), steps the clock to just after the decisive moment when there is one (else to the first open), and
 * resolves the case's symbol to its ticker.
 */
export function useStepThrough() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, moment }: { id: string; moment: Moment | null }): Promise<StepThroughResult> => {
      const r = adaptCaseRun(
        unwrap(await api.POST('/cases/{case_id}/run', { params: { path: { case_id: id } }, body: { paused: true } })),
      );
      const target = moment ?? { dayOffset: 0, minute: -1 };
      let c = await clock();
      let steps = 0;
      for (; steps < MAX_STEPS; steps++) {
        const s = nextStep(c, target);
        if (s === null) break;
        c = await stepOnce(s, c);
      }
      const symbols: SymbolInfo[] = unwrap(
        await api.GET('/runs/{run_id}/symbols', { params: { path: { run_id: 'current' } } }),
      );
      const sym = moment?.symbol ?? null;
      const ticker = sym === null ? null : (symbols.find((x) => x.id === sym)?.ticker ?? null);
      return { caseId: id, runId: r.run_id ?? 'current', ticker, steps, reached: nextStep(c, target) === null };
    },
    onSuccess: (r) => {
      announce(`Case ${r.caseId} is the active paper run, paused${r.ticker ? ` on ${r.ticker}` : ''}.`);
      // Every run-scoped read of the active run changes: drop them all.
      void qc.invalidateQueries({ queryKey: ['current'] });
      void refreshAfterChange(qc, [globalKeys.meta, globalKeys.runs(), caseKeys.list]);
    },
  });
}
