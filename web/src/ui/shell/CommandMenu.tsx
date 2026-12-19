/**
 * The command menu (⌘K / Ctrl K, docs/12 §3.3): go to a screen or a symbol, clock and appearance actions. A native
 * modal dialog with a combobox and a listbox; ↑/↓ move, Enter runs, Esc closes and focus returns to the opener.
 */
import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { toggleTheme } from '../../lib/theme.ts';
import { CLOCK_SPEEDS } from '../../lib/types.ts';
import { useUi } from '../store.ts';
import { type CommandItem, cycle, filterCommands } from './commands.ts';
import { useClock, useClockCommand, useReadOnly, useSymbols } from './queries.ts';
import { SCREENS, withRun } from './screens.ts';

export function CommandMenu() {
  const open = useUi((s) => s.commandOpen);
  const setOpen = useUi((s) => s.setCommandOpen);
  const ref = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const [q, setQ] = useState('');
  const [active, setActive] = useState(0);
  const navigate = useNavigate();
  const loc = useLocation();
  const symbols = useSymbols();
  const { clock } = useClock();
  const cmd = useClockCommand();
  const readOnly = useReadOnly();
  const listId = useId();

  const items = useMemo<CommandItem[]>(() => {
    const out: CommandItem[] = SCREENS.map((s) => ({
      id: `go:${s.path}`,
      label: s.label,
      group: 'Screens',
      hint: `g ${s.key}`,
    }));
    for (const s of symbols.data ?? [])
      out.push({
        id: `sym:${s.ticker}`,
        label: s.ticker,
        group: 'Symbols',
        keywords: `${s.name} ${s.sector.replace(/_/g, ' ')}`,
      });
    if (!readOnly) {
      out.push({
        id: 'clock:toggle',
        label: clock?.paused === false ? 'Pause the clock' : 'Play the clock',
        group: 'Clock',
        hint: 'Space',
      });
      out.push({ id: 'clock:minute', label: 'Step one minute', group: 'Clock', hint: '.' });
      out.push({ id: 'clock:scan', label: 'Step to the next scan', group: 'Clock', hint: 'Shift .' });
      out.push({ id: 'clock:bucket', label: 'Step to the next bucket', group: 'Clock', hint: ']' });
      for (const sp of CLOCK_SPEEDS) out.push({ id: `speed:${sp}`, label: `Speed ${sp}×`, group: 'Clock' });
    }
    out.push({ id: 'theme', label: 'Switch theme', group: 'Appearance' });
    return out;
  }, [symbols.data, clock?.paused, readOnly]);
  const shown = filterCommands(items, q);

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) {
      opener.current = document.activeElement as HTMLElement | null;
      setQ('');
      setActive(0);
      d.showModal();
    } else if (!open && d.open) d.close();
  }, [open]);

  const run = (item: CommandItem | undefined) => {
    if (!item) return;
    setOpen(false);
    const [kind, arg] = item.id.split(':') as [string, string];
    if (kind === 'go') navigate(withRun(arg, loc.search));
    else if (kind === 'sym') navigate(withRun(`/symbol/${arg}`, loc.search));
    else if (kind === 'clock') {
      if (arg === 'toggle')
        cmd.mutate({ action: clock?.paused === false ? 'pause' : 'play', speed: clock?.speed || 60 });
      else cmd.mutate({ action: 'step', step: arg as 'minute' | 'scan' | 'bucket' });
    } else if (kind === 'speed')
      cmd.mutate({ action: clock?.paused === false ? 'play' : 'pause', speed: Number(arg) as 60 });
    else if (kind === 'theme') toggleTheme();
  };

  return (
    <dialog
      ref={ref}
      aria-label="Command menu"
      className="z-modal m-auto mt-[12vh] w-[min(92vw,36rem)] rounded-3 border border-control bg-surface p-0 text-text"
      onCancel={(e) => {
        e.preventDefault();
        setOpen(false);
      }}
      onClose={() => {
        opener.current?.focus();
        opener.current = null;
      }}
    >
      {open && (
        <div className="flex flex-col">
          <input
            autoFocus
            role="combobox"
            aria-expanded="true"
            aria-controls={listId}
            aria-activedescendant={shown[active] ? `${listId}-${active}` : undefined}
            aria-label="Type a screen, a symbol or an action"
            placeholder="Go to a screen or symbol, or run a clock action…"
            className="h-12 border-0 border-b border-border bg-transparent px-4 text-body text-text outline-none"
            value={q}
            onChange={(e) => {
              setQ(e.target.value);
              setActive(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault();
                setActive((i) => cycle(i, e.key === 'ArrowDown' ? 1 : -1, shown.length));
              } else if (e.key === 'Enter') {
                e.preventDefault();
                run(shown[active]);
              }
            }}
          />
          <div id={listId} role="listbox" aria-label="Results" className="max-h-[50vh] overflow-y-auto p-1">
            {shown.length === 0 && <p className="m-0 px-3 py-2 text-muted">Nothing matches “{q}”.</p>}
            {shown.map((it, i) => (
              // biome-ignore lint/a11y/useKeyWithClickEvents: keyboard is handled by the combobox
              <div
                key={it.id}
                id={`${listId}-${i}`}
                role="option"
                tabIndex={-1}
                aria-selected={i === active}
                className={`flex cursor-pointer items-center justify-between gap-2 rounded-1 px-3 py-1.5 ${i === active ? 'bg-accent-bg font-semibold' : 'hover:bg-surface-2'}`}
                onMouseEnter={() => setActive(i)}
                onClick={() => run(it)}
              >
                <span className="truncate">
                  <span className="sr-only">{it.group}: </span>
                  {it.label}
                  {it.keywords && <span className="ml-2 text-meta text-muted">{it.keywords}</span>}
                </span>
                <span className="text-meta text-muted">{it.hint ?? it.group}</span>
              </div>
            ))}
          </div>
        </div>
      )}
    </dialog>
  );
}
