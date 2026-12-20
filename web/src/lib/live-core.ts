/**
 * The pure parts of the live layer (docs/12 §5, docs/04 §9), free of browser globals so they run under Vitest:
 * the keyed store with a once-per-frame notifier, per-channel sequencing, subscription reference counting, the
 * invalidation coalescer, the reconnect schedule and the connection state machine. `lib/live.ts` wires them to the
 * real WebSocket, `requestAnimationFrame`, `document.hidden` and TanStack Query.
 */
import { ALERTS_STATE_KEY, barsOf } from './adapt/live.ts';
import type { Channel, ChannelFrame, ClientFrame, IdsChannel, ServerFrame } from './types.ts';

// ─────────────────────────── store ───────────────────────────

export interface FrameScheduler {
  /** Runs `cb` before the next paint (requestAnimationFrame in the browser). */
  schedule(cb: () => void): void;
  /** True while the page is hidden: the store keeps updating but does not notify. */
  hidden(): boolean;
}

/**
 * A mutable store outside React keyed by channel (and `quote:{ticker}` per symbol). Writes mark keys dirty; at most
 * one notification pass runs per frame and only listeners of dirty keys are called. While hidden, nothing is
 * notified; `resume()` notifies every key that changed meanwhile, once.
 */
export class LiveStore {
  private values = new Map<string, unknown>();
  private listeners = new Map<string, Set<() => void>>();
  private dirty = new Set<string>();
  private scheduled = false;
  constructor(private readonly scheduler: FrameScheduler) {}

  get<T>(key: string): T | undefined {
    return this.values.get(key) as T | undefined;
  }

  set(key: string, value: unknown): void {
    this.values.set(key, value);
    this.dirty.add(key);
    this.request();
  }

  delete(key: string): void {
    if (this.values.delete(key)) {
      this.dirty.add(key);
      this.request();
    }
  }

  subscribe(key: string, listener: () => void): () => void {
    let set = this.listeners.get(key);
    if (!set) {
      set = new Set();
      this.listeners.set(key, set);
    }
    set.add(listener);
    return () => {
      set.delete(listener);
      if (set.size === 0) this.listeners.delete(key);
    };
  }

  /** Notifies listeners of every dirty key now (normally called by the scheduler). */
  flush(): void {
    this.scheduled = false;
    if (this.scheduler.hidden()) return;
    const keys = [...this.dirty];
    this.dirty.clear();
    for (const k of keys) for (const l of this.listeners.get(k) ?? []) l();
  }

  /** Call when the page becomes visible again. */
  resume(): void {
    if (this.dirty.size > 0) this.request();
  }

  pendingKeys(): string[] {
    return [...this.dirty];
  }

  private request(): void {
    if (this.scheduled || this.scheduler.hidden()) return;
    this.scheduled = true;
    this.scheduler.schedule(() => this.flush());
  }
}

/** Store key of one symbol's latest compact quote row. */
export const quoteKey = (ticker: string) => `quote:${ticker}`;

// ─────────────────────────── sequencing ───────────────────────────

export type SeqVerdict = 'ok' | 'gap' | 'duplicate';

/** Per-channel `seq` tracking. The first frame after a (re)subscribe sets the baseline. */
export class Sequencer {
  private last = new Map<string, number>();
  accept(ch: string, seq: number): SeqVerdict {
    const prev = this.last.get(ch);
    if (prev === undefined) {
      this.last.set(ch, seq);
      return 'ok';
    }
    if (seq <= prev) return 'duplicate';
    if (seq !== prev + 1) return 'gap';
    this.last.set(ch, seq);
    return 'ok';
  }
  reset(ch?: string): void {
    if (ch === undefined) this.last.clear();
    else this.last.delete(ch);
  }
}

// ─────────────────────────── reference counting ───────────────────────────

/** Counts subscribers per channel; reports which channels newly need a subscribe or unsubscribe frame. */
export class RefCounter {
  private counts = new Map<Channel, number>();
  add(channels: readonly Channel[]): Channel[] {
    const fresh: Channel[] = [];
    for (const c of channels) {
      const n = this.counts.get(c) ?? 0;
      this.counts.set(c, n + 1);
      if (n === 0) fresh.push(c);
    }
    return fresh;
  }
  remove(channels: readonly Channel[]): Channel[] {
    const gone: Channel[] = [];
    for (const c of channels) {
      const n = this.counts.get(c) ?? 0;
      if (n <= 1) {
        if (n === 1) gone.push(c);
        this.counts.delete(c);
      } else this.counts.set(c, n - 1);
    }
    return gone;
  }
  active(): Channel[] {
    return [...this.counts.keys()];
  }
  count(c: Channel): number {
    return this.counts.get(c) ?? 0;
  }
}

// ─────────────────────────── invalidation ───────────────────────────

export const IDS_CHANNELS: readonly IdsChannel[] = ['plans', 'orders', 'decisions', 'trades'];
export const isIdsChannel = (ch: string): ch is IdsChannel => (IDS_CHANNELS as readonly string[]).includes(ch);

/**
 * docs/12 §5.3: which query resources (the second element of a run-scoped key, `lib/keys.ts`) an ids channel
 * invalidates.
 */
export const INVALIDATIONS: Record<IdsChannel, readonly string[]> = {
  plans: ['plans', 'plan', 'abstentions'],
  orders: ['orders', 'order', 'fills', 'positions', 'ledger', 'plan'],
  decisions: ['decisions', 'plan'],
  trades: ['trades', 'evaluation', 'evaluation-groups', 'calibration', 'plan', 'positions'],
};

/** The union of resources to invalidate for a set of ids channels. */
export function resourcesFor(channels: Iterable<IdsChannel>): string[] {
  const out = new Set<string>();
  for (const c of channels) for (const r of INVALIDATIONS[c]) out.add(r);
  return [...out].sort();
}

export interface Timers {
  setTimeout(cb: () => void, ms: number): unknown;
  clearTimeout(handle: unknown): void;
}

/** Gathers keys that arrive within `windowMs` of the first and delivers them in one call. */
export class Coalescer<K> {
  private pending = new Set<K>();
  private handle: unknown = null;
  constructor(
    private readonly timers: Timers,
    private readonly deliver: (keys: K[]) => void,
    private readonly windowMs = 250,
  ) {}
  add(key: K): void {
    this.pending.add(key);
    if (this.handle === null) this.handle = this.timers.setTimeout(() => this.fire(), this.windowMs);
  }
  fire(): void {
    if (this.handle !== null) this.timers.clearTimeout(this.handle);
    this.handle = null;
    const keys = [...this.pending];
    this.pending.clear();
    if (keys.length > 0) this.deliver(keys);
  }
}

// ─────────────────────────── reconnect schedule ───────────────────────────

/** Delay before reconnect attempt `attempt` (0-based): exponential from 500 ms, capped at 15 s, with 50–100 % jitter. */
export function backoffDelay(attempt: number, random: () => number = Math.random, base = 500, max = 15_000): number {
  const ceiling = Math.min(max, base * 2 ** Math.max(0, attempt));
  return Math.round(ceiling * (0.5 + 0.5 * random()));
}

export const HEARTBEAT_MS = 15_000;
export const SILENCE_MS = 30_000;

// ─────────────────────────── applying frames ───────────────────────────

/**
 * Writes a data frame into the store; returns the ids channel when the frame is an ids notification (a `changed`
 * frame, or the empty `snapshot` sent on subscribe, after which the client refetches). A `bars.*` key holds the
 * latest completed bar, whether it came alone or in the subscribe snapshot; the `alerts` subscribe snapshot (run
 * status and kill state) is kept under its own key so the `alerts` key always holds an alert.
 */
export function applyFrame(store: LiveStore, frame: ChannelFrame): IdsChannel | null {
  if (isIdsChannel(frame.ch)) return frame.ch;
  if (frame.ch === 'quotes' && frame.type === 'delta') {
    for (const row of frame.data.rows) store.set(quoteKey(row[0]), row);
    store.set('quotes', frame.data);
    return null;
  }
  if (frame.ch.startsWith('bars.')) {
    const last = barsOf(frame).at(-1);
    if (last) store.set(frame.ch, last);
    return null;
  }
  if (frame.ch === 'alerts' && frame.type === 'snapshot') {
    store.set(ALERTS_STATE_KEY, frame.data);
    return null;
  }
  store.set(frame.ch, frame.data);
  return null;
}

// ─────────────────────────── connection ───────────────────────────

export interface SocketLike {
  send(data: string): void;
  close(): void;
  onopen: (() => void) | null;
  onclose: (() => void) | null;
  onmessage: ((ev: { data: unknown }) => void) | null;
  onerror: (() => void) | null;
}

export type LiveStatus = 'idle' | 'connecting' | 'open' | 'reconnecting';

export interface ConnectionDeps {
  url: string;
  createSocket(url: string): SocketLike;
  timers: Timers;
  random?: () => number;
  /** Every accepted channel frame, in order. */
  onFrame(frame: ChannelFrame): void;
  /** Called after a reconnect (not the first open): ids-channel data may have been missed. */
  onReconnected?(): void;
  onStatus?(s: LiveStatus): void;
  /** Called when a sequence gap forces a resubscribe (for the status line). */
  onGap?(ch: string): void;
}

/**
 * One WebSocket, multiplexed by channel. Subscriptions are reference counted; the socket opens on the first
 * subscription. On close or 30 s of silence it reconnects with backoff and resubscribes every active channel. A
 * `seq` gap on a channel resubscribes that channel (the server then sends a fresh state or snapshot).
 */
export class LiveConnection {
  private socket: SocketLike | null = null;
  private refs = new RefCounter();
  private seq = new Sequencer();
  private attempt = 0;
  private opened = false;
  private reconnectHandle: unknown = null;
  private heartbeatHandle: unknown = null;
  private silenceHandle: unknown = null;
  private stopped = false;
  status: LiveStatus = 'idle';

  constructor(private readonly deps: ConnectionDeps) {}

  subscribe(channels: readonly Channel[]): () => void {
    const fresh = this.refs.add(channels);
    if (!this.socket && this.reconnectHandle === null) this.connect();
    else if (fresh.length > 0 && this.status === 'open') this.send({ op: 'subscribe', channels: fresh });
    let done = false;
    return () => {
      if (done) return;
      done = true;
      const gone = this.refs.remove(channels);
      for (const c of gone) this.seq.reset(c);
      if (gone.length > 0 && this.status === 'open') this.send({ op: 'unsubscribe', channels: gone });
    };
  }

  activeChannels(): Channel[] {
    return this.refs.active();
  }

  /** Closes for good (tests, hot reload). */
  stop(): void {
    this.stopped = true;
    this.clearTimers();
    if (this.reconnectHandle !== null) this.deps.timers.clearTimeout(this.reconnectHandle);
    this.reconnectHandle = null;
    const s = this.socket;
    this.socket = null;
    s?.close();
    this.setStatus('idle');
  }

  private connect(): void {
    if (this.stopped) return;
    this.reconnectHandle = null;
    this.setStatus(this.opened ? 'reconnecting' : 'connecting');
    const s = this.deps.createSocket(this.deps.url);
    this.socket = s;
    s.onopen = () => this.handleOpen();
    s.onmessage = (ev) => this.handleMessage(ev.data);
    s.onclose = () => this.handleClose(s);
    s.onerror = () => s.close();
  }

  private handleOpen(): void {
    const reconnect = this.opened;
    this.opened = true;
    this.attempt = 0;
    this.seq.reset();
    this.setStatus('open');
    const channels = this.refs.active();
    if (channels.length > 0) this.send({ op: 'subscribe', channels });
    this.armHeartbeat();
    this.armSilence();
    if (reconnect) this.deps.onReconnected?.();
  }

  private handleMessage(raw: unknown): void {
    this.armSilence();
    let frame: ServerFrame;
    try {
      frame = JSON.parse(String(raw)) as ServerFrame;
    } catch {
      return;
    }
    if (!('ch' in frame)) return;
    const verdict = this.seq.accept(frame.ch, frame.seq);
    if (verdict === 'duplicate') return;
    if (verdict === 'gap') {
      this.seq.reset(frame.ch);
      this.deps.onGap?.(frame.ch);
      this.send({ op: 'subscribe', channels: [frame.ch as Channel] });
      return;
    }
    this.deps.onFrame(frame);
  }

  private handleClose(s: SocketLike): void {
    if (this.socket !== s) return;
    this.socket = null;
    this.clearTimers();
    if (this.stopped) return;
    this.setStatus('reconnecting');
    const delay = backoffDelay(this.attempt++, this.deps.random);
    this.reconnectHandle = this.deps.timers.setTimeout(() => this.connect(), delay);
  }

  private armHeartbeat(): void {
    if (this.heartbeatHandle !== null) this.deps.timers.clearTimeout(this.heartbeatHandle);
    this.heartbeatHandle = this.deps.timers.setTimeout(() => {
      this.send({ op: 'ping' });
      this.armHeartbeat();
    }, HEARTBEAT_MS);
  }

  private armSilence(): void {
    if (this.silenceHandle !== null) this.deps.timers.clearTimeout(this.silenceHandle);
    this.silenceHandle = this.deps.timers.setTimeout(() => this.socket?.close(), SILENCE_MS);
  }

  private clearTimers(): void {
    for (const h of [this.heartbeatHandle, this.silenceHandle]) if (h !== null) this.deps.timers.clearTimeout(h);
    this.heartbeatHandle = null;
    this.silenceHandle = null;
  }

  private send(frame: ClientFrame): void {
    try {
      this.socket?.send(JSON.stringify(frame));
    } catch {
      // A socket that is closing drops the frame; the reconnect resubscribes everything.
    }
  }

  private setStatus(s: LiveStatus): void {
    if (this.status === s) return;
    this.status = s;
    this.deps.onStatus?.(s);
  }
}
