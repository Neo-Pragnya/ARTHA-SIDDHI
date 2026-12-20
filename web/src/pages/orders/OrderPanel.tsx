/**
 * The selected order (docs/12 §6.5): its facts, parent / child / OCO relations, and every fill with the reference
 * price and slippage in basis points; "Cancel" for working orders.
 */
import { forwardRef } from 'react';
import { Link, useLocation } from 'react-router';
import { codeText, int, money, moneySigned, price } from '../../lib/format.ts';
import { formatTime } from '../../lib/time.ts';
import type { Fill, Order, SymbolInfo } from '../../lib/types.ts';
import { Facts, InspectorSection as Section } from '../../ui/inspector.tsx';
import { Badge, Button, Empty, ErrorBox, Skeleton, StateBadge } from '../../ui/kit.tsx';
import { hrefWithRun } from '../plans/model.ts';
import {
  avgFillPrice,
  avgSlippage,
  canCancel,
  filledText,
  orderKindText,
  REF_MEANING,
  ROLE_LABEL,
  relations,
  slippageBps,
  slippageConsistent,
  slipText,
} from './model.ts';

function OrderLink({ o, onSelect }: { o: Order; onSelect: (id: number) => void }) {
  return (
    <li className="flex min-w-0 items-center gap-2">
      <Button variant="ghost" onClick={() => onSelect(o.id)} aria-label={`Select order ${o.id}`}>
        #{o.id}
      </Button>
      <span className="whitespace-nowrap">{ROLE_LABEL[o.intent.role]}</span>
      <span className="min-w-0 truncate tabular text-muted">{orderKindText(o.intent.kind)}</span>
      <StateBadge state={o.status} />
    </li>
  );
}

function FillsTable({ fills, order, tick }: { fills: readonly Fill[]; order: Order; tick: number | undefined }) {
  return (
    <table className="as-table table-fixed">
      <caption className="sr-only">Fills of order {order.id}</caption>
      <thead>
        <tr>
          <th scope="col" className="w-20">
            Time
          </th>
          <th scope="col" className="text-right">
            Qty
          </th>
          <th scope="col" className="text-right">
            Price
          </th>
          <th scope="col" className="text-right">
            Ref
          </th>
          <th scope="col" className="text-right" title="Basis points against the reference; positive is worse">
            Slip bps
          </th>
        </tr>
      </thead>
      <tbody>
        {fills.map((f) => {
          const ok = slippageConsistent(f);
          return (
            <tr key={f.id} data-fill={f.id}>
              <td className="tabular">{formatTime(f.ts, { seconds: true, suffix: false })}</td>
              <td className="num">{int(f.qty)}</td>
              <td className="num">{price(f.px, tick)}</td>
              <td className="num text-muted">{price(f.ref_px, tick)}</td>
              <td className="num" title={ok === false ? `Recomputed ${slipText(slippageBps(f))}` : undefined}>
                {ok === false && <span className="text-warn">⚠ </span>}
                {moneySigned(f.slippage_bps, 1)}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

export const OrderPanel = forwardRef<
  HTMLHeadingElement,
  {
    orderId: number | null;
    order: Order | undefined;
    fills: readonly Fill[] | undefined;
    all: readonly Order[];
    loading: boolean;
    error: unknown;
    onRetry: () => void;
    symbols: Map<number, SymbolInfo>;
    readOnly: boolean;
    cancelling: boolean;
    onCancel: (id: number) => void;
    onSelect: (id: number) => void;
  }
>(function OrderPanel(p, headingRef) {
  const loc = useLocation();
  if (p.orderId === null)
    return (
      <div className="p-3">
        <Empty title="Select an order to see its fills and relations.">
          Use <kbd>j</kbd>/<kbd>k</kbd> or the arrow keys in the blotter; <kbd>Enter</kbd> moves here.
        </Empty>
      </div>
    );
  if (p.error)
    return (
      <div className="p-3">
        <ErrorBox error={p.error} onRetry={p.onRetry} title={`Could not load order ${p.orderId}.`} />
      </div>
    );
  if (p.loading || !p.order)
    return (
      <div className="p-3" aria-busy="true">
        <h2 ref={headingRef} tabIndex={-1} className="m-0 mb-2 text-section font-semibold">
          Order {p.orderId}
        </h2>
        <Skeleton rows={10} />
      </div>
    );
  const o = p.order;
  const fills = p.fills ?? [];
  const sym = p.symbols.get(o.intent.symbol);
  const ticker = sym?.ticker ?? `#${o.intent.symbol}`;
  const rel = relations(o, p.all.some((x) => x.id === o.id) ? p.all : [...p.all, o]);
  const avgSlip = avgSlippage(fills);
  const avgPx = avgFillPrice(fills);
  const pxMismatch = avgPx !== null && o.filled_qty > 0 && Math.abs(avgPx - o.avg_px) > 0.005;
  const qtyMismatch = fills.reduce((s, f) => s + f.qty, 0) !== o.filled_qty;
  return (
    <div data-testid="order-panel">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2">
        <h2 ref={headingRef} tabIndex={-1} className="m-0 text-section font-semibold outline-none">
          Order {o.id} · <span className="mono">{ticker}</span>
        </h2>
        <div className="flex items-center gap-2">
          <StateBadge state={o.status} />
          {canCancel(o, false) && (
            <Button
              variant="secondary"
              busy={p.cancelling}
              busyLabel="Cancelling…"
              disabled={p.readOnly}
              title={p.readOnly ? 'A stored run is read-only' : undefined}
              onClick={() => p.onCancel(o.id)}
            >
              Cancel order
            </Button>
          )}
        </div>
      </div>
      <Section title="Order">
        <p className="m-0 text-row tabular">
          {o.intent.side} {int(o.intent.qty)} · {orderKindText(o.intent.kind, sym?.tick)}
        </p>
        <Facts
          cols={2}
          items={[
            { label: 'Side', value: o.intent.side },
            { label: 'Role', value: ROLE_LABEL[o.intent.role] },
            { label: 'Time in force', value: o.intent.tif.toUpperCase() },
            { label: 'Filled', value: filledText(o), numeric: true },
            { label: 'Avg price', value: o.filled_qty > 0 ? price(o.avg_px, sym?.tick) : '—', numeric: true },
            { label: 'Created', value: formatTime(o.created, { seconds: true }), numeric: true },
            { label: 'Updated', value: formatTime(o.updated, { seconds: true }), numeric: true },
            { label: 'Intent', value: `#${o.intent.id}`, numeric: true },
            { label: 'Decision', value: `#${o.intent.decision}`, numeric: true },
            { label: 'Environment', value: o.intent.env },
            {
              label: 'Plan',
              value:
                o.intent.plan === null ? (
                  'manual'
                ) : (
                  <Link to={hrefWithRun('/plans', { plan: String(o.intent.plan) }, loc.search)}>
                    Plan {o.intent.plan}
                  </Link>
                ),
            },
          ]}
        />
        <p className="m-0 truncate text-meta text-muted" title={o.intent.key}>
          Key <code>{o.intent.key}</code>
        </p>
        {o.reason && (
          <p className="m-0 text-row">
            <span className="text-muted">Reason: </span>
            {o.reason}
          </p>
        )}
      </Section>
      <Section title="Relations">
        {!rel.parent && rel.missingParent === null && rel.children.length === 0 && rel.oco.length === 0 ? (
          <p className="m-0 text-muted">A standalone order: no parent, children or OCO group.</p>
        ) : (
          <div className="flex flex-col gap-2 text-row">
            {(rel.parent || rel.missingParent !== null) && (
              <div>
                <p className="m-0 text-meta text-muted">
                  Parent — this bracket child is held until the parent fills, then works for the filled quantity.
                </p>
                {rel.parent ? (
                  <ul className="m-0 list-none p-0">
                    <OrderLink o={rel.parent} onSelect={p.onSelect} />
                  </ul>
                ) : (
                  <p className="m-0">Intent {rel.missingParent} (its order is not in the loaded list)</p>
                )}
              </div>
            )}
            {rel.children.length > 0 && (
              <div>
                <p className="m-0 text-meta text-muted">Children — the bracket's stop and target.</p>
                <ul className="m-0 flex list-none flex-col gap-1 p-0">
                  {rel.children.map((c) => (
                    <OrderLink key={c.id} o={c} onSelect={p.onSelect} />
                  ))}
                </ul>
              </div>
            )}
            {rel.oco.length > 0 && (
              <div>
                <p className="m-0 text-meta text-muted">
                  One-cancels-other group {o.intent.oco} — when one fills completely the other is cancelled.
                </p>
                <ul className="m-0 flex list-none flex-col gap-1 p-0">
                  {rel.oco.map((c) => (
                    <OrderLink key={c.id} o={c} onSelect={p.onSelect} />
                  ))}
                </ul>
              </div>
            )}
          </div>
        )}
      </Section>
      <Section
        title="Fills"
        aside={
          fills.length > 0 ? (
            <Badge tone={avgSlip !== null && avgSlip > 0 ? 'warn' : 'neutral'}>avg {slipText(avgSlip)}</Badge>
          ) : undefined
        }
      >
        {fills.length === 0 ? (
          <p className="m-0 text-muted">
            {o.status === 'held'
              ? 'No fills: the order is held until its parent fills.'
              : o.status === 'new'
                ? 'No fills yet: the order is working.'
                : `No fills: the order is ${codeText(o.status)}.`}
          </p>
        ) : (
          <>
            <FillsTable fills={fills} order={o} tick={sym?.tick} />
            <p className="m-0 text-meta text-muted">
              Reference price for this {ROLE_LABEL[o.intent.role].toLowerCase()} order: {REF_MEANING[o.intent.role]}.
              Slippage is positive when the fill was worse than the reference. Fees{' '}
              {money(
                fills.reduce((s, f) => s + f.fees, 0),
                2,
              )}
              .
            </p>
            {qtyMismatch && (
              <p className="m-0 text-meta font-semibold text-warn">
                <span aria-hidden="true">⚠ </span>Fills add up to {int(fills.reduce((s, f) => s + f.qty, 0))} shares,
                but the order reports {int(o.filled_qty)} filled.
              </p>
            )}
            {pxMismatch && (
              <p className="m-0 text-meta font-semibold text-warn">
                <span aria-hidden="true">⚠ </span>The fills average {price(avgPx, sym?.tick)}, but the order reports{' '}
                {price(o.avg_px, sym?.tick)}.
              </p>
            )}
          </>
        )}
      </Section>
    </div>
  );
});
