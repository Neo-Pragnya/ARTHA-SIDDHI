/**
 * The case routes as the screens read them (docs/04 §8a). The generated document types an expectation's matchers and
 * a result's `expected` as `Record<string, never>` (serde's flattened map has no schema), so the two responses are
 * read here as records of unknown values; nothing else changes. Waits for: a schema for flattened maps.
 */
import type { CaseDetail, CaseDetailWire, CaseRunResult, CaseRunResultWire } from '../types.ts';

/** `GET /cases/{id}` with its matchers as records. */
export function adaptCaseDetail(w: CaseDetailWire): CaseDetail {
  return w as unknown as CaseDetail;
}

/** `POST /cases/{id}/run` with `expected` as a record. */
export function adaptCaseRun(w: CaseRunResultWire): CaseRunResult {
  return w as unknown as CaseRunResult;
}

/**
 * The case a run belongs to, from its label: the server labels a case's runs `case: <id>` and `case: <id> (control)`;
 * a preset may put its own word in front (`exercise: case: fill.stop_gap`). Null for any other run.
 */
export function caseOfLabel(label: string | null | undefined): { id: string; control: boolean } | null {
  const m = /(?:^|\s)case: ([a-z0-9_]+\.[a-z0-9_]+)( \(control\))?$/.exec(label ?? '');
  return m ? { id: m[1]!, control: !!m[2] } : null;
}

/** The first symbol a run's market scripts name (a case run's scripted symbol), or null. */
export function scriptedSymbolOf(scripts: readonly unknown[] | null | undefined): number | null {
  for (const s of scripts ?? []) {
    const sym = (s as { symbol?: unknown } | null)?.symbol;
    if (typeof sym === 'number') return sym;
  }
  return null;
}
