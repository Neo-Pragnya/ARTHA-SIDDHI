/**
 * Strategy registry (docs/12 §6.8, docs/04 §6): id, version, enabled switch, parameters and counts. A switch sends a
 * recorded command; the row shows "applying" until the registry reads back the new state. Read-only for stored runs.
 */
import { int } from '../../lib/format.ts';
import type { StrategyInfo } from '../../lib/types.ts';
import { Empty, ErrorBox, Skeleton } from '../../ui/kit.tsx';
import { paramRows } from './model.ts';
import { useStrategies, useToggleStrategy } from './queries.ts';

function Switch({
  on,
  label,
  disabled,
  busy,
  onChange,
}: {
  on: boolean;
  label: string;
  disabled: boolean;
  busy: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      aria-busy={busy || undefined}
      disabled={disabled}
      onClick={() => !busy && onChange(!on)}
      className={`as-btn inline-flex min-w-24 items-center gap-2 ${on ? 'border-ok bg-ok-bg text-ok' : 'border-control bg-surface text-muted'}`}
      data-variant="secondary"
    >
      <span aria-hidden="true">{on ? '● ON' : '○ OFF'}</span>
      {busy && <span className="text-meta">applying…</span>}
    </button>
  );
}

export function StrategiesPanel({ run, readOnly }: { run: string; readOnly: boolean }) {
  const q = useStrategies(run);
  const toggle = useToggleStrategy(run);
  if (q.error) return <ErrorBox error={q.error} onRetry={() => void q.refetch()} />;
  if (!q.data) return <Skeleton rows={6} />;
  if (q.data.length === 0) return <Empty title="No strategies registered." />;
  const pending = toggle.isPending ? toggle.variables?.id : null;
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <p className="m-0 text-meta text-muted">
        {readOnly
          ? 'Viewing a stored run: switches are read-only.'
          : 'Switching a strategy is a command: it is recorded and applies at the next step.'}
      </p>
      {toggle.error && <ErrorBox title="The switch was not applied." error={toggle.error} />}
      <table className="as-table">
        <caption className="sr-only">Strategies</caption>
        <thead>
          <tr>
            <th scope="col">Strategy</th>
            <th scope="col" className="text-right">
              Version
            </th>
            <th scope="col">Enabled</th>
            <th scope="col">Parameters</th>
            <th scope="col" className="text-right">
              Plans
            </th>
            <th scope="col" className="text-right">
              Abstentions
            </th>
            <th scope="col" className="text-right">
              Trades
            </th>
          </tr>
        </thead>
        <tbody>
          {q.data.map((s: StrategyInfo) => (
            <tr key={s.id}>
              <th scope="row" className="mono font-normal text-text max-w-none">
                {s.id}
              </th>
              <td className="num max-w-none">v{int(s.version)}</td>
              <td className="max-w-none">
                <Switch
                  on={s.enabled}
                  label={`${s.id} enabled`}
                  disabled={readOnly}
                  busy={pending === s.id}
                  onChange={(enabled) => toggle.mutate({ id: s.id, enabled })}
                />
              </td>
              <td className="max-w-none whitespace-normal">
                <span className="mono text-meta">
                  {paramRows(s.parameters).map((p) => (
                    <span key={p.key} className="mr-3 inline-block">
                      {p.key}=<span className="text-text">{p.value}</span>
                    </span>
                  ))}
                </span>
              </td>
              <td className="num max-w-none">{int(s.counts.plans)}</td>
              <td className="num max-w-none">{int(s.counts.abstentions)}</td>
              <td className="num max-w-none">{int(s.counts.trades)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
