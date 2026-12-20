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

describe('WP-46c fixture routes: cases, paging, sweeps, compare', () => {
  const s2 = new FixtureSession(7);
  s2.advance(60);
  const call = (method: string, path: string, q = '', body?: unknown) =>
    route(s2, { method, path, query: new URLSearchParams(q), body, variant: 'typical' });
  type Env = { data: unknown; meta: { total: number | null } };
  it('lists cases with offset and total, and serves a case file', () => {
    const all = call('GET', '/cases').body as Env;
    const n = (all.data as unknown[]).length;
    expect(n).toBe(10);
    expect(all.meta.total).toBe(10);
    const p = call('GET', '/cases', 'offset=8&limit=5').body as Env;
    expect((p.data as unknown[]).length).toBe(2);
    expect(p.meta.total).toBe(10);
    const one = call('GET', '/cases/fill.stop_gap').body as { data: { case: { id: string } } };
    expect(one.data.case.id).toBe('fill.stop_gap');
    expect(call('GET', '/cases/no.such_case').status).toBe(404);
  });
  it('runs a case to a result, and a deliberately failing case reports what differs', () => {
    const ok = call('POST', '/cases/fill.stop_gap/run', '', { paused: false });
    expect(ok.status).toBe(201);
    const r = (ok.body as { data: { result: { passed: boolean; expectations: { passed: boolean }[] } } }).data.result;
    expect(r.passed).toBe(true);
    const bad = (
      call('POST', '/cases/fill.limit_touched/run', '', { paused: false }).body as typeof ok.body & {
        data: { result: { passed: boolean; expectations: { passed: boolean }[] } };
      }
    ).data.result;
    expect(bad.passed).toBe(false);
    expect(bad.expectations.some((e) => !e.passed)).toBe(true);
  });
  it('pages the backtests list and keeps a total', () => {
    for (let i = 0; i < 3; i++) call('POST', '/backtests', '', { seeds: { from: 1, count: 2 }, sessions: 2 });
    const all = call('GET', '/backtests').body as Env;
    const total = all.meta.total!;
    expect(total).toBe((all.data as unknown[]).length);
    const p = call('GET', '/backtests', 'offset=1&limit=1').body as Env;
    expect((p.data as unknown[]).length).toBe(1);
    expect(p.meta.total).toBe(total);
  });
  it('a sweep answers 409 until every report is done, then one row per grid point', () => {
    const made = call('POST', '/backtests', '', {
      seeds: { from: 1, count: 2 },
      sessions: 2,
      sweep: { 'strategies.orb_long.params.target_r': [1.5, 2.5] },
    });
    expect(made.status).toBe(202);
    const { sweep_id, report_ids } = (made.body as { data: { sweep_id: string; report_ids: string[] } }).data;
    expect(report_ids.length).toBe(2);
    let r = call('GET', `/backtests/sweeps/${sweep_id}`);
    for (let i = 0; i < 50 && r.status === 409; i++) r = call('GET', `/backtests/sweeps/${sweep_id}`);
    expect(r.status).toBe(200);
    const sw = (r.body as { data: { points: { trials: number }[] } }).data;
    expect(sw.points.length).toBe(2);
    expect(sw.points.every((p) => p.trials >= 2)).toBe(true);
    const tooBig = call('POST', '/backtests', '', {
      seeds: { from: 1, count: 1 },
      sessions: 1,
      sweep: { a: [1, 2, 3, 4, 5, 6, 7, 8, 9], b: [1, 2, 3, 4, 5, 6, 7, 8] },
    });
    expect(tooBig.status).toBe(422);
  });
  it('compares two reports by seed and refuses unpaired seeds unless asked', () => {
    const a = (
      call('POST', '/backtests', '', { seeds: { from: 1, count: 2 }, sessions: 2 }).body as {
        data: { report_id: string };
      }
    ).data.report_id;
    const b = (
      call('POST', '/backtests', '', { seeds: { from: 1, count: 2 }, sessions: 2 }).body as {
        data: { report_id: string };
      }
    ).data.report_id;
    const c = (
      call('POST', '/backtests', '', { seeds: { from: 5, count: 2 }, sessions: 2 }).body as {
        data: { report_id: string };
      }
    ).data.report_id;
    let r = call('GET', '/backtests/compare', `a=${a}&b=${b}`);
    for (let i = 0; i < 50 && r.status === 409; i++) r = call('GET', '/backtests/compare', `a=${a}&b=${b}`);
    expect(r.status).toBe(200);
    expect((r.body as { data: { paired: boolean } }).data.paired).toBe(true);
    let u = call('GET', '/backtests/compare', `a=${a}&b=${c}`);
    for (let i = 0; i < 50 && u.status === 409; i++) u = call('GET', '/backtests/compare', `a=${a}&b=${c}`);
    expect(u.status).toBe(422);
    const up = call('GET', '/backtests/compare', `a=${a}&b=${c}&unpaired=true`);
    expect(up.status).toBe(200);
    expect((up.body as { data: { paired: boolean } }).data.paired).toBe(false);
  });
  it('serves the settable keys', () => {
    const k = (call('GET', '/config/keys').body as { data: { key: string }[] }).data;
    expect(k.some((x) => x.key === 'strategies.orb_long.params.target_r')).toBe(true);
  });
});
