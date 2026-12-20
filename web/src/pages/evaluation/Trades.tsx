/**
 * Closed trades (docs/03 §7 `Trade`) — the adjacent table of the distributions, and the place to start debugging a
 * result: entry and exit, R, excursions, slippage, stated P(target) and exit reason. Sort, filter and selection are
 * in the URL (`t-sort`, `t-q`, `t-n`, `trade`).
 */
import { useMemo } from 'react';
import { bps, codeText, int, moneySigned, price, probValue, rMultiple } from '../../lib/format.ts';
import { formatDateTime, formatDuration } from '../../lib/time.ts';
import type { SymbolInfo, Trade } from '../../lib/types.ts';
import { Empty } from '../../ui/kit.tsx';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';

function columns(ticker: (id: number) => string): Column<Trade>[] {
  return [
    { id: 'id', header: '#', numeric: true, sortValue: (t) => t.id, cell: (t) => int(t.id), className: 'w-12' },
    {
      id: 'exit',
      header: 'Exit',
      sortValue: (t) => t.exit_ts,
      cell: (t) => <span className="tabular">{formatDateTime(t.exit_ts)}</span>,
      className: 'w-32',
    },
    {
      id: 'ticker',
      header: 'Ticker',
      sortValue: (t) => ticker(t.symbol),
      filterText: (t) => ticker(t.symbol),
      cell: (t) => <span className="mono">{ticker(t.symbol)}</span>,
    },
    {
      id: 'strategy',
      header: 'Strategy',
      sortValue: (t) => t.strategy?.id ?? 'manual',
      filterText: (t) => t.strategy?.id ?? 'manual',
      cell: (t) => <span className="mono">{t.strategy?.id ?? 'manual'}</span>,
      className: 'w-40',
    },
    {
      id: 'bucket',
      header: 'Bucket',
      sortValue: (t) => t.bucket,
      filterText: (t) => t.bucket,
      cell: (t) => codeText(t.bucket),
      className: 'w-28',
    },
    { id: 'qty', header: 'Qty', numeric: true, sortValue: (t) => t.qty, cell: (t) => int(t.qty) },
    { id: 'entry', header: 'Entry', numeric: true, sortValue: (t) => t.entry_px, cell: (t) => price(t.entry_px) },
    { id: 'exitpx', header: 'Exit px', numeric: true, sortValue: (t) => t.exit_px, cell: (t) => price(t.exit_px) },
    {
      id: 'net',
      header: 'Net',
      numeric: true,
      firstDir: 'desc',
      sortValue: (t) => t.net,
      cell: (t) => (
        <span className={t.net > 0 ? 'text-up' : t.net < 0 ? 'text-down' : ''}>{moneySigned(t.net, 2)}</span>
      ),
      className: 'w-28',
    },
    {
      id: 'r',
      header: 'R',
      numeric: true,
      firstDir: 'desc',
      sortValue: (t) => t.r,
      cell: (t) => rMultiple(t.r),
      className: 'w-20',
    },
    {
      id: 'mae',
      header: 'MAE',
      numeric: true,
      sortValue: (t) => t.mae_r,
      cell: (t) => rMultiple(t.mae_r),
      className: 'w-20',
    },
    {
      id: 'mfe',
      header: 'MFE',
      numeric: true,
      sortValue: (t) => t.mfe_r,
      cell: (t) => rMultiple(t.mfe_r),
      className: 'w-20',
    },
    {
      id: 'p',
      header: 'P(target)',
      numeric: true,
      sortValue: (t) => t.p_target,
      cell: (t) => (t.p_target === null ? <span className="text-muted">—</span> : probValue(t.p_target)),
    },
    {
      id: 'reason',
      header: 'Exit reason',
      sortValue: (t) => t.exit_reason,
      filterText: (t) => t.exit_reason,
      cell: (t) => (
        <span>
          {t.hit_target ? '✓ ' : ''}
          {codeText(t.exit_reason)}
        </span>
      ),
    },
    {
      id: 'hold',
      header: 'Hold',
      numeric: true,
      sortValue: (t) => t.hold_min,
      cell: (t) => formatDuration(t.hold_min),
    },
    {
      id: 'slip',
      header: 'Slip in / out',
      numeric: true,
      sortValue: (t) => t.slip_entry_bps + t.slip_exit_bps,
      cell: (t) => `${bps(t.slip_entry_bps)} / ${bps(t.slip_exit_bps)}`,
      className: 'w-40',
    },
  ];
}

export function TradesTable({
  trades,
  symbols,
  loading,
  error,
  onRetry,
}: {
  trades: readonly Trade[] | undefined;
  symbols: readonly SymbolInfo[] | undefined;
  loading?: boolean;
  error?: unknown;
  onRetry?: () => void;
}) {
  const [sel, setSel] = useUrlSelection('trade');
  const cols = useMemo(() => {
    const map = new Map((symbols ?? []).map((s) => [s.id, s.ticker]));
    return columns((id) => map.get(id) ?? `#${id}`);
  }, [symbols]);
  return (
    <DataTable
      caption="Closed trades"
      rows={trades}
      columns={cols}
      rowKey={(t) => String(t.id)}
      rowLabel={(t) => `trade ${t.id}, ${rMultiple(t.r)}`}
      selected={sel}
      onSelect={setSel}
      param="t-"
      defaultSort="exit:desc"
      filterable
      loading={loading}
      error={error}
      onRetry={onRetry}
      empty={<Empty title="No closed trades yet.">A trade is recorded when a position returns to zero.</Empty>}
    />
  );
}
