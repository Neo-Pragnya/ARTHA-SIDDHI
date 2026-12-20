import { describe, expect, it } from 'vitest';
import { clampInspectorWidth, INSPECTOR_MAX, INSPECTOR_MIN } from '../src/ui/kit-model.ts';
import { type CommandItem, cycle, filterCommands, matchScore } from '../src/ui/shell/commands.ts';
import { SCREENS, screenOf, withRun } from '../src/ui/shell/screens.ts';
import { isTypingTarget, type KeyLike, resolveShortcut, SHORTCUTS } from '../src/ui/shell/shortcuts.ts';

const key = (k: string, over: Partial<KeyLike> = {}): KeyLike => ({
  key: k,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  target: { tagName: 'BODY' },
  ...over,
});
const none = { g: null };

describe('shortcuts', () => {
  it('opens the command menu with ⌘K or Ctrl K, even in a field', () => {
    expect(resolveShortcut(key('k', { metaKey: true }), none, 0).action).toEqual({ type: 'command' });
    expect(
      resolveShortcut(key('K', { ctrlKey: true, target: { tagName: 'INPUT', type: 'text' } }), none, 0).action,
    ).toEqual({
      type: 'command',
    });
  });
  it('navigates with g chords within 1.5 s', () => {
    const first = resolveShortcut(key('g'), none, 1000);
    expect(first.action).toBeNull();
    expect(first.chord.g).toBe(1000);
    expect(resolveShortcut(key('p'), first.chord, 2000).action).toEqual({ type: 'go', screen: 'plans' });
    expect(resolveShortcut(key('p'), first.chord, 3000).action).toBeNull();
    for (const s of SCREENS)
      expect(resolveShortcut(key(s.key), { g: 0 }, 10).action).toEqual({ type: 'go', screen: s.id });
  });
  it('drives the clock', () => {
    expect(resolveShortcut(key(' '), none, 0).action).toEqual({ type: 'play-pause' });
    expect(resolveShortcut(key('.'), none, 0).action).toEqual({ type: 'step', step: 'minute' });
    expect(resolveShortcut(key('>', { shiftKey: true }), none, 0).action).toEqual({ type: 'step', step: 'scan' });
    expect(resolveShortcut(key(']'), none, 0).action).toEqual({ type: 'step', step: 'bucket' });
    expect(resolveShortcut(key('3'), none, 0).action).toEqual({ type: 'speed', speed: 60 });
    expect(resolveShortcut(key('5'), none, 0).action).toEqual({ type: 'speed', speed: 600 });
    expect(resolveShortcut(key('6'), none, 0).action).toBeNull();
  });
  it('never fires while typing, composing, or with Space on a button', () => {
    const field = { tagName: 'INPUT', type: 'search' };
    for (const k of ['g', '.', ' ', '1', '?', '/'])
      expect(resolveShortcut(key(k, { target: field }), none, 0).action).toBeNull();
    expect(resolveShortcut(key('.', { isComposing: true }), none, 0).action).toBeNull();
    expect(resolveShortcut(key(' ', { target: { tagName: 'BUTTON' } }), none, 0).action).toBeNull();
    expect(resolveShortcut(key('.', { altKey: true }), none, 0).action).toBeNull();
    expect(isTypingTarget({ tagName: 'INPUT', type: 'checkbox' })).toBe(false);
    expect(isTypingTarget({ tagName: 'DIV', isContentEditable: true })).toBe(true);
    expect(isTypingTarget({ tagName: 'DIV', getAttribute: () => 'combobox' })).toBe(true);
  });
  it('help lists every global action exactly once', () => {
    const actions = SHORTCUTS.filter((s) => s.action).map((s) => JSON.stringify(s.action));
    expect(new Set(actions).size).toBe(actions.length);
    expect(actions).toContain(JSON.stringify({ type: 'help' }));
    expect(resolveShortcut(key('?', { shiftKey: true }), none, 0).action).toEqual({ type: 'help' });
  });
});

describe('screens', () => {
  it('maps paths to screens and keeps the run', () => {
    expect(screenOf('/')?.id).toBe('desk');
    expect(screenOf('/plans')?.id).toBe('plans');
    expect(screenOf('/plans/12')?.id).toBe('plans');
    expect(screenOf('/symbol/ZABC')).toBeNull();
    expect(withRun('/plans', '?run=run_abc&x=1')).toBe('/plans?run=run_abc');
    expect(withRun('/plans', '')).toBe('/plans');
  });
});

describe('command filtering', () => {
  const items: CommandItem[] = [
    { id: 'go:desk', label: 'Desk', group: 'Screens' },
    { id: 'go:plans', label: 'Plans', group: 'Screens' },
    { id: 'sym:ZBAA', label: 'ZBAA', group: 'Symbols', keywords: 'Synthetic Energy 1' },
    { id: 'sym:ZBAB', label: 'ZBAB', group: 'Symbols', keywords: 'Synthetic Health Care 2' },
    { id: 'clock:play', label: 'Play the clock', group: 'Clock' },
  ];
  it('ranks exact > prefix > word > substring', () => {
    expect(matchScore(items[1]!, 'plans')).toBe(3);
    expect(matchScore(items[1]!, 'pl')).toBe(2);
    expect(matchScore(items[4]!, 'clock')).toBe(1);
    expect(matchScore(items[3]!, 'ealth')).toBe(0.5);
    expect(matchScore(items[0]!, 'xyz')).toBe(-1);
  });
  it('hides symbols on an empty query and finds them by keyword', () => {
    expect(filterCommands(items, '').map((i) => i.id)).toEqual(['go:desk', 'go:plans', 'clock:play']);
    expect(filterCommands(items, 'energy').map((i) => i.id)).toEqual(['sym:ZBAA']);
    expect(filterCommands(items, 'zba').map((i) => i.id)).toEqual(['sym:ZBAA', 'sym:ZBAB']);
    expect(filterCommands(items, 'p', 1)).toHaveLength(1);
  });
  it('cycles the active item', () => {
    expect(cycle(0, -1, 3)).toBe(2);
    expect(cycle(2, 1, 3)).toBe(0);
    expect(cycle(0, 1, 0)).toBe(-1);
  });
});

describe('inspector width', () => {
  it('clamps a drag or key step to 320–720 px, whole pixels', () => {
    expect(clampInspectorWidth(100)).toBe(INSPECTOR_MIN);
    expect(clampInspectorWidth(5000)).toBe(INSPECTOR_MAX);
    expect(clampInspectorWidth(401.6)).toBe(402);
  });
});
