/**
 * The fixture WebSocket hub (docs/04 §9): per-client subscriptions, one increasing `seq` per channel, a fresh state
 * on subscribe for data channels, throttled "latest wins" channels (clock 10/s, portfolio and quotes 4/s, symbol
 * 2/s), every completed bar and every ids notification delivered, heartbeat every 15 s. Transport-free: the plugin
 * gives it `send` functions, tests give it arrays.
 */

import { toTs } from '../src/lib/time.ts';
import type { Channel, ClientFrame, ServerFrame, Timeframe } from '../src/lib/types.ts';
import type { FixtureSession, StepReport } from './session.ts';

export interface HubClient {
  send(text: string): void;
  subs: Set<string>;
}

const STATIC = new Set([
  'clock',
  'portfolio',
  'quotes',
  'screener',
  'regime',
  'alerts',
  'plans',
  'orders',
  'decisions',
  'trades',
]);
const THROTTLE_MS: Record<string, number> = { clock: 100, portfolio: 250, quotes: 250, symbol: 500 };

export function validChannel(ch: string, s: FixtureSession): boolean {
  if (STATIC.has(ch)) return true;
  const bars = /^bars\.(1m|5m|15m|1d):([A-Z]+)$/.exec(ch);
  if (bars) return !!s.market.byTicker(bars[2]!);
  const sym = /^symbol:([A-Z]+)$/.exec(ch);
  return !!sym && !!s.market.byTicker(sym[1]!);
}

export class Hub {
  readonly clients = new Set<HubClient>();
  private seq = new Map<string, number>();
  private lastSent = new Map<string, number>();
  private dirty = new Set<string>();

  constructor(
    private readonly s: FixtureSession,
    private readonly now: () => number = Date.now,
  ) {}

  private next(ch: string): number {
    const n = (this.seq.get(ch) ?? 0) + 1;
    this.seq.set(ch, n);
    return n;
  }

  /** The current payload of a data channel, or null for ids channels. */
  private payload(ch: string): ServerFrame | null {
    const s = this.s;
    const seq = 0;
    if (ch === 'clock') return { ch, type: 'state', seq, data: s.clock() };
    if (ch === 'portfolio') return { ch, type: 'snapshot', seq, data: s.account.snapshot() };
    if (ch === 'screener') return s.lastScan ? { ch, type: 'snapshot', seq, data: s.lastScan } : null;
    if (ch === 'regime') return { ch, type: 'state', seq, data: s.market.regime() };
    if (ch === 'quotes')
      return {
        ch,
        type: 'delta',
        seq,
        data: {
          t: toTs(s.market.now),
          rows: s.market.syms.map((x) => {
            const f = s.lastScan?.candidates.find((c) => c.symbol === x.spec.info.id);
            return [x.spec.info.ticker, x.last, x.last / x.prevClose - 1, f?.rvol ?? null];
          }),
        },
      };
    const sym = /^symbol:([A-Z]+)$/.exec(ch);
    if (sym) {
      const x = s.market.byTicker(sym[1]!);
      if (!x) return null;
      return {
        ch: ch as `symbol:${string}`,
        type: 'state',
        seq,
        data: { features: s.market.features(x.spec.info.id), inference: s.market.inference(x.spec.info.id) },
      };
    }
    return null;
  }

  private sendTo(c: HubClient, frame: ServerFrame): void {
    c.send(JSON.stringify(frame));
  }

  private broadcast(ch: string, frame: ServerFrame): void {
    const withSeq = 'ch' in frame ? { ...frame, seq: this.next(ch) } : frame;
    for (const c of this.clients) if (c.subs.has(ch)) this.sendTo(c, withSeq as ServerFrame);
  }

  private subscribed(ch: string): boolean {
    for (const c of this.clients) if (c.subs.has(ch)) return true;
    return false;
  }

  /** Handles one client frame. */
  receive(c: HubClient, text: string): void {
    let f: ClientFrame;
    try {
      f = JSON.parse(text) as ClientFrame;
    } catch {
      this.sendTo(c, { type: 'error', data: { code: 'bad_frame' } });
      return;
    }
    if (f.op === 'ping') {
      this.sendTo(c, { type: 'pong' });
      return;
    }
    if (f.op === 'unsubscribe') {
      for (const ch of f.channels) c.subs.delete(ch);
      return;
    }
    if (f.op === 'subscribe') {
      for (const ch of f.channels as Channel[]) {
        if (!validChannel(ch, this.s)) {
          this.sendTo(c, { type: 'error', data: { code: 'unknown_channel', channel: ch } });
          continue;
        }
        c.subs.add(ch);
        const p = this.payload(ch);
        // A fresh state: a new seq on the shared counter, sent to this client only.
        if (p && 'ch' in p) this.sendTo(c, { ...p, seq: this.next(ch) } as ServerFrame);
      }
    }
  }

  /** Applies a step report: bars and ids at once, throttled channels marked dirty. */
  publish(r: StepReport): void {
    const s = this.s;
    if (r.minutes > 0) {
      for (const ch of ['clock', 'portfolio', 'quotes', 'regime']) this.dirty.add(ch);
      for (const c of this.clients) for (const ch of c.subs) if (ch.startsWith('symbol:')) this.dirty.add(ch);
      const bars = new Set<string>();
      for (const c of this.clients) for (const ch of c.subs) if (ch.startsWith('bars.')) bars.add(ch);
      for (const ch of bars) {
        const m = /^bars\.(1m|5m|15m|1d):([A-Z]+)$/.exec(ch)!;
        const x = s.market.byTicker(m[2]!);
        if (!x || m[1] === '1d') continue;
        const tf = m[1] as Timeframe;
        const k = tf === '1m' ? r.minutes : Math.floor(r.minutes / (tf === '5m' ? 5 : 15)) + 1;
        const recent = s.market.bars(x.spec.info.id, tf, Math.min(k, 60));
        for (const b of recent)
          this.broadcast(ch, { ch: ch as `bars.${Timeframe}:${string}`, type: 'bar', seq: 0, data: b });
      }
    }
    if (r.scan && s.lastScan)
      this.broadcast('screener', { ch: 'screener', type: 'snapshot', seq: 0, data: s.lastScan });
    const ids: [Channel & ('plans' | 'orders' | 'decisions' | 'trades'), Set<number>][] = [
      ['plans', r.changes.plans],
      ['orders', r.changes.orders],
      ['decisions', r.changes.decisions],
      ['trades', r.changes.trades],
    ];
    for (const [ch, set] of ids)
      if (set.size > 0) {
        this.broadcast(ch, { ch, type: 'changed', seq: 0, data: { ids: [...set].sort((a, b) => a - b) } });
        if (ch === 'orders') this.dirty.add('portfolio');
      }
    for (const a of r.alerts) this.broadcast('alerts', { ch: 'alerts', type: 'alert', seq: 0, data: a });
    this.flush();
  }

  /** Sends dirty throttled channels whose interval has passed (call on every tick). */
  flush(): void {
    const t = this.now();
    for (const ch of [...this.dirty]) {
      const key = ch.startsWith('symbol:') ? 'symbol' : ch;
      if (t - (this.lastSent.get(ch) ?? 0) < (THROTTLE_MS[key] ?? 0)) continue;
      this.dirty.delete(ch);
      if (!this.subscribed(ch)) continue;
      const p = this.payload(ch);
      if (p) {
        this.broadcast(ch, p);
        this.lastSent.set(ch, t);
      }
    }
  }

  /** Marks a throttled channel for sending (e.g. the clock after a command). */
  touch(ch: string): void {
    this.dirty.add(ch);
    this.flush();
  }

  heartbeat(): void {
    for (const c of this.clients) this.sendTo(c, { type: 'heartbeat', data: { t: new Date().toISOString() } });
  }
}
