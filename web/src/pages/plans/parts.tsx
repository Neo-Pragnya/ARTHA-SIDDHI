/**
 * Small presentational pieces shared by the Plans, Portfolio and Orders screens: a bucket mark (letter on its hue
 * plus the name), a definition grid for facts, an inspector section, and a status filter bar whose value lives in
 * the query string.
 */
import type { ReactNode } from 'react';
import { useId } from 'react';
import { useSearchParams } from 'react-router';
import type { BucketId } from '../../lib/types.ts';
import { BUCKET_META } from '../../ui/buckets.ts';

/** A bucket: letter mark on its hue and the name (never colour alone). */
export function BucketMark({ bucket, short = false }: { bucket: BucketId; short?: boolean }) {
  const m = BUCKET_META[bucket];
  return (
    <span className="inline-flex min-w-0 items-center gap-1" title={m.label}>
      <span
        aria-hidden="true"
        className="inline-grid h-4 w-4 flex-none place-items-center rounded-1 text-meta font-semibold text-bg"
        style={{ background: `var(--as-bucket-${m.hue})` }}
      >
        {m.letter}
      </span>
      <span className={short ? 'sr-only' : 'truncate'}>{m.label}</span>
    </span>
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

/** One titled section of an inspector. */
export function Section({
  title,
  aside,
  children,
  id,
}: {
  title: ReactNode;
  aside?: ReactNode;
  children: ReactNode;
  id?: string;
}) {
  const hid = useId();
  return (
    <section aria-labelledby={hid} className="flex flex-col gap-2 border-b border-border px-3 py-3" id={id}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 id={hid} className="m-0 text-row font-semibold uppercase tracking-wide text-muted">
          {title}
        </h3>
        {aside}
      </div>
      {children}
    </section>
  );
}

export interface FilterOption {
  id: string;
  label: ReactNode;
  count?: number;
  /** Text before the option (a pipeline arrow), hidden from assistive technology. */
  before?: string;
}

/** A row of toggle buttons for one query-string filter; the first option means "no filter". */
export function FilterBar({
  param,
  options,
  label,
}: {
  param: string;
  options: readonly FilterOption[];
  label: string;
}) {
  const [sp, setSp] = useSearchParams();
  const current = sp.get(param) ?? options[0]?.id ?? '';
  const set = (id: string) => {
    const next = new URLSearchParams(sp);
    if (id === options[0]?.id) next.delete(param);
    else next.set(param, id);
    next.delete('n');
    setSp(next, { replace: true });
  };
  return (
    <fieldset className="m-0 flex min-w-0 flex-wrap items-center gap-x-1 gap-y-1 border-0 p-0">
      <legend className="sr-only">{label}</legend>
      {options.map((o) => {
        const on = o.id === current;
        return (
          <span key={o.id} className="inline-flex items-center gap-1">
            {o.before && (
              <span aria-hidden="true" className="text-meta text-muted">
                {o.before}
              </span>
            )}
            <button
              type="button"
              aria-pressed={on}
              data-filter={o.id}
              onClick={() => set(o.id)}
              className={`as-btn ${on ? '' : 'text-muted'}`}
              data-variant="ghost"
            >
              <span>{o.label}</span>
              {o.count !== undefined && <span className="tabular text-meta">{o.count}</span>}
            </button>
          </span>
        );
      })}
    </fieldset>
  );
}

/** A select bound to one query-string key; the empty value removes the key. */
export function UrlSelect({
  param,
  label,
  options,
  allLabel,
}: {
  param: string;
  label: string;
  options: readonly { value: string; label: string }[];
  allLabel: string;
}) {
  const [sp, setSp] = useSearchParams();
  const id = useId();
  return (
    <span className="inline-flex items-center gap-1">
      <label htmlFor={id} className="text-meta text-muted">
        {label}
      </label>
      <select
        id={id}
        className="as-input"
        value={sp.get(param) ?? ''}
        onChange={(e) => {
          const next = new URLSearchParams(sp);
          if (e.target.value) next.set(param, e.target.value);
          else next.delete(param);
          next.delete('n');
          setSp(next, { replace: true });
        }}
      >
        <option value="">{allLabel}</option>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </span>
  );
}
