import { describe, expect, it } from 'vitest';
import { FixtureSession } from '../fixtures/session.ts';
import type { Fill, Order } from '../src/lib/types.ts';
import {
  avgFillPrice,
  avgSlippage,
  canCancel,
  filledText,
  matchesStatus,
  orderKindText,
  parseStatusFilter,
  relations,
  relationText,
  slippageBps,
  slippageConsistent,
  slipText,
  statusFilterCounts,
} from '../src/pages/orders/model.ts';

const session = new FixtureSession(7);
const orders = session.account.orders;

const fill = (over: Partial<Fill> = {}): Fill => ({
  id: 1,
  order: 1,
  symbol: 1,
  side: 'buy',
  qty: 100,
  px: 10.05,
  fees: 0,
  ts: '2025-01-14T15:00:00.000Z',
  ref_px: 10,
  slippage_bps: 50,
  ...over,
});

describe('status filters', () => {
  it('groups held, new and partially filled as working', () => {
    expect(matchesStatus({ status: 'held' }, 'working')).toBe(true);
    expect(matchesStatus({ status: 'partially_filled' }, 'working')).toBe(true);
    expect(matchesStatus({ status: 'filled' }, 'working')).toBe(false);
    expect(matchesStatus({ status: 'expired' }, 'all')).toBe(true);
  });
  it('counts the whole set per filter', () => {
    const c = statusFilterCounts(orders);
    expect(c.all).toBe(orders.length);
    expect(c.working + c.filled + c.cancelled + c.rejected + c.expired).toBe(orders.length);
  });
  it('parses the status filter from the query string', () => {
    expect(parseStatusFilter('filled')).toBe('filled');
    expect(parseStatusFilter('nope')).toBe('all');
  });
});

describe('order types', () => {
  it('reads each kind', () => {
    expect(orderKindText({ type: 'market' })).toBe('market');
    expect(orderKindText({ type: 'limit', px: 12.345 })).toBe('limit 12.35');
    expect(orderKindText({ type: 'stop', px: 11.9 })).toBe('stop 11.90');
    expect(orderKindText({ type: 'stop_limit', stop: 12.3, limit: 12.35 })).toBe('stop 12.30 · limit 12.35');
  });
  it('reads filled of quantity and who may cancel', () => {
    const o = orders[0]!;
    expect(filledText(o)).toBe(`${o.filled_qty.toLocaleString('en-US')} / ${o.intent.qty.toLocaleString('en-US')}`);
    // A stop reduced to nothing by its OCO sibling, and a child that never became active, say why they read 0 / 0.
    const zero = { ...o, filled_qty: 0, intent: { ...o.intent, qty: 0 } };
    expect(filledText({ ...zero, reason: 'oco' })).toBe('0 / 0 · sibling filled');
    expect(filledText({ ...zero, reason: 'parent expired' })).toBe('0 / 0 · parent not filled');
    expect(canCancel({ status: 'new' }, false)).toBe(true);
    expect(canCancel({ status: 'held' }, false)).toBe(true);
    expect(canCancel({ status: 'new' }, true)).toBe(false);
    expect(canCancel({ status: 'filled' }, false)).toBe(false);
  });
});

describe('relations', () => {
  const entry = orders.find((o) => o.intent.role === 'entry' && orders.some((c) => c.intent.parent === o.intent.id))!;
  const children = orders.filter((o) => o.intent.parent === entry.intent.id);
  it('finds bracket children through the parent intent id', () => {
    const r = relations(entry, orders);
    expect(r.parent).toBeNull();
    expect(r.children.map((c) => c.id)).toEqual(children.map((c) => c.id).sort((a, b) => a - b));
    expect(relationText(entry, orders)).toMatch(/^parent of #\d+, #\d+$/);
  });
  it('finds the parent and the OCO sibling of a child', () => {
    const stop = children.find((c) => c.intent.role === 'stop_loss')!;
    const target = children.find((c) => c.intent.role === 'take_profit')!;
    const r = relations(stop, orders);
    expect(r.parent?.id).toBe(entry.id);
    expect(r.oco.map((o) => o.id)).toEqual([target.id]);
    expect(relationText(stop, orders)).toBe(`child of #${entry.id} · OCO #${target.id}`);
  });
  it('reports a parent intent whose order is not loaded', () => {
    const stop = children[0]!;
    const r = relations(stop, [stop]);
    expect(r.missingParent).toBe(entry.intent.id);
    expect(relationText(stop, [stop])).toBe(`child of intent ${entry.intent.id}`);
  });
  it('is empty for a standalone order', () => {
    const lone: Order = { ...entry, intent: { ...entry.intent, id: 9999, parent: null, oco: null } };
    expect(relationText(lone, [lone])).toBe('');
  });
});

describe('slippage', () => {
  it('recomputes basis points, positive when worse', () => {
    expect(slippageBps(fill())).toBeCloseTo(50, 6);
    expect(slippageBps(fill({ side: 'sell', px: 9.95 }))).toBeCloseTo(50, 6);
    expect(slippageBps(fill({ side: 'sell', px: 10.05 }))).toBeCloseTo(-50, 6);
    expect(slippageBps(fill({ ref_px: 0 }))).toBeNull();
  });
  it('flags a recorded slippage that disagrees', () => {
    expect(slippageConsistent(fill())).toBe(true);
    expect(slippageConsistent(fill({ slippage_bps: 49.9 }))).toBe(true);
    expect(slippageConsistent(fill({ slippage_bps: 12 }))).toBe(false);
    for (const f of session.account.fills) expect(slippageConsistent(f), `fill ${f.id}`).toBe(true);
  });
  it('averages by quantity and reads in words', () => {
    expect(avgSlippage([fill({ qty: 100, slippage_bps: 10 }), fill({ qty: 300, slippage_bps: 2 })])).toBe(4);
    expect(avgSlippage([])).toBeNull();
    expect(avgFillPrice([fill({ qty: 1, px: 10 }), fill({ qty: 3, px: 11 })])).toBe(10.75);
    expect(slipText(3.24)).toBe('+3.2 bps worse');
    expect(slipText(-1)).toBe('−1.0 bps better');
    expect(slipText(0.01)).toBe('0.0 bps');
    expect(slipText(null)).toBe('—');
  });
});
