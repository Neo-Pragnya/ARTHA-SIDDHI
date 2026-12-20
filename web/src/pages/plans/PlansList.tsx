/**
 * The plan pipeline table (docs/12 §6.3): one row per plan with its sizing outcome and status. Quantity and binding
 * bound come from the list item; a shadow plan's row is marked, names its shadow reason in the Binding column and its
 * resolution beside the status (it has no size and no gate decision).
 */
import { useMemo } from 'react';
import { codeText, int, price, rMultiple } from '../../lib/format.ts';
import { shadowResultText } from '../../lib/plan.ts';
import { formatTime } from '../../lib/time.ts';
import type { AbstainCode, PlanItem, PlanTrailResponse, SymbolInfo } from '../../lib/types.ts';
import { BucketMark } from '../../ui/BucketMark.tsx';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { Empty, Missing, StateBadge } from '../../ui/kit.tsx';
import { type Column, DataTable, type DataTableProps } from '../../ui/table/DataTable.tsx';
import {
  ABSTAIN_MEANING,
  BOUND_LABEL,
  BOUND_SHORT,
  entryShort,
  entryText,
  isShadow,
  PIPELINE,
  targetText,
} from './model.ts';

export interface PlanRow {
  plan: PlanItem;
  tick: number | undefined;
  shadow: boolean;
  /** Shadow plans only: the trail with the resolution; undefined while it loads (and for real plans). */
  trail: PlanTrailResponse | undefined;
}

/** Short shadow reasons for the Binding cell (the full code and its meaning are in the title and the trail). */
const SHADOW_REASON_SHORT: Partial<Record<AbstainCode, string>> = {
  costs_exceed_edge: 'costs > edge',
  negative_edge: 'edge < floor',
};

function AllocMissing({ r }: { r: PlanRow }) {
  if (r.shadow) return <Missing why="Shadow plan: tracked for calibration, never sized" />;
  if (r.plan.status === 'proposed') return <Missing why="Not sized yet: waiting for the next allocation pass" />;
  return <Missing why="Not reached by allocation" />;
}

/** The columns; the Status column is wide only when shadow rows (badge plus resolution) are in the list. */
function planColumns(withShadow: boolean): Column<PlanRow>[] {
  return [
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
      className: 'hidden w-12 min-[90rem]:table-cell',
    },
    {
      id: 'ticker',
      header: 'Ticker',
      sortValue: (r) => r.plan.ticker,
      filterText: (r) => r.plan.ticker,
      cell: (r) => <span className="mono">{r.plan.ticker}</span>,
      className: 'w-16',
    },
    {
      id: 'strategy',
      header: 'Strategy',
      sortValue: (r) => r.plan.strategy.id,
      filterText: (r) => r.plan.strategy.id,
      cell: (r) => (
        <span className="text-meta" title={`${r.plan.strategy.id} v${r.plan.strategy.version}`}>
          {r.plan.strategy.id}
        </span>
      ),
      className: 'w-32',
    },
    {
      id: 'bucket',
      header: 'Bkt',
      sortValue: (r) => r.plan.bucket,
      filterText: (r) => r.plan.bucket,
      cell: (r) => <BucketMark bucket={r.plan.bucket} short />,
      className: 'hidden w-12 min-[90rem]:table-cell',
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
      className: 'w-28',
    },
    {
      id: 'stop',
      header: 'Stop',
      numeric: true,
      sortValue: (r) => r.plan.stop_px,
      cell: (r) => price(r.plan.stop_px, r.tick),
      className: withShadow ? 'hidden w-20 2xl:table-cell' : 'w-20',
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
      className: 'hidden w-20 2xl:table-cell',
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
      className: 'w-28',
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
      className: 'w-20',
    },
    {
      id: 'qty',
      header: 'Qty',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.plan.qty ?? undefined,
      cell: (r) => (r.plan.qty !== null ? int(r.plan.qty) : <AllocMissing r={r} />),
      className: 'w-14',
    },
    {
      id: 'binding',
      header: 'Binding',
      sortValue: (r) => r.plan.binding ?? r.plan.shadow_reason ?? undefined,
      filterText: (r) => r.plan.binding ?? r.plan.shadow_reason ?? undefined,
      cell: (r) => {
        const b = r.plan.binding;
        if (b) return <span title={BOUND_LABEL[b]}>{BOUND_SHORT[b]}</span>;
        const why = r.plan.shadow_reason;
        if (why)
          return (
            <span className="text-warn" title={`Shadow because ${codeText(why)}: ${ABSTAIN_MEANING[why]}`}>
              {SHADOW_REASON_SHORT[why] ?? codeText(why)}
            </span>
          );
        return <AllocMissing r={r} />;
      },
      className: 'w-28',
    },
    {
      id: 'status',
      header: 'Status',
      sortValue: (r) => PIPELINE.indexOf(r.plan.status),
      filterText: (r) => (r.shadow ? `shadow ${r.plan.status}` : r.plan.status),
      text: (r) => `${r.plan.status}${r.trail?.resolution?.outcome ?? ''}`,
      cell: (r) =>
        r.shadow ? (
          <span className="inline-flex items-center gap-1" data-testid="shadow-status">
            <StateBadge state={r.plan.status} />
            <span className="text-meta" title="How the shadow tracker resolved it (one share, no market impact)">
              {r.plan.status === 'superseded' ? 'not resolved' : r.trail ? shadowResultText(r.trail.resolution) : '…'}
            </span>
          </span>
        ) : (
          <StateBadge state={r.plan.status} />
        ),
      className: withShadow ? 'w-48' : 'w-32',
    },
  ];
}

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
  paging,
}: {
  paging?: DataTableProps<unknown>['paging'];
  plans: readonly PlanItem[] | undefined;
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
          tick: symbols.get(plan.symbol)?.tick,
          shadow: isShadow(plan),
          trail: trails.get(plan.id),
        }),
      ),
    [plans, symbols, trails],
  );
  const withShadow = useMemo(() => rows?.some((r) => r.shadow) ?? false, [rows]);
  const columns = useMemo(() => planColumns(withShadow), [withShadow]);
  return (
    <DataTable
      caption="Plans"
      rows={rows}
      columns={columns}
      rowKey={(r) => String(r.plan.id)}
      rowLabel={(r) => `${r.shadow ? 'shadow ' : ''}plan ${r.plan.id} ${r.plan.ticker} ${r.plan.status}`}
      rowClassName={(r) => (r.shadow ? 'as-row-shadow' : undefined)}
      selected={selected}
      onSelect={onSelect}
      onOpen={onOpen}
      defaultSort="time:desc"
      filterable
      live
      paging={paging}
      loading={loading}
      fetching={fetching}
      error={error ?? undefined}
      onRetry={onRetry}
      empty={<Empty title={emptyText.title}>{emptyText.body}</Empty>}
    />
  );
}
