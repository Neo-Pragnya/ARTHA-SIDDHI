/**
 * The console's screens, in rail order (docs/12 §4, §6): path, rail label, icon, `g` chord key and the package that
 * builds the page. `main.tsx` routes from this list; the rail, command menu and shortcuts read it too.
 */
import type { IconName } from '../icons.tsx';

export type ScreenId = 'desk' | 'plans' | 'portfolio' | 'orders' | 'evaluation' | 'lab' | 'settings';

export interface Screen {
  id: ScreenId;
  path: string;
  label: string;
  short: string;
  icon: IconName;
  /** Second key of the `g` chord. */
  key: string;
  builtBy: string;
}

export const SCREENS: readonly Screen[] = [
  { id: 'desk', path: '/', label: 'Desk', short: 'Desk', icon: 'desk', key: 'd', builtBy: 'WP-20' },
  { id: 'plans', path: '/plans', label: 'Plans', short: 'Plans', icon: 'plans', key: 'p', builtBy: 'WP-21' },
  {
    id: 'portfolio',
    path: '/portfolio',
    label: 'Portfolio',
    short: 'Port.',
    icon: 'portfolio',
    key: 'f',
    builtBy: 'WP-21',
  },
  { id: 'orders', path: '/orders', label: 'Orders', short: 'Orders', icon: 'orders', key: 'o', builtBy: 'WP-21' },
  {
    id: 'evaluation',
    path: '/evaluation',
    label: 'Evaluation',
    short: 'Eval',
    icon: 'evaluation',
    key: 'e',
    builtBy: 'WP-22',
  },
  { id: 'lab', path: '/lab', label: 'Lab', short: 'Lab', icon: 'lab', key: 'l', builtBy: 'WP-22' },
  { id: 'settings', path: '/settings', label: 'Settings', short: 'Set.', icon: 'settings', key: 's', builtBy: 'WP-22' },
];

/** The screen a pathname belongs to (`/symbol/…` has no rail item and returns null). */
export function screenOf(pathname: string): Screen | null {
  if (pathname === '/' || pathname === '') return SCREENS[0]!;
  return SCREENS.find((s) => s.path !== '/' && (pathname === s.path || pathname.startsWith(`${s.path}/`))) ?? null;
}

/** Keeps `?run=` when moving between screens, so a stored run stays in view. */
export function withRun(path: string, search: string): string {
  const run = new URLSearchParams(search).get('run');
  return run ? `${path}?run=${encodeURIComponent(run)}` : path;
}
