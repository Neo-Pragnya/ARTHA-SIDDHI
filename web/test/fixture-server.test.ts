import { describe, expect, it } from 'vitest';
import { Hub, type HubClient } from '../fixtures/hub.ts';
import { ROUTE_PATTERNS, route, type Variant } from '../fixtures/routes.ts';
import { FixtureSession } from '../fixtures/session.ts';
import type { Envelope, PlanTrailResponse, ScreenerSnapshot, ServerFrame, TradePlan } from '../src/lib/types.ts';

const s = new FixtureSession(7);
s.advance(60);
const get = (path: string, variant: Variant = 'typical', q = '') =>
  route(s, { method: 'GET', path, query: new URLSearchParams(q), body: undefined, variant });

describe('fixture REST surface', () => {
  it('serves every path of docs/04', () => {
    const want = [
      'GET /health',
      'GET /meta',
      'GET /metrics',
      'GET /config/defaults',
      'GET /runs',
      'POST /runs',
      'GET /runs/{run}',
      'DELETE /runs/{run}',
      'POST /runs/{run}/clock',
      'GET /runs/{run}/clock',
      'GET /runs/{run}/symbols',
      'GET /runs/{run}/symbols/{ticker}',
      'GET /runs/{run}/symbols/{ticker}/bars',
      'GET /runs/{run}/symbols/{ticker}/indicators',
      'GET /runs/{run}/symbols/{ticker}/features',
      'GET /runs/{run}/symbols/{ticker}/catalysts',
      'GET /runs/{run}/halts',
      'GET /runs/{run}/screener',
      'GET /runs/{run}/screener/history',
      'GET /runs/{run}/regime',
      'GET /runs/{run}/regime/history',
      'GET /runs/{run}/symbols/{ticker}/inference',
      'GET /runs/{run}/symbols/{ticker}/inference/history',
      'GET /runs/{run}/plans',
      'GET /runs/{run}/plans/{id}',
      'GET /runs/{run}/abstentions',
      'GET /runs/{run}/decisions',
      'GET /runs/{run}/policy',
      'POST /runs/{run}/kill-switch',
      'GET /runs/{run}/strategies',
      'POST /runs/{run}/strategies/{id}',
      'GET /runs/{run}/portfolio',
      'GET /runs/{run}/portfolio/history',
      'GET /runs/{run}/positions',
      'POST /runs/{run}/positions/{ticker}/close',
      'GET /runs/{run}/ledger',
      'GET /runs/{run}/orders',
      'GET /runs/{run}/orders/{id}',
      'POST /runs/{run}/orders',
      'POST /runs/{run}/orders/{id}/cancel',
      'GET /runs/{run}/fills',
      'GET /runs/{run}/trades',
      'GET /runs/{run}/evaluation',
      'GET /runs/{run}/evaluation/groups',
      'GET /runs/{run}/evaluation/calibration',
      'GET /runs/{run}/truth/report',
      'GET /runs/{run}/truth/symbols/{ticker}',
      'POST /backtests',
      'GET /backtests',
      'GET /backtests/{id}',
      'DELETE /backtests/{id}',
    ];
    expect(ROUTE_PATTERNS().sort()).toEqual(want.sort());
  });
  it('wraps data in the envelope with synthetic meta', () => {
    const r = get('/runs/current/screener');
    expect(r.status).toBe(200);
    const env = r.body as Envelope<ScreenerSnapshot>;
    expect(env.meta.synthetic).toBe(true);
    expect(env.data.candidates.length).toBe(40);
    expect(env.data.candidates[0]!.rank).toBe(1);
  });
  it('returns a consistent plan trail', () => {
    const plans = (get('/runs/current/plans').body as Envelope<TradePlan[]>).data;
    expect(plans.length).toBeGreaterThan(0);
    const t = (get(`/runs/current/plans/${plans[plans.length - 1]!.id}`).body as Envelope<PlanTrailResponse>).data;
    expect(t.plan.id).toBe(plans[plans.length - 1]!.id);
    for (const o of t.orders) expect(o.intent.plan).toBe(t.plan.id);
  });
  it('errors carry the docs/04 body', () => {
    const r = get('/runs/current/symbols/NOPE');
    expect(r.status).toBe(404);
    expect((r.body as { error: { code: string; request_id: string } }).error.code).toBe('not_found');
    expect(get('/nope').status).toBe(404);
    expect(get('/runs/run_other/plans').status).toBe(404);
  });
  it('honours variants', () => {
    expect(get('/runs/current/plans', 'error').status).toBe(500);
    expect(get('/runs/current/clock', 'norun').status).toBe(404);
    expect((get('/runs/current/plans', 'empty').body as Envelope<unknown[]>).data).toEqual([]);
  });
  it('validates clock commands and applies steps', () => {
    const before = s.clock().now;
    const bad = route(s, {
      method: 'POST',
      path: '/runs/current/clock',
      query: new URLSearchParams(),
      body: { action: 'warp' },
      variant: 'typical',
    });
    expect(bad.status).toBe(400);
    const r = route(s, {
      method: 'POST',
      path: '/runs/current/clock',
      query: new URLSearchParams(),
      body: { action: 'step', step: 'minute' },
      variant: 'typical',
    });
    expect(r.status).toBe(202);
    expect(r.changed).toBe(true);
    expect(Date.parse(s.clock().now ?? '') - Date.parse(before ?? '')).toBe(60_000);
  });
});

describe('fixture hub', () => {
  function client() {
    const got: ServerFrame[] = [];
    const c: HubClient = { send: (t) => got.push(JSON.parse(t)), subs: new Set() };
    return { c, got };
  }
  it('sends a fresh state on subscribe and rejects unknown channels', () => {
    let t = 0;
    const sess = new FixtureSession(7);
    const hub = new Hub(sess, () => t);
    const { c, got } = client();
    hub.clients.add(c);
    hub.receive(c, JSON.stringify({ op: 'subscribe', channels: ['clock', 'portfolio', 'bars.1m:ZMKT', 'nope'] }));
    expect(got.map((f) => ('ch' in f ? f.ch : f.type))).toEqual(['clock', 'portfolio', 'error']);
    hub.receive(c, JSON.stringify({ op: 'ping' }));
    expect(got.at(-1)).toEqual({ type: 'pong' });
    got.length = 0;
    sess.run(3);
    t += 1000;
    hub.publish(sess.drain());
    const bars = got.filter((f) => 'ch' in f && f.ch === 'bars.1m:ZMKT');
    expect(bars).toHaveLength(3);
    const seqs = bars.map((f) => ('seq' in f ? f.seq : 0));
    expect(seqs).toEqual([1, 2, 3]);
    expect(got.some((f) => 'ch' in f && f.ch === 'clock')).toBe(true);
  });
  it('throttles latest-wins channels', () => {
    let t = 0;
    const sess = new FixtureSession(7);
    const hub = new Hub(sess, () => t);
    const { c, got } = client();
    hub.clients.add(c);
    hub.receive(c, JSON.stringify({ op: 'subscribe', channels: ['portfolio'] }));
    got.length = 0;
    t = 1000;
    for (let i = 0; i < 5; i++) {
      sess.run(1);
      hub.publish(sess.drain());
      t += 50;
    }
    expect(got.filter((f) => 'ch' in f && f.ch === 'portfolio').length).toBe(1);
  });
});
