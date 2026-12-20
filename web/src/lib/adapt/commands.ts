/**
 * Command acknowledgements (docs/04 §1). The engine answers `202 { accepted, applies_after }`, but `applies_after`
 * is `null` while the run is paused or has not started (seen on 2026-12-19): the command waits for the next kernel
 * step, whose time is not known yet. The console then uses the clock it last saw.
 */
import type { CommandAck, Ts } from '../types.ts';

/** When a command takes effect: the acknowledgement's time, else the last clock time the console saw, else null. */
export function appliesAfter(ack: CommandAck, clockNow: Ts | null | undefined): Ts | null {
  return ack.applies_after ?? clockNow ?? null;
}
