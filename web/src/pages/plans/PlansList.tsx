/** The plan pipeline table (docs/12 §6.3): one row per plan with its sizing outcome and status. */
import { useMemo } from 'react';
import { codeText, int, price, rMultiple } from '../../lib/format.ts';
import { formatTime } from '../../lib/time.ts';
import type { PlanTrailResponse, SymbolInfo, TradePlan } from '../../lib/types.ts';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { Empty, Missing, StateBadge } from '../../ui/kit.tsx';
import { type Column, DataTable } from '../../ui/table/DataTable.tsx';
import { BOUND_LABEL, BOUND_SHORT, entryShort, entryText, PIPELINE, targetText } from './model.ts';
import { BucketMark } from './parts.tsx';

export interface PlanRow {
  plan: TradePlan;
  ticker: string;
  tick: number | undefined;
  /** undefined while the trail loads. */
  trail: PlanTrailResponse | undefined;
}

const allocOf = (r: PlanRow) => r.trail?.allocation ?? null;

function AllocMissing({ r }: { r: PlanRow }) {
  if (r.plan.status === 'proposed') return <Missing why="Not sized yet: waiting for the next allocation pass" />;
  if (!r.trail) return <Missing why="Loading the allocation" />;
  return <Missing why="No allocation recorded" />;
}

const columns: Column<PlanRow>[] = [
  {
    id: 'time',
    header: 'Time ET',
    sortValue: (r) => r.plan.created,
    cell: (r) => <span className="tabular">{formatTime(r.plan.created, { suffix: false })}</span>,
    className: 'w-[4.5rem]',
  },
  {
    id: 'id',
    header: '#',
    numeric: true,
    sortValue: (r) => r.plan.id,
    filterText: (r) => String(r.plan.id),
    cell: (r) => r.plan.id,
    className: 'hidden w-9 min-[90rem]:table-cell',
  },
  {
    id: 'ticker',
    header: 'Ticker',
    sortValue: (r) => r.ticker,
    filterText: (r) => r.ticker,
    cell: (r) => <span className="mono">{r.ticker}</span>,
    className: 'w-16',
  },
  {
    id: 'strategy',
    header: 'Strategy',
    sortValue: (r) => r.plan.strategy.id,
    filterText: (r) => r.plan.strategy.id,
    cell: (r) => (
      <span className="mono text-meta" title={`${r.plan.strategy.id} v${r.plan.strategy.version}`}>
        {r.plan.strategy.id.replace(/_long$/, '')}
      </span>
    ),
    className: 'w-28',
  },
  {
    id: 'bucket',
    header: 'Bkt',
    sortValue: (r) => r.plan.bucket,
    filterText: (r) => r.plan.bucket,
    cell: (r) => <BucketMark bucket={r.plan.bucket} short />,
    className: 'hidden w-9 min-[90rem]:table-cell',
  },
  {
    id: 'thesis',
    header: 'Thesis',
    sortValue: (r) => r.plan.thesis,
    filterText: (r) => r.plan.thesis,
    cell: (r) => codeText(r.plan.thesis),
    className: 'hidden w-28 2xl:table-cell',
  },
  {
    id: 'entry',
    header: 'Entry',
    cell: (r) => (
      <span className="tabular" title={entryText(r.plan.entry, r.tick)}>
        {entryShort(r.plan.entry, r.tick)}
      </span>
    ),
    className: 'w-24',
  },
  {
    id: 'stop',
    header: 'Stop',
    numeric: true,
    sortValue: (r) => r.plan.stop_px,
    cell: (r) => price(r.plan.stop_px, r.tick),
    className: 'w-16',
  },
  {
    id: 'target',
    header: 'Target',
    numeric: true,
    sortValue: (r) => r.plan.targets[0]?.px,
    cell: (r) => (
      <span title={targetText(r.plan.targets, r.tick)}>
        {price(r.plan.targets[0]?.px, r.tick)}
        {r.plan.targets.length > 1 ? ` +${r.plan.targets.length - 1}` : ''}
      </span>
    ),
    className: 'hidden w-16 min-[90rem]:table-cell',
  },
  {
    id: 'rps',
    header: 'R/sh',
    numeric: true,
    sortValue: (r) => r.plan.r_per_share,
    cell: (r) => price(r.plan.r_per_share, r.tick),
    className: 'hidden w-14 2xl:table-cell',
  },
  {
    id: 'p',
    header: 'P(target)',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.plan.outcome.p_target.p,
    cell: (r) => <ProbCell prob={r.plan.outcome.p_target} label={`P(target) of plan ${r.plan.id}`} />,
    className: 'w-32',
  },
  {
    id: 'edge',
    header: 'E[R] lo',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.plan.outcome.exp_r_net_lo,
    cell: (r) => (
      <span title="Expected net R, conservative (from the lower probability bound)">
        {rMultiple(r.plan.outcome.exp_r_net_lo)}
      </span>
    ),
    className: 'w-16',
  },
  {
    id: 'qty',
    header: 'Qty',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => allocOf(r)?.qty,
    cell: (r) => {
      const a = allocOf(r);
      return a ? int(a.qty) : <AllocMissing r={r} />;
    },
    className: 'w-14',
  },
  {
    id: 'binding',
    header: 'Binding',
    sortValue: (r) => allocOf(r)?.binding,
    filterText: (r) => allocOf(r)?.binding,
    cell: (r) => {
      const a = allocOf(r);
      return a ? <span title={BOUND_LABEL[a.binding]}>{BOUND_SHORT[a.binding]}</span> : <AllocMissing r={r} />;
    },
    className: 'w-20',
  },
  {
    id: 'status',
    header: 'Status',
    sortValue: (r) => PIPELINE.indexOf(r.plan.status),
    filterText: (r) => r.plan.status,
    text: (r) => r.plan.status,
    cell: (r) => <StateBadge state={r.plan.status} />,
    className: 'w-28',
  },
];

export function PlansTable({
  plans,
  symbols,
  trails,
  loading,
  fetching,
  error,
  onRetry,
  selected,
  onSelect,
  onOpen,
  emptyText,
}: {
  plans: readonly TradePlan[] | undefined;
  symbols: Map<number, SymbolInfo>;
  trails: Map<number, PlanTrailResponse | undefined>;
  loading: boolean;
  fetching: boolean;
  error: unknown;
  onRetry: () => void;
  selected: string | null;
  onSelect: (k: string | null) => void;
  onOpen: (k: string) => void;
  emptyText: { title: string; body: string };
}) {
  const rows = useMemo(
    () =>
      plans?.map(
        (plan): PlanRow => ({
          plan,
          ticker: symbols.get(plan.symbol)?.ticker ?? `#${plan.symbol}`,
          tick: symbols.get(plan.symbol)?.tick,
          trail: trails.get(plan.id),
        }),
      ),
    [plans, symbols, trails],
  );
  return (
    <DataTable
      caption="Plans"
      rows={rows}
      columns={columns}
      rowKey={(r) => String(r.plan.id)}
      rowLabel={(r) => `plan ${r.plan.id} ${r.ticker} ${r.plan.status}`}
      selected={selected}
      onSelect={onSelect}
      onOpen={onOpen}
      defaultSort="time:desc"
      filterable
      live
      loading={loading}
      fetching={fetching}
      error={error ?? undefined}
      onRetry={onRetry}
      empty={<Empty title={emptyText.title}>{emptyText.body}</Empty>}
    />
  );
}
