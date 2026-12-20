/**
 * The Plans, Trades and Catalysts tabs of the Symbol screen: tables of this symbol's records with typical, empty,
 * loading and error states; sort and selection in the URL.
 */
import { useNavigate } from 'react-router';
import { codeText, money, moneySigned, num, price, probValue, rMultiple } from '../../lib/format.ts';
import { formatDateTime, formatDuration, formatTime } from '../../lib/time.ts';
import type { CatalystItem, Trade, TradePlan } from '../../lib/types.ts';
import { BUCKET_META } from '../../ui/buckets.ts';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { Empty, Missing, StateBadge } from '../../ui/kit.tsx';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';
import { entryPrice } from './chart-model.ts';
import { conservativeR, patternLabel } from './model.ts';

const PLAN_COLUMNS: Column<TradePlan>[] = [
  {
    id: 'id',
    header: 'Plan',
    numeric: true,
    sortValue: (p) => p.id,
    cell: (p) => <span className="mono">#{p.id}</span>,
  },
  {
    id: 'time',
    header: 'Created',
    sortValue: (p) => p.created,
    firstDir: 'desc',
    cell: (p) => <span className="tabular">{formatTime(p.created)}</span>,
  },
  {
    id: 'strategy',
    header: 'Strategy',
    sortValue: (p) => p.strategy.id,
    filterText: (p) => p.strategy.id,
    cell: (p) => <span className="mono text-meta">{p.strategy.id}</span>,
  },
  {
    id: 'bucket',
    header: 'Bucket',
    sortValue: (p) => p.bucket,
    cell: (p) => BUCKET_META[p.bucket]?.label ?? p.bucket,
  },
  { id: 'thesis', header: 'Thesis', cell: (p) => patternLabel(p.thesis) },
  {
    id: 'entry',
    header: 'Entry',
    numeric: true,
    cell: (p) => price(entryPrice(p.entry, p.ref_px)),
  },
  { id: 'stop', header: 'Stop', numeric: true, cell: (p) => price(p.stop_px) },
  {
    id: 'target',
    header: 'Target',
    numeric: true,
    cell: (p) => (p.targets[0] ? price(p.targets[0].px) : <Missing why="No target" />),
  },
  { id: 'rps', header: 'R/share', numeric: true, sortValue: (p) => p.r_per_share, cell: (p) => price(p.r_per_share) },
  {
    id: 'pt',
    header: 'P(target)',
    sortValue: (p) => p.outcome.p_target.p,
    firstDir: 'desc',
    cell: (p) => <ProbCell prob={p.outcome.p_target} label={`Plan ${p.id} P(target)`} />,
  },
  {
    id: 'er',
    header: 'E[R] net (cons.)',
    numeric: true,
    sortValue: conservativeR,
    firstDir: 'desc',
    cell: (p) => rMultiple(conservativeR(p)),
  },
  {
    id: 'status',
    header: 'Status',
    sortValue: (p) => p.status,
    filterText: (p) => p.status,
    cell: (p) => <StateBadge state={p.status} />,
  },
];

export function PlansTab({
  plans,
  loading,
  error,
  onRetry,
  ticker,
}: {
  plans: TradePlan[] | undefined;
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  ticker: string;
}) {
  const [sel, setSel] = useUrlSelection('plan');
  const navigate = useNavigate();
  return (
    <DataTable
      caption={`Plans for ${ticker}`}
      rows={plans}
      columns={PLAN_COLUMNS}
      rowKey={(p) => String(p.id)}
      rowLabel={(p) => `plan ${p.id}, ${p.strategy.id}, ${p.status}`}
      selected={sel}
      onSelect={setSel}
      onOpen={(k) => navigate(`/plans?sel=${k}`)}
      param="p"
      defaultSort="time:desc"
      filterable
      loading={loading}
      error={error}
      onRetry={onRetry}
      empty={
        <Empty title={`No plans for ${ticker} in this run.`}>
          Plans appear when a playbook's setup holds for this symbol; abstentions are listed on the Plans screen.
        </Empty>
      }
    />
  );
}

const TRADE_COLUMNS: Column<Trade>[] = [
  {
    id: 'exit',
    header: 'Exit',
    sortValue: (t) => t.exit_ts,
    firstDir: 'desc',
    cell: (t) => <span className="tabular">{formatDateTime(t.exit_ts)}</span>,
  },
  { id: 'plan', header: 'Plan', numeric: true, cell: (t) => (t.plan === null ? 'manual' : `#${t.plan}`) },
  { id: 'qty', header: 'Qty', numeric: true, sortValue: (t) => t.qty, cell: (t) => num(t.qty, 0) },
  { id: 'in', header: 'Entry', numeric: true, cell: (t) => price(t.entry_px) },
  { id: 'out', header: 'Exit px', numeric: true, cell: (t) => price(t.exit_px) },
  {
    id: 'net',
    header: 'Net',
    numeric: true,
    sortValue: (t) => t.net,
    firstDir: 'desc',
    cell: (t) => <span className={t.net > 0 ? 'text-up' : t.net < 0 ? 'text-down' : ''}>{moneySigned(t.net, 2)}</span>,
  },
  { id: 'r', header: 'R', numeric: true, sortValue: (t) => t.r, firstDir: 'desc', cell: (t) => rMultiple(t.r) },
  {
    id: 'mae',
    header: 'MAE / MFE',
    numeric: true,
    cell: (t) => `${rMultiple(t.mae_r)} / ${rMultiple(t.mfe_r)}`,
  },
  {
    id: 'pt',
    header: 'P(target) stated',
    numeric: true,
    cell: (t) => (t.p_target === null ? <Missing why="Manual trade" /> : probValue(t.p_target)),
  },
  { id: 'hit', header: 'Hit', cell: (t) => (t.hit_target ? '✓ yes' : '✕ no') },
  {
    id: 'reason',
    header: 'Exit reason',
    sortValue: (t) => t.exit_reason,
    filterText: (t) => t.exit_reason,
    cell: (t) => codeText(t.exit_reason),
  },
  { id: 'hold', header: 'Held', numeric: true, sortValue: (t) => t.hold_min, cell: (t) => formatDuration(t.hold_min) },
  { id: 'fees', header: 'Fees', numeric: true, cell: (t) => money(t.fees, 2) },
];

export function TradesTab({
  trades,
  loading,
  error,
  onRetry,
  ticker,
}: {
  trades: Trade[] | undefined;
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  ticker: string;
}) {
  return (
    <DataTable
      caption={`Closed trades in ${ticker}`}
      rows={trades}
      columns={TRADE_COLUMNS}
      rowKey={(t) => String(t.id)}
      param="t"
      defaultSort="exit:desc"
      loading={loading}
      error={error}
      onRetry={onRetry}
      empty={<Empty title={`No closed trades in ${ticker} yet.`}>A trade is recorded when a position is closed.</Empty>}
    />
  );
}

const CATALYST_COLUMNS: Column<CatalystItem>[] = [
  {
    id: 'ts',
    header: 'Time',
    sortValue: (c) => c.ts,
    firstDir: 'desc',
    cell: (c) => <span className="tabular">{formatDateTime(c.ts)}</span>,
  },
  { id: 'kind', header: 'Kind', sortValue: (c) => c.kind, filterText: (c) => c.kind, cell: (c) => c.kind },
  {
    id: 'headline',
    header: 'Headline (synthetic)',
    filterText: (c) => c.headline,
    className: 'w-1/2',
    cell: (c) => <span title={c.headline}>{c.headline}</span>,
  },
  {
    id: 'cred',
    header: 'Credibility',
    numeric: true,
    sortValue: (c) => c.credibility,
    cell: (c) => num(c.credibility, 2),
  },
  { id: 'sent', header: 'Sentiment', numeric: true, sortValue: (c) => c.sentiment, cell: (c) => num(c.sentiment, 2) },
];

export function CatalystsTab({
  items,
  loading,
  error,
  onRetry,
  ticker,
}: {
  items: CatalystItem[] | undefined;
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  ticker: string;
}) {
  return (
    <DataTable
      caption={`Catalysts for ${ticker}`}
      rows={items}
      columns={CATALYST_COLUMNS}
      rowKey={(c) => String(c.id)}
      param="c"
      defaultSort="ts:desc"
      filterable
      loading={loading}
      error={error}
      onRetry={onRetry}
      empty={
        <Empty title={`No catalyst items for ${ticker}.`}>The synthetic market had no news for this symbol.</Empty>
      }
    />
  );
}
