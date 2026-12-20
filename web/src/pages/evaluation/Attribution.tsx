/**
 * Attribution table (docs/12 §6.6): `GroupStats` by strategy, bucket, regime, thesis or exit reason, with the `all`
 * row as the total. Ratios below 30 trades in a group read "n<30". The grouping is a tab kept in the URL.
 */
import { int } from '../../lib/format.ts';
import type { GroupStats } from '../../lib/types.ts';
import { Empty, Tabs } from '../../ui/kit.tsx';
import { type Column, DataTable } from '../../ui/table/DataTable.tsx';
import { type Gated, GROUP_BYS, groupCells, groupLabel, MIN_TRADES, splitGroups } from './model.ts';

/** A gated ratio cell: the value, or a muted "n<30" with the reason for assistive technology and on hover. */
export function GateCell({ g }: { g: Gated }) {
  if (g.state === 'ok') return <>{g.text}</>;
  return (
    <span className="text-muted" title={g.why ?? undefined}>
      {g.state === 'small' ? `n<${MIN_TRADES}` : '—'}
      <span className="sr-only"> ({g.why})</span>
    </span>
  );
}

const COLUMNS: Column<GroupStats>[] = [
  {
    id: 'key',
    header: 'Group',
    sortValue: (g) => g.key,
    filterText: (g) => groupLabel(g.key),
    cell: (g) => <span className="mono">{groupLabel(g.key)}</span>,
    className: 'w-48',
  },
  {
    id: 'trades',
    header: 'Trades',
    numeric: true,
    firstDir: 'desc',
    sortValue: (g) => g.trades,
    cell: (g) => int(g.trades),
  },
  {
    id: 'net',
    header: 'Net',
    numeric: true,
    firstDir: 'desc',
    sortValue: (g) => g.net,
    cell: (g) => <span className={g.net > 0 ? 'text-up' : g.net < 0 ? 'text-down' : ''}>{groupCells(g).net}</span>,
    className: 'w-24',
  },
  {
    id: 'win',
    header: 'Win rate',
    numeric: true,
    firstDir: 'desc',
    sortValue: (g) => (g.trades >= MIN_TRADES ? g.win_rate : null),
    cell: (g) => <GateCell g={groupCells(g).winRate} />,
  },
  {
    id: 'exp',
    header: 'Expectancy',
    numeric: true,
    firstDir: 'desc',
    sortValue: (g) => (g.trades >= MIN_TRADES ? g.expectancy_r : null),
    cell: (g) => <GateCell g={groupCells(g).expectancy} />,
  },
  {
    id: 'ci',
    header: '5–95% interval',
    numeric: true,
    cell: (g) => groupCells(g).ci ?? <span className="text-muted">—</span>,
    className: 'hidden w-44 xl:table-cell',
  },
  {
    id: 'pf',
    header: 'Profit factor',
    numeric: true,
    firstDir: 'desc',
    sortValue: (g) => (g.trades >= MIN_TRADES ? g.profit_factor : null),
    cell: (g) => <GateCell g={groupCells(g).profitFactor} />,
  },
  {
    id: 'avgw',
    header: 'Avg win',
    numeric: true,
    sortValue: (g) => g.avg_win_r,
    cell: (g) => groupCells(g).avgWin,
    className: 'w-20',
  },
  {
    id: 'avgl',
    header: 'Avg loss',
    numeric: true,
    sortValue: (g) => g.avg_loss_r,
    cell: (g) => groupCells(g).avgLoss,
    className: 'w-20',
  },
  {
    id: 'tail',
    header: 'Tail 5%',
    numeric: true,
    sortValue: (g) => g.tail_r,
    cell: (g) => groupCells(g).tail,
    className: 'w-20',
  },
  {
    id: 'target',
    header: 'Target rate',
    numeric: true,
    sortValue: (g) => (g.trades >= MIN_TRADES ? g.target_rate : null),
    cell: (g) => <GateCell g={groupCells(g).targetRate} />,
  },
  {
    id: 'meanp',
    header: 'Mean P(target)',
    numeric: true,
    sortValue: (g) => g.mean_p_target,
    cell: (g) => groupCells(g).meanP,
  },
  {
    id: 'hold',
    header: 'Median hold',
    numeric: true,
    sortValue: (g) => g.median_hold_min,
    cell: (g) => groupCells(g).hold,
  },
  {
    id: 'slip',
    header: 'Slip in / out',
    numeric: true,
    cell: (g) => groupCells(g).slip,
    className: 'hidden w-40 xl:table-cell',
  },
];

export function Attribution({
  rows,
  loading,
  fetching,
  error,
  onRetry,
  byParam = 'by',
  bys,
  caption = 'Attribution',
  pNote,
}: {
  rows: readonly GroupStats[] | undefined;
  loading?: boolean;
  fetching?: boolean;
  error?: unknown;
  onRetry?: () => void;
  byParam?: string;
  /** Groupings on offer (default: all five). */
  bys?: readonly string[];
  caption?: string;
  /** Calibration status of the stated probabilities (Mean P(target) column). */
  pNote?: string;
}) {
  const tabs = GROUP_BYS.filter((g) => !bys || bys.includes(g.id));
  const { all, groups } = splitGroups(rows ?? []);
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <Tabs tabs={tabs} param={byParam} label="Group results by" />
      {all && (
        <p className="m-0 text-meta text-muted tabular" data-testid="attribution-total">
          All trades: n={int(all.trades)} · {groups.length} group{groups.length === 1 ? '' : 's'} · ratios need{' '}
          {MIN_TRADES} trades in a group{pNote ? ` · ${pNote}` : ''}
        </p>
      )}
      <DataTable
        caption={caption}
        rows={groups}
        columns={COLUMNS}
        rowKey={(g) => g.key}
        param={`${byParam}-`}
        defaultSort="trades:desc"
        loading={loading}
        fetching={fetching}
        error={error}
        onRetry={onRetry}
        empty={<Empty title="No closed trades to attribute yet.">Results appear here once trades close.</Empty>}
      />
    </div>
  );
}
