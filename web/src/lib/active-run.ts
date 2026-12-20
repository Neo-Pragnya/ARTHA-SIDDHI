/**
 * Whether the engine has an active run, so the console does not ask `/runs/current/…` when it knows the answer is
 * `404` (docs/12 §5a). Without a run every run-scoped read on a screen would fail one by one and the browser would log
 * each `404`; with this gate the first read waits for one `GET /meta` and, when `active_run` is `null`, every
 * `/runs/current/…` read is answered locally with the same `404` body the engine sends (`not_found`, "there is no
 * active paper run"),
 * so screens behave exactly as before. No contract change: `/meta` already says whether a run is active.
 *
 * The "no run" answer is trusted for `NO_RUN_TTL_MS`; after that the next run-scoped read asks `/meta` again (one
 * request however many reads wait). Creating a run (`POST /runs`, `POST /cases/{id}/run` with `paused`) or any real
 * success of a `/runs/current/…` read marks the run active at once.
 */

/** How long a "no active run" answer from `/meta` is trusted (ms). */
export const NO_RUN_TTL_MS = 3000;

type State = { none: boolean; at: number } | null;

let state: State = null;

/** What the gate knows: `unknown` (ask `/meta`), `none` (answer locally) or `active` (send the request). */
export function knowledge(now: number): 'unknown' | 'none' | 'active' {
  if (state === null) return 'unknown';
  if (!state.none) return 'active';
  return now - state.at > NO_RUN_TTL_MS ? 'unknown' : 'none';
}

/** Records `/meta`'s `active_run` (null: no active run). */
export function noteMeta(activeRun: unknown, now: number): void {
  state = { none: activeRun === null || activeRun === undefined, at: now };
}

/** A run was created or a current-run read succeeded. */
export function noteActive(now: number): void {
  state = { none: false, at: now };
}

/** A current-run read was answered `404` by the engine. */
export function noteNone(now: number): void {
  state = { none: true, at: now };
}

/** Forget (tests, and the fixture reset). */
export function resetActiveRun(): void {
  state = null;
}

/** True for a read of the active run: `/api/v1/runs/current` and everything under it. */
export function isCurrentRunRead(method: string, url: string, base: string): boolean {
  if (method !== 'GET') return false;
  const p = `${base}/runs/current`;
  return url === p || url.startsWith(`${p}/`) || url.startsWith(`${p}?`);
}

/** True for a request that makes a run active (`POST /runs`, `POST /cases/{id}/run`). */
export function startsRun(method: string, url: string, base: string): boolean {
  if (method !== 'POST') return false;
  const path = url.split('?')[0] ?? '';
  return path === `${base}/runs` || /\/cases\/[^/]+\/run$/.test(path);
}

/** The body the engine sends for a missing active run, used for the local answer. */
export const NO_RUN_BODY = {
  error: { code: 'not_found' as const, message: 'there is no active paper run', request_id: '', details: null },
};
