/**
 * Orders screen logic (docs/12 §6.5, docs/10 §2–3), free of React: status filters, how an order type reads,
 * parent / child / OCO relations (children point at their parent's intent id), per-fill slippage in basis points
 * against the reference price (recomputed to catch recording errors), and which orders can be cancelled.
 */
import { int, moneySigned, price } from '../../lib/format.ts';
import type { Fill, Order, OrderKind, OrderRole, OrderStatus } from '../../lib/types.ts';

/** Orders that can still fill or be cancelled (docs/10 §2). */
export const WORKING: ReadonlySet<OrderStatus> = new Set(['held', 'new', 'partially_filled']);

export type StatusFilter = 'all' | 'working' | 'filled' | 'cancelled' | 'rejected' | 'expired';
export const STATUS_FILTERS: readonly StatusFilter[] = ['all', 'working', 'filled', 'cancelled', 'rejected', 'expired'];

export function parseStatusFilter(s: string | null | undefined): StatusFilter {
  return s && (STATUS_FILTERS as readonly string[]).includes(s) ? (s as StatusFilter) : 'all';
}

export function matchesStatus(o: Pick<Order, 'status'>, f: StatusFilter): boolean {
  if (f === 'all') return true;
  if (f === 'working') return WORKING.has(o.status);
  return o.status === f;
}

/** Count per filter (whole set, so the counts stay accurate whatever is selected). */
export function statusFilterCounts(orders: readonly Pick<Order, 'status'>[]): Record<StatusFilter, number> {
  const out = Object.fromEntries(STATUS_FILTERS.map((f) => [f, 0])) as Record<StatusFilter, number>;
  for (const o of orders) for (const f of STATUS_FILTERS) if (matchesStatus(o, f)) out[f]++;
  return out;
}

/** `market`, `limit 12.34`, `stop 11.90`, `stop 12.30 · limit 12.35`. */
export function orderKindText(k: OrderKind, tick?: number): string {
  switch (k.type) {
    case 'limit':
      return `limit ${price(k.px, tick)}`;
    case 'stop':
      return `stop ${price(k.px, tick)}`;
    case 'stop_limit':
      return `stop ${price(k.stop, tick)} · limit ${price(k.limit, tick)}`;
    default:
      return 'market';
  }
}

export const ROLE_LABEL: Record<OrderRole, string> = {
  entry: 'Entry',
  stop_loss: 'Stop loss',
  take_profit: 'Take profit',
  exit: 'Exit',
};

export interface Relations {
  /** The order holding the parent intent, when this is a bracket child. */
  parent: Order | null;
  /** Bracket children (held until this order fills). */
  children: Order[];
  /** Other orders in the same one-cancels-other group. */
  oco: Order[];
  /** The parent intent id when its order is not in the list. */
  missingParent: number | null;
}

export function relations(o: Order, all: readonly Order[]): Relations {
  const parentIntent = o.intent.parent;
  const parent = parentIntent === null ? null : (all.find((x) => x.intent.id === parentIntent) ?? null);
  return {
    parent,
    children: all.filter((x) => x.intent.parent === o.intent.id && x.id !== o.id).sort((a, b) => a.id - b.id),
    oco:
      o.intent.oco === null
        ? []
        : all.filter((x) => x.intent.oco === o.intent.oco && x.id !== o.id).sort((a, b) => a.id - b.id),
    missingParent: parentIntent !== null && !parent ? parentIntent : null,
  };
}

/** One line: `child of #1 · OCO #6`, `parent of #5, #6`, or empty. */
export function relationText(o: Order, all: readonly Order[]): string {
  const r = relations(o, all);
  const parts: string[] = [];
  if (r.parent) parts.push(`child of #${r.parent.id}`);
  else if (r.missingParent !== null) parts.push(`child of intent ${r.missingParent}`);
  if (r.children.length) parts.push(`parent of ${r.children.map((c) => `#${c.id}`).join(', ')}`);
  if (r.oco.length) parts.push(`OCO ${r.oco.map((c) => `#${c.id}`).join(', ')}`);
  return parts.join(' · ');
}

// ─────────────────────────── fills and slippage ───────────────────────────

/** What a fill's reference price is, by the order's role (docs/10 §3.6). */
export const REF_MEANING: Record<OrderRole, string> = {
  entry: 'mid at decision time',
  exit: 'mid at decision time',
  stop_loss: 'the stop price',
  take_profit: 'the limit price',
};

/** Slippage recomputed from price and reference: positive when the fill was worse (buy above, sell below). */
export function slippageBps(f: Pick<Fill, 'side' | 'px' | 'ref_px'>): number | null {
  if (!(f.ref_px > 0) || !Number.isFinite(f.px)) return null;
  const d = f.side === 'buy' ? f.px - f.ref_px : f.ref_px - f.px;
  return (d / f.ref_px) * 1e4;
}

/** True when the recorded slippage matches the recomputed one within 0.15 bps (the wire rounds to 0.1). */
export function slippageConsistent(f: Pick<Fill, 'side' | 'px' | 'ref_px' | 'slippage_bps'>): boolean | null {
  const s = slippageBps(f);
  if (s === null || !Number.isFinite(f.slippage_bps)) return null;
  return Math.abs(s - f.slippage_bps) <= 0.15;
}

/** Quantity-weighted average of the recorded slippage, or null without fills. */
export function avgSlippage(fills: readonly Pick<Fill, 'qty' | 'slippage_bps'>[]): number | null {
  const q = fills.reduce((s, f) => s + f.qty, 0);
  if (q <= 0) return null;
  return fills.reduce((s, f) => s + f.qty * f.slippage_bps, 0) / q;
}

/** `+3.2 bps worse`, `−1.0 bps better`, `0.0 bps`. */
export function slipText(x: number | null | undefined): string {
  if (x === null || x === undefined || !Number.isFinite(x)) return '—';
  const body = `${moneySigned(x, 1)} bps`;
  const shown = Math.round(Math.abs(x) * 10);
  return shown === 0 ? body : `${body} ${x > 0 ? 'worse' : 'better'}`;
}

/** Quantity-weighted average fill price. */
export function avgFillPrice(fills: readonly Pick<Fill, 'qty' | 'px'>[]): number | null {
  const q = fills.reduce((s, f) => s + f.qty, 0);
  return q > 0 ? fills.reduce((s, f) => s + f.qty * f.px, 0) / q : null;
}

/**
 * `120 / 200` filled. The engine's `intent.qty` is the order's working quantity: a held bracket child is 0 until its
 * parent fills, and a fill of one OCO member reduces the other, down to 0 when the sibling filled completely. Such
 * orders say why they read `0 / 0` (docs/10 §2).
 */
export const filledText = (o: Pick<Order, 'filled_qty' | 'intent'> & { reason?: string | null }) => {
  const base = `${int(o.filled_qty)} / ${int(o.intent.qty)}`;
  if (o.intent.qty !== 0 || o.filled_qty !== 0) return base;
  if (o.reason === 'oco') return `${base} · sibling filled`;
  if (o.reason?.startsWith('parent')) return `${base} · parent not filled`;
  return base;
};

/** Whether "Cancel" is offered: working orders only, never in a read-only (stored) run. */
export const canCancel = (o: Pick<Order, 'status'>, readOnly: boolean) => !readOnly && WORKING.has(o.status);
