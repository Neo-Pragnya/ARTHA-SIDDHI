/**
 * The paper run the real-server tests play: 3 sessions, 50 symbols, every non-benchmark symbol (ids 1–49) forced to
 * a trend-up day on each session, and `min_edge_r = -2`, so that with today's uncalibrated defaults the engine
 * proposes plans on every scan and funds and closes trades on day 3. The same body as the workbench smoke harness
 * (`body-trending3.json`); `ARTHA_E2E_SEED` (set by `make e2e`, default 7) picks the seed.
 */
import type { CreateRunBody, Script } from '../../src/lib/types.ts';

export const SESSIONS = 3;

export function runBody(seed = Number(process.env.ARTHA_E2E_SEED) || 7): CreateRunBody {
  const scripts: Script[] = [];
  for (let symbol = 1; symbol <= 49; symbol++)
    for (let day = 0; day < SESSIONS; day++)
      scripts.push({ type: 'force', symbol, day_offset: day, episode: null, day_type: 'trend_up' });
  return {
    mode: 'paper',
    seed,
    sessions: SESSIONS,
    label: 'exercise: e2e, forced trend-up days, 3 sessions',
    market: { universe_size: 50, scripts },
    strategies: { min_edge_r: -2 },
  };
}
