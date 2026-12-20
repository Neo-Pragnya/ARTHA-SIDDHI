import { describe, expect, it } from 'vitest';
import { POLICY_DEFAULTS } from '../fixtures/builders.ts';
import { FixtureSession } from '../fixtures/session.ts';
import type { LedgerEntry, PositionItem, SymbolInfo } from '../src/lib/types.ts';
import {
  bucketRows,
  bucketTotals,
  cashView,
  equityAtOpen,
  exposureRows,
  ledgerRows,
  parseLedgerKind,
  pendingSettlements,
  positionRows,
  sectorRows,
  usedTone,
} from '../src/pages/portfolio/model.ts';

const session = new FixtureSession(7);
const snap = session.account.snapshot();
const ledger = session.account.ledger;

const entry = (over: Partial<LedgerEntry>): LedgerEntry => ({
  seq: 1,
  ts: '2025-01-14T15:00:00.000Z',
  kind: 'deposit',
  symbol: null,
  fill: null,
  order: null,
  d_settled: 0,
  d_unsettled: 0,
  d_reserved: 0,
  after: { settled: 0, unsettled: 0, reserved: 0 },
  settles_on: null,
  ...over,
});

describe('cash', () => {
  it('available is settled minus reserved', () => {
    expect(cashView({ settled: 1000, unsettled: 500, reserved: 300 }).available).toBe(700);
  });
  it('reads pending settlements from the snapshot and checks them against unsettled cash', () => {
    const cash = { settled: 0, unsettled: 75, reserved: 0 };
    const pending = [
      { settle_day: '2025-01-17', amount: 25 },
      { settle_day: '2025-01-16', amount: 50 },
    ];
    const r = pendingSettlements({ cash, pending_settlements: pending });
    expect(r.rows.map((x) => x.settle_day)).toEqual(['2025-01-16', '2025-01-17']);
    expect(r.total).toBe(75);
    expect(r.complete).toBe(true);
    expect(pendingSettlements({ cash: { ...cash, unsettled: 200 }, pending_settlements: pending }).complete).toBe(
      false,
    );
    expect(pendingSettlements({ cash: { ...cash, unsettled: 0 }, pending_settlements: [] })).toEqual({
      rows: [],
      total: 0,
      complete: true,
    });
  });
  it('matches the fixture snapshot, with proceeds settling the next session', () => {
    const r = pendingSettlements(snap);
    expect(r.complete).toBe(true);
    for (const row of r.rows) expect(row.settle_day > session.market.day).toBe(true);
  });
});

describe('ledger', () => {
  it('replays every fixture entry from the deposit', () => {
    const rows = ledgerRows(ledger);
    expect(rows[0]!.kind).toBe('deposit');
    expect(rows.every((r) => r.replays === true)).toBe(true);
    const last = rows.at(-1)!;
    expect(last.available).toBeCloseTo(last.after.settled - last.after.reserved, 6);
  });
  it('flags an entry that does not replay, and cannot check the first of a page', () => {
    const rows = ledgerRows([
      entry({ seq: 5, d_settled: 10, after: { settled: 110, unsettled: 0, reserved: 0 } }),
      entry({ seq: 6, kind: 'reserve', d_reserved: 20, after: { settled: 110, unsettled: 0, reserved: 25 } }),
    ]);
    expect(rows.map((r) => r.replays)).toEqual([null, false]);
  });
  it('parses kinds', () => {
    expect(parseLedgerKind('settle')).toBe('settle');
    expect(parseLedgerKind('nope')).toBeNull();
  });
});

describe('buckets', () => {
  const rows = bucketRows(snap.buckets, POLICY_DEFAULTS.buckets, 'late_morning');
  it('keeps policy order with windows and weights', () => {
    expect(rows.map((r) => r.id)).toEqual(POLICY_DEFAULTS.buckets.map((b) => b.id));
    const open = rows.find((r) => r.id === 'open')!;
    expect(open.window).toBe('09:30–10:30');
    expect(open.weightText).toBe('25/110 · 22.7%');
    expect(open.free).toBeCloseTo(open.envelope - open.used - open.reserved, 6);
  });
  it('marks current, past, later, disabled and no-entry buckets with reasons', () => {
    const by = Object.fromEntries(rows.map((r) => [r.id, r]));
    expect(by.late_morning!.status).toBe('current');
    expect(by.late_morning!.current).toBe(true);
    expect(by.open!.status).toBe('past');
    expect(by.afternoon!.status).toBe('later');
    expect(by.premarket!.status).toBe('disabled');
    expect(by.premarket!.note).toMatch(/not given to other buckets/);
    expect(by.observation!.status).toBe('no_entries');
    expect(by.power_hour!.note).toBe('No new entries after 15:40 ET.');
  });
  it('totals the envelopes as a share of equity at the open', () => {
    const t = bucketTotals(snap.buckets, equityAtOpen(snap));
    expect(t.deployable).toBeCloseTo(75 / 110, 3);
    expect(t.used).toBeCloseTo(
      snap.buckets.reduce((s, b) => s + b.used, 0),
      6,
    );
  });
  it('does not refill an envelope when a position closes', () => {
    const s = new FixtureSession(7);
    const before = s.account.snapshot().buckets.find((b) => b.id === 'open')!.used;
    const open = s.account.plans.find((p) => p.status === 'open')!;
    s.account.exit(open, 'manual', s.market.bySymbolId(open.symbol)!.last);
    const after = s.account.snapshot().buckets.find((b) => b.id === 'open')!.used;
    expect(after).toBe(before);
  });
});

describe('positions and exposure', () => {
  const symbols = new Map<number, SymbolInfo>(session.market.syms.map((x) => [x.spec.info.id, x.spec.info]));
  const pos: PositionItem = {
    symbol: session.market.syms[0]!.spec.info.id,
    ticker: session.market.syms[0]!.spec.info.ticker,
    qty: 100,
    avg_px: 10,
    cost: 1000,
    opened: '2025-01-14T14:50:00.000Z',
    plan: 1,
    bucket: 'open',
    stop_px: 9.5,
    last_px: 10.5,
    unrealized: 50,
    realized: 0,
    mfe_px: 10.8,
    mae_px: 9.8,
  };
  it('uses the plan R per share, else the stop distance', () => {
    const [a] = positionRows([pos], symbols, new Map([[1, 0.25]]), '2025-01-14T15:20:00.000Z');
    expect(a!.r_source).toBe('plan');
    expect(a!.unrealized_r).toBeCloseTo(2, 6);
    expect(a!.minutes).toBe(30);
    expect(a!.mae_r).toBeCloseTo(-0.8, 6);
    expect(a!.mfe_r).toBeCloseTo(3.2, 6);
    const [b] = positionRows([pos], symbols, new Map(), null);
    expect(b!.r_source).toBe('stop');
    expect(b!.unrealized_r).toBeCloseTo(1, 6);
    expect(b!.minutes).toBeNull();
    const [c] = positionRows([{ ...pos, stop_px: null, plan: null }], symbols, new Map(), null);
    expect(c!.unrealized_r).toBeNull();
  });
  it('measures exposure against the policy', () => {
    const rows = exposureRows(snap, POLICY_DEFAULTS);
    expect(rows.map((r) => r.id)).toEqual(['gross', 'open_risk', 'positions', 'daily_loss', 'drawdown']);
    const gross = rows[0]!;
    expect(gross.used).toBeCloseTo(snap.gross_exposure / (0.7 * snap.equity), 6);
    expect(gross.limit).toBe('70%');
    expect(exposureRows(snap, null).every((r) => r.used === null && r.limit === '—')).toBe(true);
  });
  it('groups positions by sector against the sector cap', () => {
    const rows = positionRows([pos, { ...pos, symbol: pos.symbol }], symbols, new Map(), null);
    const s = sectorRows(rows, 100_000, POLICY_DEFAULTS);
    expect(s).toHaveLength(1);
    expect(s[0]!.positions).toBe(2);
    expect(s[0]!.frac).toBeCloseTo(0.021, 6);
    expect(s[0]!.used).toBeCloseTo(0.07, 6);
  });
  it('tones usage', () => {
    expect(usedTone(null)).toBe('muted');
    expect(usedTone(0.5)).toBe('ok');
    expect(usedTone(0.85)).toBe('warn');
    expect(usedTone(1)).toBe('danger');
  });
});
