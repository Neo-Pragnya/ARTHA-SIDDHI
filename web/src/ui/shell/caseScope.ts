/**
 * The case a run in view belongs to (docs/12 §4, WP-46 §6): its id from the run's label (`case: <id>`) and the ticker
 * of its scripted symbol, so the global bar can carry `CASE · <id>` and the rail can open Plans, Orders and Portfolio
 * filtered to that symbol.
 */
import { caseOfLabel, scriptedSymbolOf } from '../../lib/adapt/cases.ts';
import { useRunInfo, useSymbols } from './queries.ts';

export interface CaseScope {
  id: string;
  control: boolean;
  ticker: string | null;
}

export function useCaseScope(): CaseScope | null {
  const info = useRunInfo();
  const kase = caseOfLabel(info.data?.config.label);
  const symbols = useSymbols();
  if (!kase || !info.data) return null;
  const sym = scriptedSymbolOf(info.data.config.market.scripts);
  const ticker = sym === null ? null : (symbols.data?.find((s) => s.id === sym)?.ticker ?? null);
  return { ...kase, ticker };
}

/** The filter a screen opens with inside a case run: the case's ticker in the screen's table filters. */
export function caseFilter(screen: string, ticker: string | null): Record<string, string> {
  if (!ticker) return {};
  switch (screen) {
    case 'desk':
      return { sel: ticker };
    case 'plans':
      return { day: 'all', q: ticker };
    case 'orders':
      return { q: ticker };
    case 'portfolio':
      return { pq: ticker, lq: ticker };
    default:
      return {};
  }
}
