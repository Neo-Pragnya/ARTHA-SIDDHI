/**
 * The inspector (docs/12 §4), one behaviour on Desk, Plans and Orders: a right-hand panel from 1280 px up, a
 * non-modal drawer below that. The drawer opens from the screen (selecting a row, Enter, or the "Show …" button),
 * closes with Escape or its Close button, and gives focus back to what opened it. Also the inspector's section and
 * fact list, so every inspector reads the same way.
 *
 * The docked panel is resizable: drag its left edge, or focus the edge and use the arrow keys (Home restores the
 * default). The width is one value for every screen, kept in `localStorage` (`as.inspectorWidth`) and applied as the
 * CSS variable `--as-insp` on the root element; without it each screen keeps its default width.
 */
import {
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';
import { Button } from './kit.tsx';
import { clampInspectorWidth, INSPECTOR_MAX, INSPECTOR_MIN, INSPECTOR_STEP } from './kit-model.ts';

const WIDTH_KEY = 'as.inspectorWidth';

/** Applies a stored inspector width (px) to the root element, or removes it (`null`: the screens' defaults). */
export function applyInspectorWidth(w: number | null): void {
  if (typeof document === 'undefined') return;
  if (w === null) document.documentElement.style.removeProperty('--as-insp');
  else document.documentElement.style.setProperty('--as-insp', `${w}px`);
}

function storedWidth(): number | null {
  try {
    const v = Number(localStorage.getItem(WIDTH_KEY));
    return v ? clampInspectorWidth(v) : null;
  } catch {
    return null;
  }
}

function saveWidth(w: number | null): void {
  try {
    if (w === null) localStorage.removeItem(WIDTH_KEY);
    else localStorage.setItem(WIDTH_KEY, String(w));
  } catch {
    // Private mode: the width lasts for this page only.
  }
  applyInspectorWidth(w);
}

// The stored width applies from the first paint.
applyInspectorWidth(storedWidth());

/** The draggable left edge of the docked inspector (a focusable vertical separator). */
function ResizeEdge({ label, paneRef }: { label: string; paneRef: React.RefObject<HTMLElement | null> }) {
  const [now, setNow] = useState<number | null>(storedWidth);
  const current = () => now ?? Math.round(paneRef.current?.getBoundingClientRect().width ?? 380);
  const set = (w: number | null) => {
    const v = w === null ? null : clampInspectorWidth(w);
    setNow(v);
    saveWidth(v);
  };
  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = current();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => set(startW + (startX - ev.clientX));
    const up = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
  };
  const onKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? INSPECTOR_STEP * 4 : INSPECTOR_STEP;
    if (e.key === 'ArrowLeft') set(current() + step);
    else if (e.key === 'ArrowRight') set(current() - step);
    else if (e.key === 'Home') set(null);
    else return;
    e.preventDefault();
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: a focusable, value-carrying separator is the ARIA window-splitter pattern; <hr> cannot take focus or keys.
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={`Resize ${label.toLowerCase()}`}
      aria-valuemin={INSPECTOR_MIN}
      aria-valuemax={INSPECTOR_MAX}
      aria-valuenow={current()}
      tabIndex={0}
      title="Drag, or use ← → (Home: default width)"
      data-testid="inspector-resize"
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
      onDoubleClick={() => set(null)}
      className="absolute inset-y-0 left-0 z-sticky hidden w-1.5 -translate-x-1/2 cursor-col-resize touch-none hover:bg-accent focus-visible:bg-accent xl:block"
    />
  );
}

/** Width at which the inspector stops being a drawer (Tailwind `xl`, 80rem = 1280 px). */
export const INSPECTOR_WIDE = '(min-width: 80rem)';

const isWide = () => typeof window !== 'undefined' && window.matchMedia?.(INSPECTOR_WIDE).matches === true;

export interface InspectorDrawer {
  open: boolean;
  /** Open the drawer below 1280 px (no effect on the docked panel). Remembers the focused element for close. */
  show: () => void;
  hide: () => void;
}

/** Open/closed state of the inspector drawer; closing returns focus to the element that opened it. */
export function useInspectorDrawer(): InspectorDrawer {
  const [open, setOpen] = useState(false);
  const opener = useRef<HTMLElement | null>(null);
  const show = useCallback(() => {
    if (isWide()) return;
    if (document.activeElement instanceof HTMLElement) opener.current = document.activeElement;
    setOpen(true);
  }, []);
  const hide = useCallback(() => {
    setOpen(false);
    const el = opener.current;
    opener.current = null;
    if (el?.isConnected) el.focus();
  }, []);
  return { open, show, hide };
}

/**
 * The inspector frame. `fill` makes it fill a grid cell (Desk) instead of taking the inspector width itself
 * (Plans, Orders).
 */
export function InspectorPane({
  label,
  drawer,
  fill = false,
  children,
}: {
  label: string;
  drawer: InspectorDrawer;
  fill?: boolean;
  children: ReactNode;
}) {
  const { open, hide } = drawer;
  const paneRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !isWide() && !document.querySelector('dialog[open]')) {
        e.preventDefault();
        hide();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, hide]);
  const narrow = open
    ? 'fixed right-0 top-[var(--as-bar-h)] bottom-[var(--as-footer-h)] z-popover flex w-[min(var(--as-inspector-w),100%)] border-l border-control'
    : 'hidden';
  const wide = fill
    ? 'xl:relative xl:z-auto xl:flex xl:h-full xl:w-auto xl:border-l xl:border-border'
    : 'xl:relative xl:z-auto xl:flex xl:w-[var(--as-insp,var(--as-inspector-w))] xl:border-l xl:border-border 2xl:w-[var(--as-insp,clamp(var(--as-inspector-w),28%,36rem))]';
  return (
    <aside
      ref={paneRef}
      aria-label={label}
      data-testid="inspector"
      data-drawer={open ? 'open' : 'closed'}
      className={`${narrow} ${wide} min-h-0 min-w-0 flex-none flex-col bg-surface`}
    >
      <div className="flex flex-none items-center justify-between gap-2 border-b border-border px-3 py-1 xl:hidden">
        <span className="text-meta text-muted">{label}</span>
        <Button variant="ghost" onClick={hide} aria-label={`Close ${label.toLowerCase()}`}>
          Close
        </Button>
      </div>
      <ResizeEdge label={label} paneRef={paneRef} />
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">{children}</div>
    </aside>
  );
}

/** Button that opens the drawer; only shown below 1280 px, where the inspector is a drawer. */
export function InspectorToggle({ drawer, children }: { drawer: InspectorDrawer; children: ReactNode }) {
  return (
    <span className="xl:hidden">
      <Button aria-expanded={drawer.open} onClick={drawer.show}>
        {children}
      </Button>
    </span>
  );
}

/** One titled section of an inspector; `collapsible` turns it into an open `<details>` the user can fold. */
export function InspectorSection({
  title,
  aside,
  children,
  id,
  testId,
  collapsible = false,
}: {
  title: ReactNode;
  aside?: ReactNode;
  children: ReactNode;
  id?: string;
  testId?: string;
  collapsible?: boolean;
}) {
  const hid = useId();
  const heading = (
    <h3 id={hid} className="m-0 flex items-center gap-1 text-row font-semibold uppercase tracking-wide text-muted">
      {collapsible && (
        <span aria-hidden="true" className="inline-block transition-transform group-open:rotate-90">
          ›
        </span>
      )}
      {title}
    </h3>
  );
  const asideEl = aside ? <span className="min-w-0 truncate text-meta text-muted">{aside}</span> : null;
  if (collapsible)
    return (
      <details open className="group border-b border-border" id={id} data-testid={testId}>
        <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-2 hover:bg-surface-2">
          {heading}
          {asideEl}
        </summary>
        <div className="flex flex-col gap-2 px-3 pb-3">{children}</div>
      </details>
    );
  return (
    <section
      aria-labelledby={hid}
      className="flex flex-col gap-2 border-b border-border px-3 py-3"
      id={id}
      data-testid={testId}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        {heading}
        {aside}
      </div>
      {children}
    </section>
  );
}

export interface Fact {
  label: string;
  value: ReactNode;
  /** Right-aligned tabular value. */
  numeric?: boolean;
}

/** Facts as a two-column definition list (label, value), wrapping into pairs of columns when wide. */
export function Facts({ items, cols = 1 }: { items: readonly Fact[]; cols?: 1 | 2 }) {
  return (
    <dl
      className={`m-0 grid gap-x-3 gap-y-0.5 text-row ${cols === 2 ? 'grid-cols-[auto_minmax(0,1fr)_auto_minmax(0,1fr)]' : 'grid-cols-[auto_minmax(0,1fr)]'}`}
    >
      {items.map((f) => (
        <div key={f.label} className="contents">
          <dt className="text-meta text-muted whitespace-nowrap leading-[var(--as-lh-row)]">{f.label}</dt>
          <dd className={`m-0 min-w-0 truncate ${f.numeric ? 'tabular' : ''}`}>{f.value}</dd>
        </div>
      ))}
    </dl>
  );
}
