/**
 * A sweep's result (WP-46 §5, docs/04 §8a): one row per grid point with the swept values, trades, median net return,
 * expectancy, Sharpe, the deflated Sharpe and the trial count it was deflated by, each linked to its report. Polled
 * while a point is still running (`409`, or `404` until the engine has written the sweep). `?sweep=` in the URL.
 */
import { useEffect } from 'react';
import { useSearchParams } from 'react-router';
import { Button, Card, ErrorBox, Skeleton } from '../../../ui/kit.tsx';
import { ResultNotice } from '../../../ui/ResultNotice.tsx';
import { type Column, DataTable } from '../../../ui/table/DataTable.tsx';
import { anyRunning } from '../model.ts';
import { useBacktests } from '../queries.ts';
import { type SweepRowView, sweepRows, trialsNote } from './model.ts';
import { sweepPending, useSweep } from './queries.ts';

export function SweepView({ id }: { id: string }) {
  const [sp, setSp] = useSearchParams();
  const running = anyRunning(useBacktests().data);
  const q = useSweep(id, running);
  // When the last running backtest finishes, ask for the sweep once more (it may have answered 404 until then).
  const { refetch } = q;
  useEffect(() => {
    if (!running) void refetch();
  }, [running, refetch]);
  const go = (k: string, v: string | null) => {
    const next = new URLSearchParams(sp);
    next.delete('sweep');
    if (v) next.set(k, v);
    setSp(next);
  };
  const header = (
    <div className="flex flex-wrap items-center gap-2">
      <Button onClick={() => go('sweep', null)}>← All backtests</Button>
      <h2 className="m-0 text-section font-semibold">
        Sweep <span className="mono">{id}</span>
        {q.data?.label ? ` · ${q.data.label}` : ''}
      </h2>
    </div>
  );
  if (sweepPending(q.error, running))
    return (
      <div className="flex flex-col gap-3">
        {header}
        <Card title="Running">
          <p className="m-0 text-row" data-testid="sweep-running">
            Some grid points are still running; the table appears when every point has finished (each point's progress
            is in the backtest list).
          </p>
        </Card>
      </div>
    );
  if (q.error)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <ErrorBox error={q.error} onRetry={() => void q.refetch()} />
      </div>
    );
  if (!q.data)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <Skeleton rows={6} />
      </div>
    );
  const s = q.data;
  const rows = sweepRows(s);
  const columns: Column<SweepRowView>[] = [
    ...s.keys.map(
      (k): Column<SweepRowView> => ({
        id: `k:${k}`,
        header: k,
        sortValue: (r) => r.values[k] ?? '',
        cell: (r) => <span className="mono">{r.values[k] ?? '—'}</span>,
      }),
    ),
    { id: 'trades', header: 'Trades', numeric: true, sortValue: (r) => r.raw.trades, cell: (r) => r.trades },
    { id: 'net', header: 'Median net return', numeric: true, sortValue: (r) => r.raw.net, cell: (r) => r.net },
    {
      id: 'exp',
      header: 'Expectancy',
      numeric: true,
      sortValue: (r) => r.raw.expectancy,
      cell: (r) => <span className={r.raw.expectancy === null ? 'text-muted' : ''}>{r.expectancy}</span>,
    },
    { id: 'sharpe', header: 'Sharpe', numeric: true, sortValue: (r) => r.raw.sharpe, cell: (r) => r.sharpe },
    { id: 'dsr', header: 'Deflated Sharpe', numeric: true, sortValue: (r) => r.raw.dsr, cell: (r) => r.dsr },
    { id: 'trials', header: 'Trials', numeric: true, sortValue: (r) => Number(r.trials), cell: (r) => r.trials },
    {
      id: 'report',
      header: 'Report',
      cell: (r) => (
        <Button
          variant="ghost"
          onClick={() => go('report', r.reportId)}
          aria-label={`Open report ${r.reportId}`}
          title={r.reportId}
        >
          Open
        </Button>
      ),
    },
  ];
  return (
    <div className="flex min-w-0 flex-col gap-3" data-testid="sweep-view">
      {header}
      <ResultNotice notice={s.notice} />
      <p className="m-0 text-meta text-muted" data-testid="sweep-trials">
        {trialsNote(s)}
      </p>
      <DataTable
        caption={`Sweep ${id}: one row per grid point`}
        param="sw-"
        rows={rows}
        columns={columns}
        rowKey={(r) => r.reportId}
        rowLabel={(r) => r.reportId}
        defaultSort="dsr:desc"
      />
      <p className="m-0 text-meta text-muted">
        A deflated Sharpe near 1 says the best Sharpe is unlikely to be luck given the trials; "—" means the Sharpe was
        undefined (too few trades). Results are on the synthetic market.
      </p>
    </div>
  );
}
