/**
 * The live layer in the browser (docs/12 §5): one WebSocket at `/ws`, a store outside React notified at most once
 * per animation frame, `useLive` built on `useSyncExternalStore`, and ids channels turned into coalesced query
 * invalidations. The logic lives in `live-core.ts`; this module only binds it to browser globals.
 *
 * Store keys: the channel name (`clock`, `portfolio`, `screener`, `regime`, `alerts`, `quotes`, `bars.1m:ZABC`,
 * `symbol:ZABC`) holds the latest payload; `quote:ZABC` holds one symbol's latest `[ticker, last, change_pct, rvol]`.
 */
import type { QueryClient } from '@tanstack/react-query';
import { useEffect, useSyncExternalStore } from 'react';
import {
  applyFrame,
  Coalescer,
  type FrameScheduler,
  IDS_CHANNELS,
  isIdsChannel,
  LiveConnection,
  type LiveStatus,
  LiveStore,
  resourcesFor,
} from './live-core.ts';
import type { Channel, ChannelFrame, IdsChannel } from './types.ts';

export { INVALIDATIONS, quoteKey } from './live-core.ts';

const browser = typeof window !== 'undefined';

const scheduler: FrameScheduler = {
  schedule: (cb) => (browser ? requestAnimationFrame(cb) : setTimeout(cb, 16)),
  hidden: () => browser && document.hidden,
};

/** The one live store of the page. */
export const liveStore = new LiveStore(scheduler);

let queryClient: QueryClient | null = null;
const timers = {
  setTimeout: (cb: () => void, ms: number) => setTimeout(cb, ms),
  clearTimeout: (h: unknown) => clearTimeout(h as ReturnType<typeof setTimeout>),
};

const invalidator = new Coalescer<IdsChannel>(timers, (channels) => {
  const resources = new Set(resourcesFor(channels));
  void queryClient?.invalidateQueries({
    predicate: (q) => typeof q.queryKey[1] === 'string' && resources.has(q.queryKey[1]),
  });
});

/** Imperative listeners per channel (charts call `series.update(bar)` from here, never through React state). */
const frameListeners = new Map<string, Set<(frame: ChannelFrame) => void>>();

const statusListeners = new Set<() => void>();
let gapCount = 0;

const connection = new LiveConnection({
  url: browser ? `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws` : 'ws://127.0.0.1/ws',
  createSocket: (url) => new WebSocket(url) as never,
  timers,
  onFrame: (frame) => {
    const ids = applyFrame(liveStore, frame);
    if (ids) invalidator.add(ids);
    for (const l of frameListeners.get(frame.ch) ?? []) l(frame);
  },
  onReconnected: () => {
    for (const c of IDS_CHANNELS) invalidator.add(c);
  },
  onStatus: (s) => {
    liveStore.set('live:status', s);
    for (const l of statusListeners) l();
  },
  onGap: (ch) => {
    gapCount++;
    // The resubscribe answers with a fresh snapshot, but it repeats the channel's current seq and can be dropped
    // as a duplicate if a newer frame overtakes it; refetch ids channels now rather than rely on it.
    if (isIdsChannel(ch)) invalidator.add(ch);
  },
});

if (browser) {
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) liveStore.resume();
  });
}

/** Gives the live layer the query client it invalidates (called once from main.tsx). */
export function bindQueryClient(qc: QueryClient): void {
  queryClient = qc;
}

/** Subscribes to channels for as long as the component is mounted (reference counted across components). */
export function useChannels(channels: readonly Channel[]): void {
  const key = channels.join('|');
  useEffect(() => (key ? connection.subscribe(key.split('|') as Channel[]) : undefined), [key]);
}

/** Reads one store key; re-renders only when that key changes (at most once per frame). */
export function useLive<T, S = T | undefined>(key: string, selector?: (value: T | undefined) => S): S {
  const get = () => {
    const v = liveStore.get<T>(key);
    return (selector ? selector(v) : v) as S;
  };
  return useSyncExternalStore((l) => liveStore.subscribe(key, l), get, get);
}

/** The socket's state, for the status line and the global bar. */
export function useLiveStatus(): LiveStatus {
  return useSyncExternalStore(
    (l) => {
      statusListeners.add(l);
      return () => statusListeners.delete(l);
    },
    () => connection.status,
    () => 'idle' as LiveStatus,
  );
}

/** Calls `cb` for every accepted frame of `channel` (subscribe separately with `useChannels`). */
export function onLiveFrame(channel: string, cb: (frame: ChannelFrame) => void): () => void {
  let set = frameListeners.get(channel);
  if (!set) {
    set = new Set();
    frameListeners.set(channel, set);
  }
  set.add(cb);
  return () => set.delete(cb);
}

/** Number of sequence gaps seen (diagnostics). */
export const liveGaps = () => gapCount;
