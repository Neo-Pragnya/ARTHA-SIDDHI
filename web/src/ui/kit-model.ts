/**
 * Pure decisions behind the kit: how a status reads (tone, symbol, words), so that status never rests on colour.
 */
import { statusText } from '../lib/format.ts';

export type Tone = 'neutral' | 'accent' | 'ok' | 'warn' | 'danger' | 'muted';

export interface StateStyle {
  tone: Tone;
  /** A text symbol shown before the words (also meaningful in monochrome). */
  mark: string;
}

/** Every status word the wire carries (plans, orders, runs, risk, kill switch, live socket). */
export const STATE_STYLE: Record<string, StateStyle> = {
  // plans
  proposed: { tone: 'neutral', mark: '○' },
  sized: { tone: 'neutral', mark: '◔' },
  approved: { tone: 'ok', mark: '✓' },
  rejected: { tone: 'danger', mark: '✕' },
  working: { tone: 'accent', mark: '◐' },
  open: { tone: 'accent', mark: '●' },
  closed: { tone: 'muted', mark: '■' },
  expired: { tone: 'muted', mark: '◌' },
  cancelled: { tone: 'muted', mark: '⊘' },
  shadow: { tone: 'warn', mark: '◇' },
  superseded: { tone: 'muted', mark: '◇' },
  queued: { tone: 'neutral', mark: '…' },
  enabled: { tone: 'ok', mark: '✓' },
  disabled: { tone: 'muted', mark: '⊘' },
  // orders
  held: { tone: 'neutral', mark: '‖' },
  new: { tone: 'accent', mark: '○' },
  partially_filled: { tone: 'accent', mark: '◑' },
  filled: { tone: 'ok', mark: '✓' },
  // runs
  created: { tone: 'neutral', mark: '○' },
  running: { tone: 'ok', mark: '▶' },
  paused: { tone: 'warn', mark: '‖' },
  completed: { tone: 'muted', mark: '■' },
  halted: { tone: 'danger', mark: '⏹' },
  interrupted: { tone: 'warn', mark: '!' },
  failed: { tone: 'danger', mark: '✕' },
  // checks and switches
  passed: { tone: 'ok', mark: '✓' },
  armed: { tone: 'ok', mark: '○' },
  engaged: { tone: 'danger', mark: '⛔' },
  // live socket
  idle: { tone: 'muted', mark: '○' },
  connecting: { tone: 'warn', mark: '◌' },
  reconnecting: { tone: 'warn', mark: '◌' },
};

const FALLBACK: StateStyle = { tone: 'neutral', mark: '•' };

/** Tone, mark and upper-case words for a status code. */
export function stateStyle(state: string): StateStyle & { text: string } {
  return { ...(STATE_STYLE[state] ?? FALLBACK), text: statusText(state) };
}

/** Tailwind classes for a tone (text colour on its tinted background). */
export const TONE_CLASS: Record<Tone, string> = {
  neutral: 'bg-surface-2 text-text border-control',
  accent: 'bg-accent-bg text-text border-accent',
  ok: 'bg-ok-bg text-ok border-ok',
  warn: 'bg-warn-bg text-warn border-warn',
  danger: 'bg-danger-bg text-danger border-danger',
  muted: 'bg-surface text-muted border-border',
};

/** Narrowest docked inspector width a drag or key can set, px (docs/12 §4 asks for 360–420 by default). */
export const INSPECTOR_MIN = 320;
/** Widest docked inspector width, px. */
export const INSPECTOR_MAX = 720;
/** One arrow-key step of the inspector's resize edge, px (Shift: four steps). */
export const INSPECTOR_STEP = 16;

/** Clamps an inspector width to [`INSPECTOR_MIN`, `INSPECTOR_MAX`], whole pixels. */
export function clampInspectorWidth(w: number): number {
  return Math.round(Math.min(INSPECTOR_MAX, Math.max(INSPECTOR_MIN, w)));
}
