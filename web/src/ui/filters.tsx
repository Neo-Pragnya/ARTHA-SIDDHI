/**
 * Query-string filters shared by the screens: a row of toggle buttons (`FilterBar`, the first option means "no
 * filter") and a select (`UrlSelect`). Changing either resets the "Show more" count `n`.
 */
import type { ReactNode } from 'react';
import { useId } from 'react';
import { useSearchParams } from 'react-router';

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
    const next = new URLSearchParams(window.location.search);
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
          const next = new URLSearchParams(window.location.search);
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
