/**
 * Runs (docs/12 §6.7): every run with mode, seed, label, status, sessions, config hash and headline result. j/k and
 * Enter open a run (the active run opens the Desk, a stored run opens Evaluation read-only); tick two to compare;
 * delete asks first. Selection (`sel`), compare picks (`cmp`), mode filter (`mode`) live in the URL.
 */

import { useMemo, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { errorText } from '../../lib/api.ts';
import { int } from '../../lib/format.ts';
import { isExercise } from '../../lib/notice.ts';
import { pagingOf } from '../../lib/paged.ts';
import { formatDateTime } from '../../lib/time.ts';
import type { RunListItem } from '../../lib/types.ts';
import { FilterBar } from '../../ui/filters.tsx';
import { Badge, Button, Dialog, Empty, StateBadge, useTab } from '../../ui/kit.tsx';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';
import { headline, parseCompare, toggleCompare } from './model.ts';
import { NewRunForm } from './NewRunForm.tsx';
import { useDeleteRun, useRunInfoOf, useRuns } from './queries.ts';

const MODES = [
  { id: 'all', label: 'All' },
  { id: 'paper', label: 'Paper' },
  { id: 'backtest', label: 'Backtest seeds' },
];

export function RunsTab() {
  const [sp, setSp] = useSearchParams();
  const navigate = useNavigate();
  const runs = useRuns();
  const active = useRunInfoOf('current');
  const activeId = active.data?.config.id ?? null;
  const mode = useTab(MODES, 'mode');
  const [sel, setSel] = useUrlSelection('sel');
  const cmp = parseCompare(sp.get('cmp'));
  const [confirm, setConfirm] = useState<string | null>(null);
  const del = useDeleteRun();
  const formOpen = sp.get('new') === '1';

  const rows = useMemo(
    () => (runs.data ?? []).filter((r) => mode === 'all' || r.config.mode === mode),
    [runs.data, mode],
  );
  const modeCounts = useMemo(() => {
    const all = runs.data ?? [];
    const out: Record<string, number | undefined> = runs.data ? { all: all.length, paper: 0, backtest: 0 } : {};
    for (const r of all) out[r.config.mode] = (out[r.config.mode] ?? 0) + 1;
    return out;
  }, [runs.data]);

  const setParam = (k: string, v: string | null) => {
    const next = new URLSearchParams(sp);
    if (v) next.set(k, v);
    else next.delete(k);
    setSp(next, { replace: true });
  };
  const open = (id: string) => navigate(id === activeId ? '/' : `/evaluation?run=${encodeURIComponent(id)}`);
  const selected = rows.find((r) => r.config.id === sel) ?? null;
  const canDelete = !!selected && selected.config.id !== activeId && selected.status !== 'running';

  const columns: Column<RunListItem>[] = [
    {
      id: 'cmp',
      header: 'Compare',
      cell: (r) => (
        <input
          type="checkbox"
          aria-label={`Compare ${r.config.id}`}
          checked={cmp.includes(r.config.id)}
          onChange={() => setParam('cmp', toggleCompare(cmp, r.config.id).join(',') || null)}
          onClick={(e) => e.stopPropagation()}
        />
      ),
      className: 'w-20',
    },
    {
      id: 'id',
      header: 'Run',
      sortValue: (r) => r.config.id,
      filterText: (r) => `${r.config.id} ${r.config.label ?? ''}`,
      cell: (r) => (
        <span className="mono">
          {r.config.id}
          {r.config.id === activeId && <span className="text-meta text-accent"> · active</span>}
        </span>
      ),
      className: 'w-56',
    },
    { id: 'mode', header: 'Mode', sortValue: (r) => r.config.mode, cell: (r) => r.config.mode, className: 'w-20' },
    {
      id: 'seed',
      header: 'Seed',
      numeric: true,
      sortValue: (r) => r.config.seed,
      cell: (r) => int(r.config.seed),
      className: 'w-16',
    },
    {
      id: 'label',
      header: 'Label',
      sortValue: (r) => r.config.label ?? '',
      cell: (r) => (
        <span className="inline-flex min-w-0 items-center gap-1">
          {isExercise(r.config) && (
            <Badge tone="danger" title="Exercise run: edge floor below zero; results say nothing about a strategy">
              EXERCISE
            </Badge>
          )}
          {r.config.label ? (
            <span className="truncate" title={r.config.label}>
              {r.config.label}
            </span>
          ) : (
            <span className="text-muted">—</span>
          )}
        </span>
      ),
    },
    {
      id: 'status',
      header: 'Status',
      sortValue: (r) => r.status,
      cell: (r) => <StateBadge state={r.status} />,
      className: 'w-32',
    },
    {
      id: 'sessions',
      header: 'Sessions',
      numeric: true,
      sortValue: (r) => r.config.sessions,
      cell: (r) => `${int(r.sessions_done)} / ${int(r.config.sessions)}`,
      className: 'w-24',
    },
    {
      id: 'hash',
      header: 'Config hash',
      sortValue: (r) => r.config.config_hash,
      cell: (r) => (
        <span className="mono" title={r.config.config_hash}>
          {r.config.config_hash.slice(0, 8)}
        </span>
      ),
      className: 'w-28',
    },
    {
      id: 'created',
      header: 'Created',
      sortValue: (r) => r.created_wall,
      cell: (r) => <span className="tabular">{formatDateTime(r.created_wall)}</span>,
      className: 'w-36',
    },
    {
      id: 'result',
      header: 'Net · trades',
      numeric: true,
      sortValue: (r) => r.net_pnl ?? undefined,
      cell: (r) => <span className="tabular">{headline(r)}</span>,
      className: 'w-40',
    },
  ];

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="primary" onClick={() => setParam('new', formOpen ? null : '1')} pressed={formOpen}>
          New paper run
        </Button>
        <Button disabled={!selected} onClick={() => selected && open(selected.config.id)}>
          Open{selected ? ` ${selected.config.id}` : ''}
        </Button>
        <Button
          disabled={cmp.length !== 2}
          onClick={() => setParam('compare', cmp.join(','))}
          title={cmp.length === 2 ? undefined : 'Tick two runs to compare'}
        >
          Compare {cmp.length}/2
        </Button>
        <Button variant="secondary" disabled={!canDelete} onClick={() => selected && setConfirm(selected.config.id)}>
          Delete…
        </Button>
        <span className="text-meta text-muted">j/k select · Enter opens · tick two to compare</span>
      </div>
      {del.error && (
        <p className="m-0 text-danger" role="alert">
          Delete failed: {errorText(del.error)}
        </p>
      )}
      {formOpen && <NewRunForm onCancel={() => setParam('new', null)} />}
      <FilterBar
        param="mode"
        label="Filter runs by mode"
        options={MODES.map((m) => ({ id: m.id, label: m.label, count: modeCounts[m.id] }))}
      />
      <DataTable
        paging={pagingOf(runs)}
        caption="Runs"
        rows={rows}
        columns={columns}
        rowKey={(r) => r.config.id}
        rowLabel={(r) => r.config.id}
        selected={sel}
        onSelect={setSel}
        onOpen={open}
        param="r-"
        defaultSort="created:desc"
        filterable
        loading={runs.isLoading}
        fetching={runs.isFetching}
        error={runs.error}
        onRetry={() => void runs.refetch()}
        empty={
          <Empty title="No runs yet." action={<Button onClick={() => setParam('new', '1')}>New paper run</Button>}>
            Start a paper run here, or a backtest in the Backtests tab.
          </Empty>
        }
      />
      <Dialog
        open={confirm !== null}
        onClose={() => setConfirm(null)}
        title="Delete this run?"
        actions={
          <>
            <Button onClick={() => setConfirm(null)}>Cancel</Button>
            <Button
              variant="danger"
              busy={del.isPending}
              onClick={() =>
                confirm &&
                del.mutate(confirm, {
                  onSettled: () => {
                    setConfirm(null);
                    setSel(null);
                  },
                })
              }
            >
              Delete run
            </Button>
          </>
        }
      >
        <p className="m-0">
          <span className="mono">{confirm}</span> and its stored events will be removed. This cannot be undone.
        </p>
      </Dialog>
      <p className="m-0 text-meta text-muted">
        {int(runs.total ?? rows.length)} run{(runs.total ?? rows.length) === 1 ? '' : 's'} · headline results are on the
        synthetic market
      </p>
    </div>
  );
}
