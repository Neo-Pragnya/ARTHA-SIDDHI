/**
 * The console's components (docs/12 §2, §3.2). No component library: each piece follows the rules — distinct
 * states, visible focus, meaning never by colour alone, missing as `—` with a reason, stable skeletons, inline
 * errors with retry and request id, one status line, native dialogs that return focus.
 */
import {
  type ButtonHTMLAttributes,
  cloneElement,
  type KeyboardEvent,
  type ReactElement,
  type ReactNode,
  useEffect,
  useId,
  useRef,
} from 'react';
import { useSearchParams } from 'react-router';
import { ApiError, errorText } from '../lib/api.ts';
import { MISSING } from '../lib/format.ts';
import { Icon, type IconName } from './icons.tsx';
import { stateStyle, TONE_CLASS, type Tone } from './kit-model.ts';
import { useUi } from './store.ts';

const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(' ');

// ─────────────────────────── Button ───────────────────────────

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';

/**
 * One primary action per area; secondary outlined with the control border; ghost for quiet tools; danger alone.
 * `busy` keeps the width (the busy label overlays the idle one), sets `aria-busy`/`aria-disabled` and swallows clicks.
 * `pressed` makes it a toggle (`aria-pressed`). Icon-only buttons must pass `aria-label`.
 */
export function Button({
  variant = 'secondary',
  busy = false,
  busyLabel = 'Working…',
  pressed,
  icon,
  className,
  children,
  onClick,
  ...p
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  busy?: boolean;
  busyLabel?: string;
  pressed?: boolean;
  icon?: IconName;
}) {
  return (
    <button
      type="button"
      {...p}
      data-variant={variant}
      aria-pressed={pressed}
      aria-busy={busy || undefined}
      aria-disabled={busy || p['aria-disabled'] || undefined}
      className={cx('as-btn', className)}
      onClick={(e) => {
        if (busy) {
          e.preventDefault();
          return;
        }
        onClick?.(e);
      }}
    >
      {icon && <Icon name={icon} />}
      {children !== undefined && (
        <>
          <span className="as-btn-label">{children}</span>
          <span className="as-btn-busy" aria-hidden={!busy}>
            {busyLabel}
          </span>
        </>
      )}
    </button>
  );
}

// ─────────────────────────── Card, Badge, StateBadge ───────────────────────────

export function Card({
  title,
  actions,
  children,
  className,
  bodyClassName,
  as: As = 'section',
}: {
  title?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
  bodyClassName?: string;
  as?: 'section' | 'div' | 'article';
}) {
  const id = useId();
  return (
    <As
      className={cx('rounded-2 border border-border bg-surface min-w-0', className)}
      aria-labelledby={title ? id : undefined}
    >
      {(title || actions) && (
        <header className="flex items-center justify-between gap-2 px-3 py-2 border-b border-border">
          {title && (
            <h2 id={id} className="text-section font-semibold m-0 truncate">
              {title}
            </h2>
          )}
          {actions && <div className="flex items-center gap-1">{actions}</div>}
        </header>
      )}
      <div className={cx('p-3', bodyClassName)}>{children}</div>
    </As>
  );
}

export function Badge({ tone = 'neutral', children, title }: { tone?: Tone; children: ReactNode; title?: string }) {
  return (
    <span
      title={title}
      className={cx(
        'inline-flex items-center gap-1 rounded-1 border px-1 text-meta font-semibold whitespace-nowrap',
        TONE_CLASS[tone],
      )}
    >
      {children}
    </span>
  );
}

/** A status as mark + words on its tone (`✕ REJECTED`); the colour is never the only signal. */
export function StateBadge({ state, label, tone }: { state: string; label?: string; tone?: Tone }) {
  const s = stateStyle(state);
  return (
    <Badge tone={tone ?? s.tone}>
      <span aria-hidden="true">{s.mark}</span>
      <span>{label ?? s.text}</span>
    </Badge>
  );
}

// ─────────────────────────── Missing and stale ───────────────────────────

/** `—` with a tooltip saying why; never `0`. */
export function Missing({ why = 'Not available' }: { why?: string }) {
  return (
    <Tooltip content={why}>
      <span className="text-faint" tabIndex={-1}>
        <span aria-hidden="true">{MISSING}</span>
        <span className="sr-only">Missing: {why}</span>
      </span>
    </Tooltip>
  );
}

/** A stale value: muted with a clock mark. */
export function Stale({ children, why = 'Stale data' }: { children: ReactNode; why?: string }) {
  return (
    <span className="inline-flex items-center gap-1 text-muted" title={why}>
      <Icon name="clock" />
      <span className="sr-only">Stale: </span>
      {children}
    </span>
  );
}

// ─────────────────────────── Field ───────────────────────────

type FieldChild = ReactElement<{
  id?: string;
  'aria-describedby'?: string;
  'aria-invalid'?: boolean;
  className?: string;
}>;

/** Label, control, hint and error wired together (`aria-describedby`, `aria-invalid`). */
export function Field({
  label,
  hint,
  error,
  children,
  className,
}: {
  label: ReactNode;
  hint?: ReactNode;
  error?: string | null;
  children: FieldChild;
  className?: string;
}) {
  const id = useId();
  const hintId = hint ? `${id}-hint` : undefined;
  const errId = error ? `${id}-err` : undefined;
  const described = [hintId, errId].filter(Boolean).join(' ') || undefined;
  return (
    <div className={cx('flex flex-col gap-1 min-w-0', className)}>
      <label htmlFor={id} className="text-meta text-muted font-medium">
        {label}
      </label>
      {cloneElement(children, {
        id,
        'aria-describedby': described,
        'aria-invalid': error ? true : undefined,
        className: cx('as-input', children.props.className),
      })}
      {hint && (
        <span id={hintId} className="text-meta text-muted">
          {hint}
        </span>
      )}
      {error && (
        <span id={errId} className="text-meta text-danger flex items-center gap-1">
          <Icon name="alert" />
          {error}
        </span>
      )}
    </div>
  );
}

/** Moves focus to the first control marked invalid inside `root`; returns whether one was found. */
export function focusFirstInvalid(root: ParentNode | null): boolean {
  const el = root?.querySelector<HTMLElement>('[aria-invalid="true"]');
  el?.focus();
  return !!el;
}

// ─────────────────────────── Page furniture ───────────────────────────

export function PageHeader({
  title,
  subtitle,
  actions,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <header className="flex flex-wrap items-end justify-between gap-3 px-4 pt-4 pb-3">
      <div className="min-w-0">
        <h1 className="text-title font-semibold m-0">{title}</h1>
        {subtitle && <p className="text-body text-muted m-0 mt-1">{subtitle}</p>}
      </div>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </header>
  );
}

/** Says what is missing and offers the next action when there is one. */
export function Empty({ title, children, action }: { title: ReactNode; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-start gap-2 rounded-2 border border-dashed border-control p-6 text-body">
      <p className="m-0 font-semibold">{title}</p>
      {children && <div className="text-muted">{children}</div>}
      {action}
    </div>
  );
}

/** An inline error where the failure happened, with retry when safe and the short request id. */
export function ErrorBox({
  error,
  onRetry,
  title = 'Could not load this.',
}: {
  error: unknown;
  onRetry?: () => void;
  title?: string;
}) {
  const rid = error instanceof ApiError ? error.requestId : null;
  const message = error instanceof ApiError ? error.message : errorText(error);
  return (
    <div role="alert" className="flex flex-wrap items-start gap-3 rounded-2 border border-danger bg-danger-bg p-3">
      <span className="text-danger mt-0.5">
        <Icon name="alert" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="m-0 font-semibold text-danger">{title}</p>
        <p className="m-0 text-text">{message}</p>
        {rid && (
          <p className="m-0 text-meta text-text">
            Request <code>{rid}</code>
          </p>
        )}
      </div>
      {onRetry && (
        <Button variant="secondary" icon="refresh" onClick={onRetry}>
          Retry
        </Button>
      )}
    </div>
  );
}

export function Loading({ label = 'Loading…' }: { label?: string }) {
  return (
    <div className="flex items-center gap-2 p-3 text-muted" aria-busy="true">
      <span className="as-skeleton inline-block w-4 h-4 rounded-full" aria-hidden="true" />
      {label}
    </div>
  );
}

/** A dimensionally stable placeholder: `rows` lines of the table row height (or one block of `className` size). */
export function Skeleton({ rows = 1, className }: { rows?: number; className?: string }) {
  return (
    <div aria-hidden="true" className="flex flex-col gap-1">
      {Array.from({ length: rows }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: static placeholder rows
        <div key={i} className={cx('as-skeleton h-row', className)} />
      ))}
    </div>
  );
}

/** The single polite live region; rendered once by the shell. Its text changes, the element stays. */
export function StatusLine() {
  const status = useUi((s) => s.status);
  return (
    <output aria-live="polite" className="block truncate text-meta text-muted min-w-0">
      {status}
    </output>
  );
}

// ─────────────────────────── Dialog ───────────────────────────

/**
 * A native modal `<dialog>`. Opening remembers the focused element and gives it focus back on close. Escape and
 * the close button call `onClose`.
 */
export function Dialog({
  open,
  onClose,
  title,
  children,
  actions,
  className,
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  children: ReactNode;
  actions?: ReactNode;
  className?: string;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const id = useId();
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) {
      opener.current = document.activeElement as HTMLElement | null;
      d.showModal();
    } else if (!open && d.open) {
      d.close();
    }
  }, [open]);
  useEffect(() => {
    const d = ref.current;
    return () => {
      if (d?.open) d.close();
    };
  }, []);
  return (
    <dialog
      ref={ref}
      aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClose={() => {
        opener.current?.focus();
        opener.current = null;
      }}
      className={cx(
        'z-modal m-auto w-[min(92vw,32rem)] rounded-3 border border-control bg-surface p-0 text-text',
        className,
      )}
    >
      {open && (
        <div className="flex flex-col">
          <header className="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
            <h2 id={id} className="m-0 text-section font-semibold">
              {title}
            </h2>
            <Button variant="ghost" icon="close" aria-label="Close" onClick={onClose} />
          </header>
          <div className="px-4 py-3">{children}</div>
          {actions && <footer className="flex justify-end gap-2 border-t border-border px-4 py-3">{actions}</footer>}
        </div>
      )}
    </dialog>
  );
}

// ─────────────────────────── Tabs ───────────────────────────

export interface TabDef {
  id: string;
  label: ReactNode;
  count?: number;
}

/** The selected tab of a routed tab set (`?tab=` by default). */
export function useTab(tabs: readonly TabDef[], param = 'tab'): string {
  const [sp] = useSearchParams();
  const v = sp.get(param);
  return tabs.some((t) => t.id === v) ? (v as string) : (tabs[0]?.id ?? '');
}

/** A tab list whose selection lives in the query string; arrow keys, Home and End move between tabs. */
export function Tabs({ tabs, param = 'tab', label }: { tabs: readonly TabDef[]; param?: string; label: string }) {
  const [sp, setSp] = useSearchParams();
  const current = useTab(tabs, param);
  const listRef = useRef<HTMLDivElement>(null);
  const select = (tabId: string, focus = false) => {
    const next = new URLSearchParams(sp);
    if (tabId === tabs[0]?.id) next.delete(param);
    else next.set(param, tabId);
    setSp(next, { replace: true });
    if (focus) listRef.current?.querySelector<HTMLElement>(`[data-tab="${tabId}"]`)?.focus();
  };
  const onKey = (e: KeyboardEvent) => {
    const i = tabs.findIndex((t) => t.id === current);
    let j = -1;
    if (e.key === 'ArrowRight') j = (i + 1) % tabs.length;
    else if (e.key === 'ArrowLeft') j = (i - 1 + tabs.length) % tabs.length;
    else if (e.key === 'Home') j = 0;
    else if (e.key === 'End') j = tabs.length - 1;
    const t = j >= 0 ? tabs[j] : undefined;
    if (t) {
      e.preventDefault();
      select(t.id, true);
    }
  };
  return (
    <div
      ref={listRef}
      role="tablist"
      aria-label={label}
      className="flex gap-1 border-b border-border"
      onKeyDown={onKey}
    >
      {tabs.map((t) => {
        const on = t.id === current;
        return (
          <button
            key={t.id}
            type="button"
            role="tab"
            data-tab={t.id}
            aria-selected={on}
            tabIndex={on ? 0 : -1}
            onClick={() => select(t.id)}
            className={cx(
              'relative -mb-px flex items-center gap-1 border-b-2 px-3 h-control text-row',
              on ? 'border-accent text-text font-semibold' : 'border-transparent text-muted hover:text-text',
            )}
          >
            {t.label}
            {t.count !== undefined && <span className="tabular text-meta text-muted">{t.count}</span>}
          </button>
        );
      })}
    </div>
  );
}

// ─────────────────────────── Tooltip ───────────────────────────

/** A short description shown on hover and keyboard focus, linked with `aria-describedby`. */
export function Tooltip({
  content,
  children,
}: {
  content: ReactNode;
  children: ReactElement<{ 'aria-describedby'?: string; tabIndex?: number }>;
}) {
  const id = useId();
  return (
    <span className="group relative inline-flex">
      {cloneElement(children, { 'aria-describedby': id, tabIndex: children.props.tabIndex ?? 0 })}
      <span
        role="tooltip"
        id={id}
        className="pointer-events-none invisible absolute bottom-full left-1/2 z-popover mb-1 -translate-x-1/2 whitespace-nowrap rounded-1 border border-control bg-surface-2 px-2 py-0.5 text-meta text-text opacity-0 group-hover:visible group-hover:opacity-100 group-focus-within:visible group-focus-within:opacity-100"
      >
        {content}
      </span>
    </span>
  );
}

// ─────────────────────────── Key hint ───────────────────────────

export function Keys({ keys }: { keys: readonly string[] }) {
  return (
    <span className="inline-flex gap-1">
      {keys.map((k) => (
        <kbd key={k}>{k}</kbd>
      ))}
    </span>
  );
}
