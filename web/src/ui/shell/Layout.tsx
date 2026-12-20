/**
 * The shell (docs/12 §4): global bar, rail, the routed screen, and the footer with the single status line and the
 * fixed disclaimer. Owns the global key handler (`shortcuts.ts`), the command menu and the help sheet.
 */
import { Suspense, useEffect, useRef } from 'react';
import { Outlet, useLocation, useNavigate } from 'react-router';
import { Loading, StatusLine } from '../kit.tsx';
import { useUi } from '../store.ts';
import { CommandMenu } from './CommandMenu.tsx';
import { GlobalBar } from './GlobalBar.tsx';
import { useClock, useClockCommand, useReadOnly } from './queries.ts';
import { Rail } from './Rail.tsx';
import { ShortcutHelp } from './ShortcutHelp.tsx';
import { SCREENS, withRun } from './screens.ts';
import { type ChordState, resolveShortcut } from './shortcuts.ts';

export const DISCLAIMER = 'Synthetic market · research only · not financial advice';

function useGlobalKeys() {
  const navigate = useNavigate();
  const loc = useLocation();
  const { clock } = useClock();
  const cmd = useClockCommand();
  const readOnly = useReadOnly();
  const ui = useUi();
  const chord = useRef<ChordState>({ g: null });
  const state = useRef({ clock, loc, readOnly, ui });
  state.current = { clock, loc, readOnly, ui };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const { clock: c, loc: l, readOnly: ro, ui: u } = state.current;
      if (u.commandOpen || u.helpOpen || document.querySelector('dialog[open]')) return;
      const r = resolveShortcut(e, chord.current, performance.now());
      chord.current = r.chord;
      const a = r.action;
      if (!a) return;
      e.preventDefault();
      if (a.type === 'command') u.setCommandOpen(true);
      else if (a.type === 'help') u.setHelpOpen(true);
      else if (a.type === 'search') {
        const box = document.querySelector<HTMLElement>('[data-symbol-search]');
        if (box) box.focus();
        else u.setCommandOpen(true);
      } else if (a.type === 'go') {
        const s = SCREENS.find((x) => x.id === a.screen)!;
        navigate(withRun(s.path, l.search));
      } else if (ro) return;
      else if (a.type === 'play-pause')
        cmd.mutate({ action: c?.paused === false ? 'pause' : 'play', speed: c?.speed || 60 });
      else if (a.type === 'step') cmd.mutate({ action: 'step', step: a.step });
      else if (a.type === 'speed') cmd.mutate({ action: c?.paused === false ? 'play' : 'pause', speed: a.speed });
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [navigate, cmd.mutate]);
}

export function Layout() {
  useGlobalKeys();
  const loc = useLocation();
  const main = useRef<HTMLElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a route change is the trigger
  useEffect(() => {
    main.current?.scrollTo?.(0, 0);
  }, [loc.pathname]);
  return (
    <div className="flex h-full min-h-0 flex-col">
      <a
        href="#main"
        className="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-toast focus:bg-surface focus:p-2"
      >
        Skip to the screen
      </a>
      <GlobalBar />
      <div className="flex min-h-0 flex-1">
        <Rail />
        <main
          id="main"
          ref={main}
          tabIndex={-1}
          className="min-w-0 flex-1 overflow-y-auto overflow-x-hidden outline-none"
        >
          <Suspense fallback={<Loading label="Loading the screen…" />}>
            <Outlet />
          </Suspense>
        </main>
      </div>
      <footer className="flex h-[var(--as-footer-h)] flex-none items-center gap-4 border-t border-border bg-surface px-3">
        <div className="min-w-0 flex-1">
          <StatusLine />
        </div>
        <p className="m-0 whitespace-nowrap text-meta text-muted" data-testid="disclaimer">
          {DISCLAIMER}
        </p>
      </footer>
      <CommandMenu />
      <ShortcutHelp />
    </div>
  );
}
