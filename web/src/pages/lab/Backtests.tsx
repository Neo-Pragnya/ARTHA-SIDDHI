/**
 * Backtests (docs/12 §6.7, docs/11 §8): start a multi-seed backtest, watch its progress (polled), open a report
 * (`?report=`). Held-out seeds (1001–1100) are allowed but warned about.
 */
import { type FormEvent, useState } from 'react';
import { useSearchParams } from 'react-router';
import { int, moneySigned } from '../../lib/format.ts';
import { formatDateTime } from '../../lib/time.ts';
import type { BacktestListItem, BacktestReport } from '../../lib/types.ts';
import { Badge, Button, Card, Empty, ErrorBox, Field, StateBadge } from '../../ui/kit.tsx';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';
import { type BacktestDraft, progressOf, validateBacktest } from './model.ts';
import { useBacktests, useRunningReports, useStartBacktest } from './queries.ts';

/** A progress bar with its words (the words carry the meaning). */
export function ProgressBar({ fraction, text }: { fraction: number; text: string }) {
  const w = 96;
  return (
    <span className="inline-flex items-center gap-2">
      <svg width={w} height={8} viewBox={`0 0 ${w} 8`} aria-hidden="true" className="flex-none">
        <rect x={0} y={0} width={w} height={8} rx={2} className="fill-inset stroke-control" strokeWidth={1} />
        <rect x={0} y={0} width={Math.round(fraction * w)} height={8} rx={2} className="fill-accent" />
      </svg>
      <span className="text-meta tabular">{text}</span>
    </span>
  );
}

function StartForm({ onStarted }: { onStarted: (id: string) => void }) {
  const [d, setD] = useState<BacktestDraft>({ from: '1', count: '20', sessions: '20', label: '' });
  const [submitted, setSubmitted] = useState(false);
  const start = useStartBacktest();
  const v = validateBacktest(d);
  const errors = submitted ? v.errors : {};
  const set = (k: keyof BacktestDraft) => (e: { target: { value: string } }) =>
    setD((x) => ({ ...x, [k]: e.target.value }));
  const submit = (e: FormEvent) => {
    e.preventDefault();
    setSubmitted(true);
    if (v.body) start.mutate(v.body, { onSuccess: (r) => onStarted(r.report_id) });
  };
  return (
    <form onSubmit={submit} noValidate aria-label="Start a backtest" className="flex min-w-0 flex-col gap-2">
      <div className="flex flex-wrap items-end gap-3">
        <Field label="First seed" error={errors.from}>
          <input inputMode="numeric" value={d.from} onChange={set('from')} className="w-28" />
        </Field>
        <Field label="Seeds" error={errors.count} hint="1–100">
          <input inputMode="numeric" value={d.count} onChange={set('count')} className="w-24" />
        </Field>
        <Field label="Sessions per seed" error={errors.sessions}>
          <input inputMode="numeric" value={d.sessions} onChange={set('sessions')} className="w-28" />
        </Field>
        <Field label="Label" hint="Optional; trials are counted per label family">
          <input value={d.label} onChange={set('label')} className="w-64" />
        </Field>
        <div className="pb-5">
          <Button type="submit" variant="primary" busy={start.isPending} busyLabel="Starting…">
            Start backtest
          </Button>
        </div>
      </div>
      {v.warning && (
        <p className="m-0 flex items-center gap-2 text-meta" role="note">
          <Badge tone="warn">
            <span aria-hidden="true">⚠</span> held-out seeds
          </Badge>
          {v.warning}
        </p>
      )}
      {start.error && <ErrorBox title="Could not start the backtest." error={start.error} />}
    </form>
  );
}

export function BacktestsTab() {
  const [sp, setSp] = useSearchParams();
  const list = useBacktests();
  const items = list.data ?? [];
  const running = useRunningReports(items);
  const reports = new Map<string, BacktestReport>();
  for (const q of running) if (q.data) reports.set(q.data.report_id, q.data);
  const [sel, setSel] = useUrlSelection('bt');
  const open = (id: string) => {
    const next = new URLSearchParams(sp);
    next.set('report', id);
    setSp(next);
  };
  const columns: Column<BacktestListItem>[] = [
    {
      id: 'id',
      header: 'Report',
      sortValue: (b) => b.report_id,
      filterText: (b) => `${b.report_id} ${b.label ?? ''}`,
      cell: (b) => <span className="mono">{b.report_id}</span>,
      className: 'w-44',
    },
    {
      id: 'label',
      header: 'Label',
      sortValue: (b) => b.label ?? '',
      cell: (b) => b.label ?? <span className="text-muted">—</span>,
    },
    {
      id: 'status',
      header: 'Status',
      sortValue: (b) => b.status,
      cell: (b) => <StateBadge state={b.status} />,
      className: 'w-32',
    },
    {
      id: 'progress',
      header: 'Progress',
      cell: (b) => {
        const p = progressOf(b, reports.get(b.report_id));
        return <ProgressBar fraction={p.fraction} text={p.text} />;
      },
      className: 'w-60',
    },
    {
      id: 'net',
      header: 'Median net',
      numeric: true,
      sortValue: (b) => b.net_median,
      cell: (b) =>
        b.net_median === null ? (
          <span className="text-muted">—</span>
        ) : (
          <span className="tabular">{moneySigned(b.net_median)}</span>
        ),
      className: 'w-28',
    },
    {
      id: 'created',
      header: 'Created',
      sortValue: (b) => b.created_wall,
      cell: (b) => <span className="tabular">{formatDateTime(b.created_wall)}</span>,
      className: 'w-36',
    },
  ];
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Card title="Start a backtest">
        <StartForm
          onStarted={(id) => {
            setSel(id);
          }}
        />
      </Card>
      <div className="flex flex-wrap items-center gap-2">
        <Button disabled={!sel} onClick={() => sel && open(sel)}>
          Open report{sel ? ` ${sel}` : ''}
        </Button>
        <span className="text-meta text-muted">j/k select · Enter opens · running backtests refresh every second</span>
      </div>
      <DataTable
        caption="Backtests"
        rows={items}
        columns={columns}
        rowKey={(b) => b.report_id}
        rowLabel={(b) => b.report_id}
        selected={sel}
        onSelect={setSel}
        onOpen={open}
        param="b-"
        defaultSort="created:desc"
        filterable
        loading={list.isLoading}
        error={list.error}
        onRetry={() => void list.refetch()}
        empty={
          <Empty title="No backtests yet.">Start one above: several seeds give an honest spread of results.</Empty>
        }
      />
      <p className="m-0 text-meta text-muted">{int(items.length)} reports · every result is on the synthetic market</p>
    </div>
  );
}
