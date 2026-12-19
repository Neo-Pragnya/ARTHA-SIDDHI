import { describe, expect, it } from 'vitest';
import {
  applyFrame,
  backoffDelay,
  Coalescer,
  INVALIDATIONS,
  LiveConnection,
  LiveStore,
  quoteKey,
  RefCounter,
  resourcesFor,
  Sequencer,
  SILENCE_MS,
  type SocketLike,
  type Timers,
} from '../src/lib/live-core.ts';
import type { ChannelFrame } from '../src/lib/types.ts';

/** Manual frame scheduler and timers. */
function harness() {
  let queued: (() => void)[] = [];
  let hidden = false;
  const scheduler = {
    schedule: (cb: () => void) => queued.push(cb),
    hidden: () => hidden,
  };
  const frame = () => {
    const q = queued;
    queued = [];
    for (const cb of q) cb();
  };
  let now = 0;
  let id = 0;
  const pending = new Map<number, { at: number; cb: () => void }>();
  const timers: Timers = {
    setTimeout: (cb, ms) => {
      pending.set(++id, { at: now + ms, cb });
      return id;
    },
    clearTimeout: (h) => {
      pending.delete(h as number);
    },
  };
  const advance = (ms: number) => {
    const end = now + ms;
    for (;;) {
      const next = [...pending.entries()].sort((a, b) => a[1].at - b[1].at)[0];
      if (!next || next[1].at > end) break;
      pending.delete(next[0]);
      now = next[1].at;
      next[1].cb();
    }
    now = end;
  };
  return { scheduler, frame, timers, advance, setHidden: (h: boolean) => (hidden = h), queued: () => queued.length };
}

describe('LiveStore', () => {
  it('notifies once per frame, only for changed keys', () => {
    const h = harness();
    const s = new LiveStore(h.scheduler);
    let a = 0;
    let b = 0;
    s.subscribe('a', () => a++);
    s.subscribe('b', () => b++);
    s.set('a', 1);
    s.set('a', 2);
    s.set('a', 3);
    expect(h.queued()).toBe(1);
    expect(a).toBe(0);
    h.frame();
    expect(a).toBe(1);
    expect(b).toBe(0);
    expect(s.get('a')).toBe(3);
  });
  it('pauses while hidden and renders once on return', () => {
    const h = harness();
    const s = new LiveStore(h.scheduler);
    let n = 0;
    s.subscribe('clock', () => n++);
    h.setHidden(true);
    for (let i = 0; i < 10; i++) s.set('clock', i);
    expect(h.queued()).toBe(0);
    expect(s.get('clock')).toBe(9);
    h.setHidden(false);
    s.resume();
    h.frame();
    expect(n).toBe(1);
  });
  it('unsubscribe stops notifications', () => {
    const h = harness();
    const s = new LiveStore(h.scheduler);
    let n = 0;
    const off = s.subscribe('x', () => n++);
    off();
    s.set('x', 1);
    h.frame();
    expect(n).toBe(0);
  });
});

describe('Sequencer', () => {
  it('accepts consecutive, drops duplicates, flags gaps', () => {
    const q = new Sequencer();
    expect(q.accept('clock', 10)).toBe('ok');
    expect(q.accept('clock', 11)).toBe('ok');
    expect(q.accept('clock', 11)).toBe('duplicate');
    expect(q.accept('clock', 9)).toBe('duplicate');
    expect(q.accept('clock', 13)).toBe('gap');
    expect(q.accept('plans', 1)).toBe('ok');
    q.reset('clock');
    expect(q.accept('clock', 50)).toBe('ok');
  });
});

describe('RefCounter', () => {
  it('reports first subscriber and last unsubscriber', () => {
    const r = new RefCounter();
    expect(r.add(['clock', 'plans'])).toEqual(['clock', 'plans']);
    expect(r.add(['clock'])).toEqual([]);
    expect(r.remove(['clock'])).toEqual([]);
    expect(r.remove(['clock'])).toEqual(['clock']);
    expect(r.remove(['clock'])).toEqual([]);
    expect(r.active()).toEqual(['plans']);
  });
});

describe('invalidation', () => {
  it('maps every ids channel and unions resources', () => {
    expect(Object.keys(INVALIDATIONS).sort()).toEqual(['decisions', 'orders', 'plans', 'trades']);
    expect(resourcesFor(['plans', 'decisions'])).toEqual(['abstentions', 'decisions', 'plan', 'plans']);
  });
  it('coalesces arrivals within 250 ms into one delivery', () => {
    const h = harness();
    const got: string[][] = [];
    const c = new Coalescer<string>(h.timers, (k) => got.push(k));
    c.add('plans');
    h.advance(100);
    c.add('orders');
    c.add('plans');
    h.advance(149);
    expect(got).toEqual([]);
    h.advance(1);
    expect(got).toEqual([['plans', 'orders']]);
    c.add('trades');
    h.advance(250);
    expect(got).toHaveLength(2);
  });
});

describe('backoff', () => {
  it('grows exponentially to a cap with jitter', () => {
    expect(backoffDelay(0, () => 1)).toBe(500);
    expect(backoffDelay(0, () => 0)).toBe(250);
    expect(backoffDelay(3, () => 1)).toBe(4000);
    expect(backoffDelay(10, () => 1)).toBe(15000);
    expect(backoffDelay(10, () => 0)).toBe(7500);
  });
});

describe('applyFrame', () => {
  it('writes data channels and splits quotes per symbol', () => {
    const h = harness();
    const s = new LiveStore(h.scheduler);
    const q: ChannelFrame = {
      ch: 'quotes',
      type: 'delta',
      seq: 1,
      data: { t: 't', rows: [['ZABC', 12.3, 0.02, 1.5]] },
    };
    expect(applyFrame(s, q)).toBeNull();
    expect(s.get(quoteKey('ZABC'))).toEqual(['ZABC', 12.3, 0.02, 1.5]);
    expect(applyFrame(s, { ch: 'plans', type: 'changed', seq: 1, data: { ids: [1] } })).toBe('plans');
  });
});

class FakeSocket implements SocketLike {
  sent: unknown[] = [];
  closed = false;
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onerror: (() => void) | null = null;
  send(d: string) {
    this.sent.push(JSON.parse(d));
  }
  close() {
    if (this.closed) return;
    this.closed = true;
    this.onclose?.();
  }
  push(frame: unknown) {
    this.onmessage?.({ data: JSON.stringify(frame) });
  }
}

describe('LiveConnection', () => {
  function setup() {
    const h = harness();
    const sockets: FakeSocket[] = [];
    const frames: ChannelFrame[] = [];
    let reconnected = 0;
    const conn = new LiveConnection({
      url: 'ws://x/ws',
      createSocket: () => {
        const s = new FakeSocket();
        sockets.push(s);
        return s;
      },
      timers: h.timers,
      random: () => 1,
      onFrame: (f) => frames.push(f),
      onReconnected: () => reconnected++,
    });
    return { h, sockets, frames, conn, reconnected: () => reconnected };
  }

  it('opens on first subscribe and sends one subscribe frame', () => {
    const { sockets, conn } = setup();
    const off1 = conn.subscribe(['clock', 'portfolio']);
    conn.subscribe(['clock']);
    expect(sockets).toHaveLength(1);
    sockets[0]!.onopen?.();
    expect(sockets[0]!.sent).toEqual([{ op: 'subscribe', channels: ['clock', 'portfolio'] }]);
    off1();
    expect(sockets[0]!.sent.at(-1)).toEqual({ op: 'unsubscribe', channels: ['portfolio'] });
  });

  it('resubscribes one channel on a sequence gap', () => {
    const { sockets, conn, frames } = setup();
    conn.subscribe(['plans']);
    const s = sockets[0]!;
    s.onopen?.();
    s.push({ ch: 'plans', type: 'changed', seq: 1, data: { ids: [1] } });
    s.push({ ch: 'plans', type: 'changed', seq: 2, data: { ids: [2] } });
    s.push({ ch: 'plans', type: 'changed', seq: 2, data: { ids: [2] } });
    s.push({ ch: 'plans', type: 'changed', seq: 5, data: { ids: [5] } });
    expect(frames.map((f) => f.seq)).toEqual([1, 2]);
    expect(s.sent.at(-1)).toEqual({ op: 'subscribe', channels: ['plans'] });
    s.push({ ch: 'plans', type: 'changed', seq: 9, data: { ids: [9] } });
    expect(frames.map((f) => f.seq)).toEqual([1, 2, 9]);
  });

  it('reconnects with backoff after close and after 30 s of silence, resubscribing everything', () => {
    const { h, sockets, conn, reconnected } = setup();
    conn.subscribe(['clock', 'orders']);
    sockets[0]!.onopen?.();
    sockets[0]!.close();
    expect(conn.status).toBe('reconnecting');
    h.advance(499);
    expect(sockets).toHaveLength(1);
    h.advance(1);
    expect(sockets).toHaveLength(2);
    sockets[1]!.onopen?.();
    expect(sockets[1]!.sent[0]).toEqual({ op: 'subscribe', channels: ['clock', 'orders'] });
    expect(reconnected()).toBe(1);
    h.advance(SILENCE_MS);
    expect(sockets[1]!.closed).toBe(true);
    expect(sockets[1]!.sent).toContainEqual({ op: 'ping' });
  });

  it('heartbeat traffic keeps the socket alive', () => {
    const { h, sockets, conn } = setup();
    conn.subscribe(['clock']);
    const s = sockets[0]!;
    s.onopen?.();
    for (let i = 0; i < 5; i++) {
      h.advance(20_000);
      s.push({ type: 'heartbeat' });
    }
    expect(s.closed).toBe(false);
  });

  it('stop closes without reconnecting', () => {
    const { h, sockets, conn } = setup();
    conn.subscribe(['clock']);
    sockets[0]!.onopen?.();
    conn.stop();
    h.advance(60_000);
    expect(sockets).toHaveLength(1);
    expect(conn.status).toBe('idle');
  });
});
