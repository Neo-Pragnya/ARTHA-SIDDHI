/**
 * Orders (docs/12 §6.5): the blotter with a status filter, and the selected order's fills (reference price and
 * slippage in basis points) and parent / child / OCO relations in the inspector. Query string: `status`, `plan`,
 * `order` (selection), and the table's `sort`/`q`/`n`.
 */

import { useMemo, useRef } from 'react';
import { Link, useLocation, useSearchParams } from 'react-router';
import { codeText, int, price } from '../../lib/format.ts';
import { useChannels } from '../../lib/live.ts';
import { pagingOf } from '../../lib/paged.ts';
import { parseId } from '../../lib/plan.ts';
import { useSymbolIndex } from '../../lib/queries.ts';
import { formatTime } from '../../lib/time.ts';
import type { OrderItem, SymbolInfo } from '../../lib/types.ts';
import { FilterBar } from '../../ui/filters.tsx';
import { InspectorPane, InspectorToggle, useInspectorDrawer } from '../../ui/inspector.tsx';
import { Empty, Missing, PageHeader, StateBadge } from '../../ui/kit.tsx';
import { useReadOnly } from '../../ui/shell/queries.ts';
import { RunGate } from '../../ui/shell/RunGate.tsx';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';
import { hrefWithRun } from '../plans/model.ts';
import {
  filledText,
  matchesStatus,
  orderKindText,
  parseStatusFilter,
  ROLE_LABEL,
  relationText,
  STATUS_FILTERS,
  statusFilterCounts,
} from './model.ts';
import { OrderPanel } from './OrderPanel.tsx';
import { useCancelOrder, useOrder, useOrders } from './queries.ts';

interface Row {
  o: OrderItem;
  ticker: string;
  tick: number | undefined;
  relation: string;
}

const FILTER_LABEL: Record<string, string> = {
  all: 'All',
  working: 'Working',
  filled: 'Filled',
  cancelled: 'Cancelled',
  rejected: 'Rejected',
  expired: 'Expired',
};

const columns: Column<Row>[] = [
  {
    id: 'time',
    header: 'Time ET',
    sortValue: (r) => r.o.created,
    cell: (r) => <span className="tabular">{formatTime(r.o.created, { suffix: false })}</span>,
    className: 'w-20',
  },
  {
    id: 'id',
    header: '#',
    numeric: true,
    sortValue: (r) => r.o.id,
    filterText: (r) => `#${r.o.id}`,
    cell: (r) => r.o.id,
    className: 'w-12',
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
    id: 'side',
    header: 'Side',
    sortValue: (r) => r.o.intent.side,
    filterText: (r) => r.o.intent.side,
    cell: (r) => r.o.intent.side,
    className: 'hidden w-12 2xl:table-cell',
  },
  {
    id: 'role',
    header: 'Role',
    sortValue: (r) => r.o.intent.role,
    filterText: (r) => r.o.intent.role,
    cell: (r) => ROLE_LABEL[r.o.intent.role],
    className: 'w-24',
  },
  {
    id: 'type',
    header: 'Type',
    filterText: (r) => r.o.intent.kind.type,
    cell: (r) => (
      <span className="tabular" title={orderKindText(r.o.intent.kind, r.tick)}>
        {orderKindText(r.o.intent.kind, r.tick)}
      </span>
    ),
    className: 'w-44',
  },
  {
    id: 'filled',
    header: 'Filled / qty',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.o.filled_qty / Math.max(1, r.o.intent.qty),
    text: (r) => filledText(r.o),
    cell: (r) => filledText(r.o),
    className: 'w-24',
  },
  {
    id: 'avg',
    header: 'Avg px',
    numeric: true,
    sortValue: (r) => (r.o.filled_qty > 0 ? r.o.avg_px : null),
    text: (r) => String(r.o.avg_px),
    cell: (r) => (r.o.filled_qty > 0 ? price(r.o.avg_px, r.tick) : <Missing why="No fill yet" />),
    className: 'w-20',
  },
  {
    id: 'status',
    header: 'Status',
    sortValue: (r) => r.o.status,
    filterText: (r) => r.o.status,
    text: (r) => r.o.status,
    cell: (r) => <StateBadge state={r.o.status} />,
    className: 'w-28',
  },
  {
    id: 'plan',
    header: 'Plan',
    numeric: true,
    sortValue: (r) => r.o.intent.plan,
    filterText: (r) => (r.o.intent.plan === null ? 'manual' : `plan ${r.o.intent.plan}`),
    cell: (r) => (r.o.intent.plan === null ? <span className="text-muted">manual</span> : r.o.intent.plan),
    className: 'w-14',
  },
  {
    id: 'relation',
    header: 'Relation',
    filterText: (r) => r.relation,
    cell: (r) =>
      r.relation ? (
        <span className="text-meta text-muted" title={r.relation}>
          {r.relation}
        </span>
      ) : (
        <span className="text-meta text-muted">standalone</span>
      ),
    className: 'hidden min-[90rem]:table-cell',
  },
];

function useRows(orders: readonly OrderItem[] | undefined, symbols: Map<number, SymbolInfo>) {
  return useMemo(
    () =>
      orders?.map(
        (o): Row => ({
          o,
          ticker: o.ticker,
          tick: symbols.get(o.intent.symbol)?.tick,
          relation: relationText(o, orders),
        }),
      ),
    [orders, symbols],
  );
}

const CHANNELS = ['orders', 'plans'] as const;

function OrdersScreen() {
  useChannels(CHANNELS);
  const [sp, setSp] = useSearchParams();
  const loc = useLocation();
  const readOnly = useReadOnly();
  const q = useOrders();
  const symbols = useSymbolIndex();
  const status = parseStatusFilter(sp.get('status'));
  const plan = parseId(sp.get('plan'));
  const scope = useMemo(
    () => (q.data ? q.data.filter((o) => plan === null || o.intent.plan === plan) : undefined),
    [q.data, plan],
  );
  const counts = useMemo(() => statusFilterCounts(scope ?? []), [scope]);
  const visible = useMemo(() => scope?.filter((o) => matchesStatus(o, status)), [scope, status]);
  const allRows = useRows(q.data, symbols);
  const rows = useMemo(() => {
    const ids = new Set(visible?.map((o) => o.id));
    return visible ? allRows?.filter((r) => ids.has(r.o.id)) : undefined;
  }, [visible, allRows]);

  const [sel, setSel] = useUrlSelection('order');
  const selId = parseId(sel);
  const detail = useOrder(selId);
  const cancel = useCancelOrder();
  const heading = useRef<HTMLHeadingElement>(null);
  const drawer = useInspectorDrawer();

  const clearPlan = () => {
    const next = new URLSearchParams(sp);
    next.delete('plan');
    setSp(next, { replace: true });
  };

  return (
    <div className="flex flex-col xl:h-full xl:min-h-0">
      <PageHeader
        title="Orders"
        subtitle="Every paper order with its fills, slippage against the reference price, and bracket relations. Synthetic market."
      />
      <div className="flex min-h-0 flex-1 flex-col border-t border-border xl:flex-row">
        <div className="flex min-w-0 flex-1 flex-col gap-3 px-4 py-3 xl:overflow-y-auto">
          <div className="flex flex-wrap items-center gap-3">
            <FilterBar
              param="status"
              label="Filter orders by status"
              options={STATUS_FILTERS.map((f) => ({
                id: f,
                label: FILTER_LABEL[f],
                count: scope ? counts[f] : undefined,
              }))}
            />
            {selId !== null && <InspectorToggle drawer={drawer}>Show order {selId}</InspectorToggle>}
            {plan !== null && (
              <span className="inline-flex items-center gap-2 rounded-1 border border-accent bg-accent-bg px-2 text-row">
                Orders of <Link to={hrefWithRun('/plans', { plan: String(plan) }, loc.search)}>plan {plan}</Link>
                <button type="button" className="as-btn" data-variant="ghost" onClick={clearPlan}>
                  Show all orders
                </button>
              </span>
            )}
          </div>
          <DataTable
            paging={pagingOf(q)}
            caption="Orders"
            rows={rows}
            columns={columns}
            rowKey={(r) => String(r.o.id)}
            rowLabel={(r) => `order ${r.o.id} ${r.ticker} ${ROLE_LABEL[r.o.intent.role]} ${codeText(r.o.status)}`}
            selected={sel}
            onSelect={(k) => {
              setSel(k);
              if (k !== null) drawer.show();
            }}
            onOpen={() => {
              drawer.show();
              requestAnimationFrame(() => heading.current?.focus());
            }}
            defaultSort="time:desc,id:desc"
            filterable
            live
            loading={q.isPending}
            fetching={q.isFetching}
            error={q.error ?? undefined}
            onRetry={() => void q.refetch()}
            empty={
              scope && scope.length > 0 ? (
                <Empty title={`No ${FILTER_LABEL[status]?.toLowerCase()} orders.`}>
                  {int(scope.length)} orders have other statuses; choose All to see them.
                </Empty>
              ) : (
                <Empty title="No orders yet.">
                  Orders appear when the risk gate approves a plan (an entry with its stop and target) or a manual order
                  is placed from the Desk.
                </Empty>
              )
            }
          />
        </div>
        <InspectorPane label="Order detail" drawer={drawer}>
          <OrderPanel
            ref={heading}
            orderId={selId}
            order={detail.data?.order}
            fills={detail.data?.fills}
            all={q.data ?? []}
            loading={detail.isPending}
            error={detail.error}
            onRetry={() => void detail.refetch()}
            symbols={symbols}
            readOnly={readOnly}
            cancelling={cancel.isPending}
            onCancel={(id) => cancel.mutate(id)}
            onSelect={(id) => setSel(String(id))}
          />
        </InspectorPane>
      </div>
    </div>
  );
}

export default function OrdersPage() {
  return (
    <RunGate
      title="Orders"
      why="Orders lists the active paper run's orders; a stored run's orders are reached from Lab."
    >
      <OrdersScreen />
    </RunGate>
  );
}
