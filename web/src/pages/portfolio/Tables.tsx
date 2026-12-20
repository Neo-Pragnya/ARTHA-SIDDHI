/**
 * Positions (with a "Close" action behind a confirmation) and the cash ledger with running balances
 * (docs/12 §6.4, docs/09 §2–3).
 */
import { useMemo, useState } from 'react';
import { Link, useLocation, useSearchParams } from 'react-router';
import { codeText, money, moneySigned, price, rMultiple } from '../../lib/format.ts';
import { quoteKey, useLive } from '../../lib/live.ts';
import { formatDay, formatDuration, formatTime } from '../../lib/time.ts';
import type { QuoteRow, SymbolInfo } from '../../lib/types.ts';
import { BucketMark } from '../../ui/BucketMark.tsx';
import { FilterBar } from '../../ui/filters.tsx';
import { Button, Dialog, Empty, Missing } from '../../ui/kit.tsx';
import { type Column, DataTable, type DataTableProps } from '../../ui/table/DataTable.tsx';
import { hrefWithRun } from '../plans/model.ts';
import { LEDGER_KINDS, LEDGER_MEANING, type LedgerRow, type PositionRow, parseLedgerKind } from './model.ts';

/** Last price from the live quote when one has arrived, else the position's last price. */
function useLast(r: PositionRow): number {
  const live = useLive<QuoteRow, number | null>(quoteKey(r.ticker), (q) => q?.[1] ?? null);
  return live ?? r.last_px;
}

function LastCell({ r }: { r: PositionRow }) {
  return <>{price(useLast(r), r.tick)}</>;
}

function UnrealCell({ r }: { r: PositionRow }) {
  const last = useLast(r);
  const u = (last - r.avg_px) * r.qty;
  const rr = r.r_unit ? u / (r.r_unit * r.qty) : null;
  const tone = u > 0 ? 'text-up' : u < 0 ? 'text-down' : '';
  return (
    <span className={tone} title={r.r_source === 'stop' ? 'R from the distance to the current stop' : undefined}>
      {moneySigned(u, 2)}
      <span className="text-muted"> · </span>
      {rr === null ? '—' : rMultiple(rr)}
    </span>
  );
}

export function PositionsTable({
  rows,
  loading,
  fetching,
  error,
  onRetry,
  readOnly,
  closing,
  onClose,
}: {
  rows: readonly PositionRow[] | undefined;
  loading: boolean;
  fetching: boolean;
  error: unknown;
  onRetry: () => void;
  readOnly: boolean;
  closing: string | null;
  onClose: (ticker: string) => void;
}) {
  const loc = useLocation();
  const [confirm, setConfirm] = useState<PositionRow | null>(null);
  const columns = useMemo(
    (): Column<PositionRow>[] => [
      {
        id: 'ticker',
        header: 'Ticker',
        sortValue: (r) => r.ticker,
        filterText: (r) => r.ticker,
        cell: (r) => <span className="mono">{r.ticker}</span>,
        className: 'w-20',
      },
      {
        id: 'qty',
        header: 'Qty',
        numeric: true,
        firstDir: 'desc',
        sortValue: (r) => r.qty,
        cell: (r) => money(r.qty),
        className: 'w-16',
      },
      {
        id: 'avg',
        header: 'Avg',
        numeric: true,
        sortValue: (r) => r.avg_px,
        cell: (r) => price(r.avg_px, r.tick),
        className: 'w-20',
      },
      {
        id: 'last',
        header: 'Last',
        numeric: true,
        sortValue: (r) => r.last_px,
        cell: (r) => <LastCell r={r} />,
        className: 'w-20',
      },
      {
        id: 'unreal',
        header: 'Unrealised · R',
        numeric: true,
        firstDir: 'desc',
        sortValue: (r) => r.unrealized,
        cell: (r) => <UnrealCell r={r} />,
        className: 'w-36',
      },
      {
        id: 'stop',
        header: 'Stop',
        numeric: true,
        sortValue: (r) => r.stop_px,
        cell: (r) => (r.stop_px === null ? <Missing why="No stop recorded" /> : price(r.stop_px, r.tick)),
        className: 'w-20',
      },
      {
        id: 'plan',
        header: 'Plan',
        numeric: true,
        sortValue: (r) => r.plan,
        cell: (r) =>
          r.plan === null ? (
            <span className="text-muted">manual</span>
          ) : (
            <Link to={hrefWithRun('/plans', { plan: String(r.plan) }, loc.search)}>{r.plan}</Link>
          ),
        className: 'w-14',
      },
      {
        id: 'bucket',
        header: 'Bucket',
        sortValue: (r) => r.bucket,
        filterText: (r) => r.bucket,
        cell: (r) => <BucketMark bucket={r.bucket} />,
        className: 'w-32',
      },
      {
        id: 'held',
        header: 'In trade',
        numeric: true,
        sortValue: (r) => r.minutes,
        cell: (r) => formatDuration(r.minutes),
        className: 'w-20',
      },
      {
        id: 'mae',
        header: 'MAE · MFE',
        numeric: true,
        cell: (r) => (
          <span title={`Worst ${price(r.mae_px, r.tick)} · best ${price(r.mfe_px, r.tick)}`}>
            {r.mae_r === null ? price(r.mae_px, r.tick) : rMultiple(r.mae_r)}
            <span className="text-muted"> · </span>
            {r.mfe_r === null ? price(r.mfe_px, r.tick) : rMultiple(r.mfe_r)}
          </span>
        ),
        className: 'w-36',
      },
      {
        id: 'action',
        header: 'Action',
        cell: (r) => (
          <Button
            variant="secondary"
            busy={closing === r.ticker}
            busyLabel="Closing…"
            disabled={readOnly}
            title={readOnly ? 'A stored run is read-only' : undefined}
            aria-label={`Close ${r.ticker}`}
            onClick={(e) => {
              e.stopPropagation();
              setConfirm(r);
            }}
          >
            Close
          </Button>
        ),
        className: 'w-24',
      },
    ],
    [loc.search, readOnly, closing],
  );
  return (
    <>
      <DataTable
        caption="Positions"
        param="p"
        rows={rows}
        columns={columns}
        rowKey={(r) => String(r.symbol)}
        rowLabel={(r) => `${r.ticker} position`}
        defaultSort="unreal:desc"
        loading={loading}
        fetching={fetching}
        error={error ?? undefined}
        onRetry={onRetry}
        live
        empty={
          <Empty title="No open positions.">
            Positions open when an approved plan's entry fills; under the Phase 1 policy everything is flat by 15:50 ET.
          </Empty>
        }
      />
      <Dialog
        open={confirm !== null}
        onClose={() => setConfirm(null)}
        title={confirm ? `Close ${confirm.ticker} at market?` : 'Close position'}
        actions={
          <>
            <Button variant="secondary" onClick={() => setConfirm(null)}>
              Keep position
            </Button>
            <Button
              variant="danger"
              onClick={() => {
                if (confirm) onClose(confirm.ticker);
                setConfirm(null);
              }}
            >
              Close at market
            </Button>
          </>
        }
      >
        {confirm && (
          <p className="m-0">
            Sends a market sell for {money(confirm.qty)} shares of <span className="mono">{confirm.ticker}</span>{' '}
            through the gate (an exit is never blocked by loss limits). The bracket's stop and target are cancelled.
            This cannot be undone. Paper trading on a synthetic market.
          </p>
        )}
      </Dialog>
    </>
  );
}

const KIND_SIGN = (x: number) => (Math.abs(x) < 0.005 ? '' : moneySigned(x, 2));

export function LedgerTable({
  rows,
  symbols,
  loading,
  fetching,
  error,
  onRetry,
  paging,
}: {
  rows: readonly LedgerRow[] | undefined;
  symbols: Map<number, SymbolInfo>;
  loading: boolean;
  fetching: boolean;
  error: unknown;
  onRetry: () => void;
  paging?: DataTableProps<unknown>['paging'];
}) {
  const [sp] = useSearchParams();
  const kind = parseLedgerKind(sp.get('kind'));
  const shown = kind ? rows?.filter((r) => r.kind === kind) : rows;
  const broken = rows?.filter((r) => r.replays === false).length ?? 0;
  const columns: Column<LedgerRow>[] = [
    { id: 'seq', header: '#', numeric: true, sortValue: (r) => r.seq, cell: (r) => r.seq, className: 'w-12' },
    {
      id: 'time',
      header: 'Time ET',
      sortValue: (r) => r.ts,
      cell: (r) => <span className="tabular">{formatTime(r.ts, { suffix: false })}</span>,
      className: 'w-16',
    },
    {
      id: 'kind',
      header: 'Kind',
      sortValue: (r) => r.kind,
      filterText: (r) => r.kind,
      cell: (r) => <span title={LEDGER_MEANING[r.kind]}>{codeText(r.kind)}</span>,
      className: 'w-20',
    },
    {
      id: 'ref',
      header: 'Ref',
      filterText: (r) =>
        `${r.symbol !== null ? symbols.get(r.symbol)?.ticker : ''} ${r.order ?? ''} ${r.fill ?? ''}`.trim(),
      cell: (r) => (
        <span className="text-meta">
          {r.symbol !== null && <span className="mono">{symbols.get(r.symbol)?.ticker ?? `#${r.symbol}`} </span>}
          <span className="text-muted">
            {r.order !== null ? `order ${r.order}` : ''}
            {r.fill !== null ? ` fill ${r.fill}` : ''}
          </span>
        </span>
      ),
    },
    { id: 'ds', header: 'Δ settled', numeric: true, cell: (r) => KIND_SIGN(r.d_settled), className: 'w-28' },
    { id: 'du', header: 'Δ unsettled', numeric: true, cell: (r) => KIND_SIGN(r.d_unsettled), className: 'w-24' },
    { id: 'dr', header: 'Δ reserved', numeric: true, cell: (r) => KIND_SIGN(r.d_reserved), className: 'w-24' },
    { id: 'settled', header: 'Settled', numeric: true, cell: (r) => money(r.after.settled, 2), className: 'w-24' },
    {
      id: 'unsettled',
      header: 'Unsettled',
      numeric: true,
      cell: (r) => money(r.after.unsettled, 2),
      className: 'w-24',
    },
    { id: 'reserved', header: 'Reserved', numeric: true, cell: (r) => money(r.after.reserved, 2), className: 'w-24' },
    {
      id: 'available',
      header: 'Available',
      numeric: true,
      cell: (r) => <span className="font-semibold">{money(r.available, 2)}</span>,
      className: 'w-24',
    },
    {
      id: 'settles',
      header: 'Settles',
      sortValue: (r) => r.settles_on,
      cell: (r) =>
        r.replays === false ? (
          <span className="font-semibold text-warn" title="Previous balances plus this entry's changes differ">
            ⚠ replay
          </span>
        ) : r.settles_on ? (
          formatDay(r.settles_on)
        ) : (
          ''
        ),
      className: 'w-32',
    },
  ];
  return (
    <div className="flex flex-col gap-2">
      <FilterBar
        param="kind"
        label="Filter the ledger by kind"
        options={[
          { id: 'all', label: 'All', count: rows?.length },
          ...LEDGER_KINDS.map((k) => ({ id: k, label: codeText(k), count: rows?.filter((r) => r.kind === k).length })),
        ]}
      />
      {broken > 0 && (
        <p className="m-0 text-meta font-semibold text-warn">
          <span aria-hidden="true">⚠ </span>
          {broken} entr{broken === 1 ? 'y does' : 'ies do'} not replay from the previous balances.
        </p>
      )}
      {rows && paging?.total != null && rows.length < paging.total && (
        <p className="m-0 text-meta text-muted">
          The newest {rows.length} of {paging.total} entries are loaded; the first loaded entry is checked against the
          balance before it only once that entry is loaded too.
        </p>
      )}
      <DataTable
        caption="Cash ledger"
        paging={paging}
        param="l"
        rows={shown}
        columns={columns}
        rowKey={(r) => String(r.seq)}
        defaultSort="seq:desc"
        filterable
        loading={loading}
        fetching={fetching}
        error={error ?? undefined}
        onRetry={onRetry}
        empty={
          <Empty title={kind ? `No ${codeText(kind)} entries.` : 'The ledger is empty.'}>
            {kind ? LEDGER_MEANING[kind] : 'The first entry is the deposit made when the run starts.'}
          </Empty>
        }
      />
    </div>
  );
}
