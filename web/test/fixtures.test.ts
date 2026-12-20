import { describe, expect, it } from 'vitest';
import { FixtureSession } from '../fixtures/session.ts';

describe('fixture session', () => {
  it('is deterministic for a seed', () => {
    const a = new FixtureSession(7);
    const b = new FixtureSession(7);
    expect(a.market.syms.map((s) => s.last)).toEqual(b.market.syms.map((s) => s.last));
    expect(a.account.plans.length).toBe(b.account.plans.length);
  });
  it('warms to 10:20 ET with scans, plans and a consistent account', () => {
    const s = new FixtureSession(7);
    expect(s.clock().now).toBe('2025-01-14T15:20:00.000Z');
    expect(s.clock().bucket).toBe('open');
    expect(s.lastScan?.candidates.length).toBe(40);
    expect(s.account.plans.length).toBeGreaterThan(0);
    const r = s.advance(90);
    expect(r.scan).toBe(true);
    const statuses = new Set(s.account.plans.map((p) => p.status));
    expect(statuses.size).toBeGreaterThan(2);
    const snap = s.account.snapshot();
    expect(snap.equity).toBeCloseTo(snap.cash.settled + snap.cash.unsettled + snap.gross_exposure, 1);
    const last = s.account.ledger.at(-1)!;
    expect(last.after).toEqual(snap.cash);
    for (const t of s.account.trades) expect(Number.isFinite(t.r)).toBe(true);
  });
  it('honours clock commands', () => {
    const s = new FixtureSession(7);
    const before = s.clock().now;
    s.command({ action: 'step', step: 'minute' });
    expect(Date.parse(s.clock().now ?? '') - Date.parse(before ?? '')).toBe(60_000);
    s.command({ action: 'step', step: 'scan' });
    expect((s.clock().minute_of_session ?? 0) % 5).toBe(0);
    s.command({ action: 'play', speed: 300 });
    expect(s.clock().paused).toBe(false);
    expect(s.clock().speed).toBe(300);
  });
  it('rolls to the next session after the close', () => {
    const s = new FixtureSession(7);
    s.advance(s.minutesFor('session'));
    expect(s.clock().minute_of_session).toBe(390);
    s.advance(s.minutesFor('session'));
    expect(s.clock().day).toBe('2025-01-15');
    expect(s.clock().minute_of_session).toBe(0);
    expect(s.sessionsDone).toBe(1);
    expect(s.account.positions.size).toBe(0);
  });
});
