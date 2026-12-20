/**
 * The notices every result carries (docs/11 §6, docs/04 §2): the synthetic-market sentence and, for an exercise run,
 * a second sentence. The server is the source: `GET /meta` returns `notice` (both sentences when the active run is an
 * exercise run) and a backtest report carries its own `notice`. For a stored run the console builds the same text
 * from these copies of the engine's constants (artha-core `eval::SYNTHETIC_NOTICE` and `EXERCISE_NOTICE`); the
 * real-server end-to-end test checks the copies against `/meta`.
 */
import type { RunConfig } from './types.ts';

export const SYNTHETIC_NOTICE =
  'Results on a synthetic market are statements about the code and the generator, not about any real market. Nothing here is financial advice.';

export const EXERCISE_NOTICE =
  'Exercise run: the edge floor is negative and sizing is fixed-fraction, so this run tests the machinery (orders, fills, the ledger, settlement). Its results say nothing about any strategy.';

/** An exercise run: the strategies' edge floor is negative (the `exercise` preset sets −1 R). */
export function isExercise(config: Pick<RunConfig, 'strategies'> | null | undefined): boolean {
  return !!config && config.strategies.min_edge_r < 0;
}

/** The notice of a run's results, as the engine words it. */
export function resultNotice(exercise: boolean): string {
  return exercise ? `${SYNTHETIC_NOTICE} ${EXERCISE_NOTICE}` : SYNTHETIC_NOTICE;
}

/** Splits a server notice into its synthetic sentence and the exercise sentence (null when there is none). */
export function splitNotice(notice: string): { synthetic: string; exercise: string | null } {
  const i = notice.indexOf('Exercise run:');
  if (i < 0) return { synthetic: notice.trim(), exercise: null };
  return { synthetic: notice.slice(0, i).trim(), exercise: notice.slice(i).trim() };
}
