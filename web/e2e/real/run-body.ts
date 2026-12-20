/**
 * The two paper runs the real-server tests play, both 3 sessions on 200 symbols (the default universe) with seed
 * `ARTHA_E2E_SEED` (set by `make e2e`, default 7):
 *
 * - (a) the default configuration: nothing overridden but the seed, the sessions and the label. With the default
 *   20 burn-in sessions (WP-47) seed 7's three reported sessions have no setup: no real or shadow plan, every
 *   abstention `no_setup`; the run records a burn-in summary (20 sessions, 6 resolved cases).
 * - (b) the `exercise` preset (edge floor −1, fixed-fraction sizing), created through the Lab form with 5 burn-in
 *   sessions, which must give orders, fills, a ledger and at least one trade.
 *
 * 50 symbols give no setups at all on seed 7, in either configuration (measured in WP-40, see
 * docs/plan/contract-changes.md), so both runs use the default 200.
 */
import type { CreateRunBody } from '../../src/lib/types.ts';

export const SESSIONS = 3;
export const UNIVERSE = 200;
export const SEED = Number(process.env.ARTHA_E2E_SEED) || 7;

export function defaultRunBody(seed = SEED): CreateRunBody {
  return {
    mode: 'paper',
    seed,
    sessions: SESSIONS,
    label: 'e2e: default configuration, 3 sessions',
    market: { universe_size: UNIVERSE },
  };
}
