/**
 * The command menu's items and filtering (docs/12 §3.3 ⌘K): screens, symbols and clock actions, ranked by how well
 * the query matches. Pure and tested; the component only renders and runs the chosen item.
 */

export type CommandGroup = 'Screens' | 'Symbols' | 'Clock' | 'Appearance';

export interface CommandItem {
  id: string;
  label: string;
  group: CommandGroup;
  /** Extra words that match (ticker, name, sector). */
  keywords?: string;
  hint?: string;
}

/** 3 exact, 2 prefix of the label, 1 a word of label or keywords starts with the query, 0.5 substring, −1 no match. */
export function matchScore(item: CommandItem, q: string): number {
  const query = q.trim().toLowerCase();
  if (!query) return 0;
  const label = item.label.toLowerCase();
  const words = `${label} ${(item.keywords ?? '').toLowerCase()}`;
  if (label === query) return 3;
  if (label.startsWith(query)) return 2;
  if (words.split(/[\s·]+/).some((w) => w.startsWith(query))) return 1;
  if (words.includes(query)) return 0.5;
  return -1;
}

const GROUP_ORDER: Record<CommandGroup, number> = { Screens: 0, Symbols: 1, Clock: 2, Appearance: 3 };

/**
 * Items matching the query, best first; ties keep group order then the given order. With an empty query: screens,
 * clock and appearance actions, and no symbols (too many).
 */
export function filterCommands(items: readonly CommandItem[], q: string, limit = 12): CommandItem[] {
  const query = q.trim();
  const scored = items
    .map((item, i) => ({ item, i, s: query ? matchScore(item, query) : item.group === 'Symbols' ? -1 : 0 }))
    .filter((x) => x.s >= 0);
  scored.sort((a, b) => b.s - a.s || GROUP_ORDER[a.item.group] - GROUP_ORDER[b.item.group] || a.i - b.i);
  return scored.slice(0, limit).map((x) => x.item);
}

/** Moves the active index through `n` items with wrap-around. */
export const cycle = (i: number, delta: number, n: number) => (n === 0 ? -1 : (((i + delta) % n) + n) % n);
