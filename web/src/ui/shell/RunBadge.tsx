/**
 * Environment badge and run id (docs/12 §4): `SYNTHETIC · PAPER` or `SYNTHETIC · BACKTEST` from the run's own mode.
 * A stored run in view (`?run=`) makes the console read-only; the badge is then tinted, whatever the mode.
 */
import { Badge } from '../kit.tsx';
import { useReadOnly, useRunInfo } from './queries.ts';

export function RunBadge() {
  const readOnly = useReadOnly();
  const info = useRunInfo();
  const id = info.data?.config.id;
  const mode = info.data?.config.mode ?? (readOnly ? 'backtest' : 'paper');
  return (
    <div className="flex min-w-0 items-center gap-2">
      <Badge tone={readOnly ? 'warn' : 'accent'} title="Every figure is from a synthetic market">
        SYNTHETIC · {mode === 'backtest' ? 'BACKTEST' : 'PAPER'}
      </Badge>
      <span className="mono truncate text-meta text-muted" title={id ?? 'No run'} data-testid="run-id">
        {id ? `${id.slice(0, 8)}…` : info.isError ? 'no run' : '—'}
      </span>
    </div>
  );
}
