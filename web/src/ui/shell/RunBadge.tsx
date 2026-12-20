/**
 * Environment badge and run id (docs/12 §4): `SYNTHETIC · PAPER` or `SYNTHETIC · BACKTEST` from the run's own mode,
 * and an `EXERCISE` badge beside it for as long as the run in view is an exercise run (`strategies.min_edge_r < 0`).
 * A stored run in view (`?run=`) makes the console read-only; the badge is then tinted, whatever the mode.
 * A null-market run (`market.drift_scale == 0`) carries a `NULL` mark.
 * A run started from a case (label `case: <id>`) carries a `CASE · <id>` mark that opens the case in Lab › Examples.
 * A run whose hidden labels were revealed early (`truth_revealed`, stored with the run) carries a `TRUTH` mark.
 */

import { Link } from 'react-router';
import { EXERCISE_NOTICE, isExercise, isNullMarket, NULL_MARKET_NOTICE } from '../../lib/notice.ts';
import { Badge } from '../kit.tsx';
import { useCaseScope } from './caseScope.ts';
import { useReadOnly, useRunInfo } from './queries.ts';

/** What the `TRUTH` mark means. */
export const TRUTH_REVEALED_NOTE =
  'Hidden labels of this run were revealed before the clock passed their day (truth_revealed); its results were watched with knowledge inference did not have.';

export function RunBadge() {
  const readOnly = useReadOnly();
  const info = useRunInfo();
  const id = info.data?.config.id;
  const mode = info.data?.config.mode ?? (readOnly ? 'backtest' : 'paper');
  const exercise = isExercise(info.data?.config);
  const nullMarket = isNullMarket(info.data?.config);
  const kase = useCaseScope();
  return (
    <div className="flex min-w-0 items-center gap-2">
      <Badge tone={readOnly ? 'warn' : 'accent'} title="Every figure is from a synthetic market">
        SYNTHETIC · {mode === 'backtest' ? 'BACKTEST' : 'PAPER'}
      </Badge>
      {exercise && (
        <span data-testid="exercise-badge" title={EXERCISE_NOTICE}>
          <Badge tone="danger">
            <span aria-hidden="true">⚙</span> EXERCISE
          </Badge>
          <span className="sr-only">: {EXERCISE_NOTICE}</span>
        </span>
      )}
      {nullMarket && (
        <span data-testid="null-market-badge" title={NULL_MARKET_NOTICE}>
          <Badge tone="warn">
            <span aria-hidden="true">∅</span> NULL
          </Badge>
          <span className="sr-only">: {NULL_MARKET_NOTICE}</span>
        </span>
      )}
      {info.data?.truth_revealed && (
        <span data-testid="truth-revealed-badge" title={TRUTH_REVEALED_NOTE}>
          <Badge tone="warn">
            <span aria-hidden="true">!</span> TRUTH
          </Badge>
          <span className="sr-only">: {TRUTH_REVEALED_NOTE}</span>
        </span>
      )}
      {kase && (
        <Link
          to={`/lab?tab=examples&case=${encodeURIComponent(kase.id)}`}
          data-testid="case-badge"
          className="no-underline"
          title={`This run is case ${kase.id}${kase.control ? ' (its control run)' : ''}${kase.ticker ? `, scripted on ${kase.ticker}` : ''}; open the case in Lab › Examples`}
        >
          <Badge tone="accent">
            CASE · {kase.id}
            {kase.control ? ' (control)' : ''}
          </Badge>
        </Link>
      )}
      <span className="mono truncate text-meta text-muted" title={id ?? 'No run'} data-testid="run-id">
        {id ? `${id.slice(0, 8)}…` : info.isError ? 'no run' : '—'}
      </span>
    </div>
  );
}
