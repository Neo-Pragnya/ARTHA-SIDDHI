/**
 * WebSocket frames (docs/04 §9 and §11). On subscribe every channel answers with its current state under the
 * channel's current `seq`: `bars.*` as `{ type: "snapshot", data: { bars: [...] } }` (the last 30 completed bars),
 * ids channels as `{ type: "snapshot", data: { ids: [] } }`, `alerts` as `{ type: "snapshot", data: { status, kill } }`.
 * These helpers turn either frame type into what a consumer needs.
 */
import type { Bar, ChannelFrame } from '../types.ts';

/** The completed bars a `bars.*` frame carries: one for `bar`, up to 30 for the subscribe snapshot. */
export function barsOf(frame: ChannelFrame): Bar[] {
  if (!frame.ch.startsWith('bars.')) return [];
  if (frame.type === 'bar') return [frame.data as Bar];
  if (frame.type === 'snapshot') return (frame.data as { bars?: Bar[] }).bars ?? [];
  return [];
}

/** Store key of the `alerts` channel's subscribe snapshot (run status and kill state). */
export const ALERTS_STATE_KEY = 'alerts:state';
