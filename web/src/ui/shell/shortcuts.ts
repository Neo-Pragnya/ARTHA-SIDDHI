/**
 * The console's keyboard shortcuts (docs/12 §3.3) in one list, read by the key handler and the `?` help sheet, so a
 * shortcut is never active without being listed. Nothing fires while typing in a field or during IME composition.
 */
import { SCREENS, type ScreenId } from './screens.ts';

export type ShortcutAction =
  | { type: 'command' }
  | { type: 'search' }
  | { type: 'help' }
  | { type: 'go'; screen: ScreenId }
  | { type: 'play-pause' }
  | { type: 'step'; step: 'minute' | 'scan' | 'bucket' }
  | { type: 'speed'; speed: 1 | 10 | 60 | 300 | 600 };

export interface Shortcut {
  keys: (mac: boolean) => string[];
  what: string;
  group: 'General' | 'Navigation' | 'Clock' | 'Lists and charts';
  /** Handled globally; entries without an action are listed for reference (handled by the widget). */
  action?: ShortcutAction;
}

const SPEEDS = [1, 10, 60, 300, 600] as const;

export const SHORTCUTS: readonly Shortcut[] = [
  {
    keys: (mac) => [mac ? '⌘ K' : 'Ctrl K'],
    what: 'Command menu: go to a screen or symbol, clock actions',
    group: 'General',
    action: { type: 'command' },
  },
  { keys: () => ['/'], what: 'Find a symbol', group: 'General', action: { type: 'search' } },
  { keys: () => ['?'], what: 'Show these shortcuts', group: 'General', action: { type: 'help' } },
  ...SCREENS.map(
    (s): Shortcut => ({
      keys: () => [`g ${s.key}`],
      what: `Go to ${s.label}`,
      group: 'Navigation',
      action: { type: 'go', screen: s.id },
    }),
  ),
  { keys: () => ['Space'], what: 'Play or pause the clock', group: 'Clock', action: { type: 'play-pause' } },
  { keys: () => ['.'], what: 'Step one minute', group: 'Clock', action: { type: 'step', step: 'minute' } },
  { keys: () => ['Shift .'], what: 'Step to the next scan', group: 'Clock', action: { type: 'step', step: 'scan' } },
  { keys: () => [']'], what: 'Step to the next bucket', group: 'Clock', action: { type: 'step', step: 'bucket' } },
  ...SPEEDS.map(
    (sp, i): Shortcut => ({
      keys: () => [String(i + 1)],
      what: `Speed ${sp}×`,
      group: 'Clock',
      action: { type: 'speed', speed: sp },
    }),
  ),
  { keys: () => ['j', 'k', '↑', '↓'], what: 'Move the row selection', group: 'Lists and charts' },
  { keys: () => ['Enter'], what: 'Open the selected row', group: 'Lists and charts' },
  { keys: () => ['[', ']'], what: 'Previous or next timeframe (in a focused chart)', group: 'Lists and charts' },
  { keys: () => ['Shift F10'], what: 'Row actions menu', group: 'Lists and charts' },
  { keys: () => ['Esc'], what: 'Close the open menu or dialog', group: 'General' },
];

export interface KeyLike {
  key: string;
  code?: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  target: unknown;
  isComposing?: boolean;
  repeat?: boolean;
}

interface TargetLike {
  tagName?: string;
  isContentEditable?: boolean;
  type?: string;
  getAttribute?: (n: string) => string | null;
  closest?: (sel: string) => unknown;
}

const NOT_TEXT = new Set(['button', 'checkbox', 'radio', 'range', 'color', 'file', 'image', 'reset', 'submit']);

/** Is the person typing into `target`? */
export function isTypingTarget(target: unknown): boolean {
  if (!target || typeof target !== 'object') return false;
  const t = target as TargetLike;
  if (t.isContentEditable) return true;
  const role = t.getAttribute?.('role');
  if (role === 'textbox' || role === 'combobox' || role === 'searchbox') return true;
  const tag = (t.tagName ?? '').toUpperCase();
  if (tag === 'TEXTAREA' || tag === 'SELECT') return true;
  if (tag === 'INPUT') return !NOT_TEXT.has((t.type ?? 'text').toLowerCase());
  return false;
}

/** Elements where Space and Enter belong to the element (buttons, links, rows), not the clock. */
function ownsSpace(target: unknown): boolean {
  if (!target || typeof target !== 'object') return false;
  const t = target as TargetLike;
  const tag = (t.tagName ?? '').toUpperCase();
  return tag === 'BUTTON' || tag === 'A' || tag === 'SUMMARY' || tag === 'INPUT' || t.getAttribute?.('role') === 'tab';
}

/** Chord state: the time a pending `g` was pressed, or null. */
export interface ChordState {
  g: number | null;
}
export const CHORD_MS = 1500;

/**
 * The action for a key press, given the chord state and the time; returns the next chord state too. Pure, so the
 * whole table is unit-tested.
 */
export function resolveShortcut(
  e: KeyLike,
  chord: ChordState,
  now: number,
): { action: ShortcutAction | null; chord: ChordState } {
  const none = { action: null, chord: { g: null } };
  if (e.isComposing) return none;
  const mod = e.ctrlKey || e.metaKey;
  if (mod && !e.altKey && e.key.toLowerCase() === 'k') return { action: { type: 'command' }, chord: { g: null } };
  if (isTypingTarget(e.target) || mod || e.altKey) return none;
  if (chord.g !== null && now - chord.g <= CHORD_MS) {
    const s = SCREENS.find((x) => x.key === e.key.toLowerCase());
    return { action: s ? { type: 'go', screen: s.id } : null, chord: { g: null } };
  }
  if (e.key === 'g' && !e.shiftKey) return { action: null, chord: { g: now } };
  if (e.key === '?') return { action: { type: 'help' }, chord: { g: null } };
  if (e.key === '/') return { action: { type: 'search' }, chord: { g: null } };
  if (e.key === ' ' && !ownsSpace(e.target) && !e.repeat) return { action: { type: 'play-pause' }, chord: { g: null } };
  if (e.key === '>' || (e.key === '.' && e.shiftKey))
    return { action: { type: 'step', step: 'scan' }, chord: { g: null } };
  if (e.key === '.') return { action: { type: 'step', step: 'minute' }, chord: { g: null } };
  if (e.key === ']') return { action: { type: 'step', step: 'bucket' }, chord: { g: null } };
  const n = Number(e.key);
  if (!e.shiftKey && Number.isInteger(n) && n >= 1 && n <= 5)
    return { action: { type: 'speed', speed: SPEEDS[n - 1]! }, chord: { g: null } };
  return none;
}

export const isMacPlatform = (platform: string) => /mac|iphone|ipad|ipod/i.test(platform);
