/**
 * Query keys. Every key starts with the run id it reads (`?run=run_…` on the page URL, else `current`), so viewing a
 * stored run never mixes its cache with the active paper run's. The second element names the resource; the live
 * layer's invalidation table (`lib/live.ts: INVALIDATIONS`) matches on it.
 */
import type { RunId } from './types.ts';

export const CURRENT = 'current';

/** The run a page URL points at: `?run=run_…`, or `current` for the active paper run. */
export function runFromSearch(search: string): RunId {
  const run = new URLSearchParams(search).get('run');
  return run && /^run_[a-z0-9]+$/i.test(run) ? run : CURRENT;
}

/** Resource names (the second element of every run-scoped key). */
export type Resource =
  | 'run'
  | 'clock'
  | 'symbols'
  | 'symbol'
  | 'bars'
  | 'indicators'
  | 'features'
  | 'catalysts'
  | 'halts'
  | 'screener'
  | 'screener-history'
  | 'regime'
  | 'regime-history'
  | 'inference'
  | 'inference-history'
  | 'plans'
  | 'plan'
  | 'abstentions'
  | 'decisions'
  | 'policy'
  | 'strategies'
  | 'portfolio'
  | 'portfolio-history'
  | 'positions'
  | 'ledger'
  | 'orders'
  | 'order'
  | 'fills'
  | 'trades'
  | 'evaluation'
  | 'evaluation-groups'
  | 'calibration'
  | 'truth';

export type RunKey = readonly [RunId, Resource, ...unknown[]];

/** A run-scoped query key: `runScope(run, 'plans', { status })` → `[run, 'plans', { status }]`. */
export function runScope(run: RunId, resource: Resource, ...rest: unknown[]): RunKey {
  return [run, resource, ...rest] as const;
}

/** Keys that are not run-scoped. */
export const globalKeys = {
  health: ['global', 'health'] as const,
  meta: ['global', 'meta'] as const,
  runs: (filters?: Record<string, string>) => ['global', 'runs', filters ?? {}] as const,
  defaults: ['global', 'defaults'] as const,
  backtests: ['global', 'backtests'] as const,
  backtest: (id: string) => ['global', 'backtest', id] as const,
};
