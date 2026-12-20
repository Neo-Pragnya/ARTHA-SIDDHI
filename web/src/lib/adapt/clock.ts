/**
 * Clock and run status (docs/04 §3). Clock commands on a run that is not live answer `409`; the transport controls
 * use this to disable themselves instead of failing on click.
 */
import type { RunStatus } from '../types.ts';

/** Statuses in which the run still accepts clock commands. */
const LIVE: readonly RunStatus[] = ['created', 'running', 'paused'];

/** True while a paper run can still be played, paused, stepped or stopped. */
export const acceptsClock = (status: RunStatus | null | undefined): boolean =>
  status === undefined || status === null || LIVE.includes(status);

/** A short sentence for a run that no longer steps, or null while it is live. */
export function endedText(status: RunStatus | null | undefined): string | null {
  switch (status) {
    case 'completed':
      return 'Run completed: the clock has stopped.';
    case 'interrupted':
      return 'Run stopped: the clock has stopped.';
    case 'halted':
      return 'Run halted by an invariant failure.';
    case 'failed':
      return 'Run failed.';
    default:
      return null;
  }
}
