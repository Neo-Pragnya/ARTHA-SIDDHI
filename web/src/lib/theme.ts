/**
 * Theme and density (docs/12 §3.1). `<html data-theme="dark|light">` is always set; the inline script in index.html
 * applies the saved choice (or the device preference, dark when it has none) before the first paint, and this module
 * keeps it in step afterwards. Density sets `data-density="comfortable"` (compact is the default).
 */
import { useSyncExternalStore } from 'react';

export type ThemeChoice = 'dark' | 'light' | 'system';
export type Theme = 'dark' | 'light';
export type Density = 'compact' | 'comfortable';

export const THEME_KEY = 'as.theme';
export const DENSITY_KEY = 'as.density';

export const isThemeChoice = (v: unknown): v is ThemeChoice => v === 'dark' || v === 'light' || v === 'system';
export const isDensity = (v: unknown): v is Density => v === 'compact' || v === 'comfortable';

/** The theme in effect: the choice, or for `system` the device preference (dark unless it prefers light). */
export const resolveTheme = (choice: ThemeChoice, prefersLight: boolean): Theme =>
  choice === 'system' ? (prefersLight ? 'light' : 'dark') : choice;

interface RootLike {
  setAttribute(n: string, v: string): void;
  removeAttribute(n: string): void;
}
interface StorageLike {
  getItem(k: string): string | null;
  setItem(k: string, v: string): void;
  removeItem(k: string): void;
}

const browser = typeof window !== 'undefined';
const storage = (): StorageLike | null => {
  try {
    return browser ? window.localStorage : null;
  } catch {
    return null;
  }
};
const prefersLight = () => browser && window.matchMedia('(prefers-color-scheme: light)').matches;

export function readChoice(s: StorageLike | null = storage()): ThemeChoice {
  try {
    const v = s?.getItem(THEME_KEY);
    return isThemeChoice(v) ? v : 'system';
  } catch {
    return 'system';
  }
}
export function readDensity(s: StorageLike | null = storage()): Density {
  try {
    const v = s?.getItem(DENSITY_KEY);
    return isDensity(v) ? v : 'compact';
  } catch {
    return 'compact';
  }
}

export function applyTheme(
  theme: Theme,
  choice: ThemeChoice,
  el: RootLike | null = browser ? document.documentElement : null,
) {
  el?.setAttribute('data-theme', theme);
  el?.setAttribute('data-theme-choice', choice);
}
export function applyDensity(d: Density, el: RootLike | null = browser ? document.documentElement : null) {
  if (d === 'comfortable') el?.setAttribute('data-density', 'comfortable');
  else el?.removeAttribute('data-density');
}

let choice: ThemeChoice = readChoice();
let density: Density = readDensity();
let resolved: Theme = resolveTheme(choice, prefersLight());
const listeners = new Set<() => void>();
const notify = () => {
  for (const l of listeners) l();
};
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

function refresh() {
  resolved = resolveTheme(choice, prefersLight());
  applyTheme(resolved, choice);
  notify();
}

if (browser) {
  window.matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => {
    if (choice === 'system') refresh();
  });
  window.addEventListener('storage', (e) => {
    if (e.key === THEME_KEY) {
      choice = readChoice();
      refresh();
    }
  });
}

export function setThemeChoice(c: ThemeChoice) {
  choice = c;
  try {
    if (c === 'system') storage()?.removeItem(THEME_KEY);
    else storage()?.setItem(THEME_KEY, c);
  } catch {
    // Storage unavailable: the choice holds for this page only.
  }
  refresh();
}

export function setDensity(d: Density) {
  density = d;
  try {
    storage()?.setItem(DENSITY_KEY, d);
  } catch {
    // Storage unavailable.
  }
  applyDensity(d);
  notify();
}

/** Toggles between dark and light (from whatever is in effect). */
export const toggleTheme = () => setThemeChoice(resolved === 'dark' ? 'light' : 'dark');

export function useTheme(): { choice: ThemeChoice; theme: Theme; density: Density } {
  const c = useSyncExternalStore(
    subscribe,
    () => choice,
    () => choice,
  );
  const t = useSyncExternalStore(
    subscribe,
    () => resolved,
    () => resolved,
  );
  const d = useSyncExternalStore(
    subscribe,
    () => density,
    () => density,
  );
  return { choice: c, theme: t, density: d };
}

/** Reads a token's current value (for canvases such as charts that cannot use CSS variables). */
export function tokenValue(name: string): string {
  if (!browser) return '';
  return getComputedStyle(document.documentElement).getPropertyValue(`--as-${name}`).trim();
}
