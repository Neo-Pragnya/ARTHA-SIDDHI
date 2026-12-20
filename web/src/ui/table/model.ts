/**
 * The data table's logic, free of React (docs/12 §3.2 "Lists", §5.6): columns, stable multi-key sort, text filter,
 * bounded rows with "Show more", selection by key with j/k movement, and a frozen row order while the person is
 * pointing at or focused in the table. All state that matters (sort, filter, shown count, selection) is serialised
 * to the query string by the component.
 */

export type SortValue = number | string | boolean | null | undefined;
export type SortDir = 'asc' | 'desc';
export interface SortKey {
  id: string;
  dir: SortDir;
}

export interface ColumnModel<R> {
  id: string;
  header: string;
  /** Right-aligned tabular numbers. */
  numeric?: boolean;
  /** Value used to sort; omit to make the column unsortable. `null`/`undefined` always sort last. */
  sortValue?: (row: R) => SortValue;
  /** Text matched by the filter box; omit to exclude the column from filtering. */
  filterText?: (row: R) => string | null | undefined;
  /** First sort direction when the header is activated (numbers usually start descending). */
  firstDir?: SortDir;
}

export const PAGE = 50;

// ─────────────────────────── sort ───────────────────────────

/** `score:desc,ticker` → keys. Unknown or unsortable columns are dropped when `columns` is given. */
export function parseSort<R>(s: string | null | undefined, columns?: readonly ColumnModel<R>[]): SortKey[] {
  if (!s) return [];
  const ids = columns ? new Set(columns.filter((c) => c.sortValue).map((c) => c.id)) : null;
  const out: SortKey[] = [];
  for (const part of s.split(',')) {
    const [id, dir] = part.split(':');
    if (!id || (ids && !ids.has(id)) || out.some((k) => k.id === id)) continue;
    out.push({ id, dir: dir === 'desc' ? 'desc' : 'asc' });
  }
  return out;
}

export function serializeSort(keys: readonly SortKey[]): string {
  return keys.map((k) => (k.dir === 'asc' ? k.id : `${k.id}:desc`)).join(',');
}

/**
 * Header activation. Plain: this column alone, cycling first direction → other direction → unsorted.
 * With `multi` (Shift): adds the column as the next key, or cycles it in place.
 */
export function toggleSort(keys: readonly SortKey[], id: string, multi: boolean, firstDir: SortDir = 'asc'): SortKey[] {
  const other: SortDir = firstDir === 'asc' ? 'desc' : 'asc';
  const at = keys.findIndex((k) => k.id === id);
  const cur = at >= 0 ? keys[at] : undefined;
  const next: SortKey | null = !cur ? { id, dir: firstDir } : cur.dir === firstDir ? { id, dir: other } : null;
  if (!multi) return next ? [next] : [];
  const copy = keys.slice();
  if (at < 0) return next ? [...copy, next] : copy;
  if (next) copy[at] = next;
  else copy.splice(at, 1);
  return copy;
}

const isMissing = (v: SortValue) => v === null || v === undefined || (typeof v === 'number' && Number.isNaN(v));

function compareValues(a: SortValue, b: SortValue): number {
  if (typeof a === 'string' && typeof b === 'string') return a.localeCompare(b, 'en', { numeric: true });
  const x = Number(a);
  const y = Number(b);
  return x < y ? -1 : x > y ? 1 : 0;
}

/** Stable multi-key sort: missing values last in either direction; ties keep the input order. */
export function sortRows<R>(rows: readonly R[], columns: readonly ColumnModel<R>[], keys: readonly SortKey[]): R[] {
  const active: { dir: SortDir; get: (r: R) => SortValue }[] = [];
  for (const k of keys) {
    const col = columns.find((c) => c.id === k.id);
    if (col?.sortValue) active.push({ dir: k.dir, get: col.sortValue });
  }
  if (active.length === 0) return rows.slice();
  const decorated = rows.map((row, i) => ({ row, i, v: active.map((a) => a.get(row)) }));
  decorated.sort((a, b) => {
    for (let j = 0; j < active.length; j++) {
      const va = a.v[j];
      const vb = b.v[j];
      const ma = isMissing(va);
      const mb = isMissing(vb);
      if (ma || mb) {
        if (ma !== mb) return ma ? 1 : -1;
        continue;
      }
      let c = compareValues(va, vb);
      if (active[j]!.dir === 'desc') c = -c;
      if (c !== 0) return c;
    }
    return a.i - b.i;
  });
  return decorated.map((d) => d.row);
}

// ─────────────────────────── filter ───────────────────────────

/** Case-insensitive; every whitespace-separated term must appear in some filterable column. */
export function filterRows<R>(rows: readonly R[], columns: readonly ColumnModel<R>[], text: string): R[] {
  const terms = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return rows.slice();
  const cols = columns.filter((c) => c.filterText);
  return rows.filter((r) => {
    const hay = cols.map((c) => (c.filterText?.(r) ?? '').toLowerCase()).join('\u0000');
    return terms.every((t) => hay.includes(t));
  });
}

// ─────────────────────────── bounded rows ───────────────────────────

/** The shown count from the URL: at least one page, rounded up to whole pages. */
export function parseShown(s: string | null | undefined): number {
  const n = Number(s);
  if (!Number.isFinite(n) || n <= PAGE) return PAGE;
  return Math.ceil(n / PAGE) * PAGE;
}

export interface Bounded<R> {
  visible: R[];
  /** Rows after filtering (the whole set, not just the visible page). */
  total: number;
  hasMore: boolean;
  /** The shown count after "Show more". */
  next: number;
  /** How many more rows "Show more" reveals. */
  moreCount: number;
}

export function bounded<R>(rows: readonly R[], shown: number): Bounded<R> {
  const total = rows.length;
  return {
    visible: rows.slice(0, shown),
    total,
    hasMore: total > shown,
    next: shown + PAGE,
    moreCount: Math.min(PAGE, Math.max(0, total - shown)),
  };
}

// ─────────────────────────── selection ───────────────────────────

/**
 * j/k movement over the visible keys: from nothing, down selects the first and up the last; movement stops at the
 * ends; a selection that is no longer visible restarts from the nearest end.
 */
export function moveSelection(keys: readonly string[], current: string | null, delta: number): string | null {
  if (keys.length === 0) return null;
  const i = current === null ? -1 : keys.indexOf(current);
  if (i < 0) return delta >= 0 ? keys[0]! : keys[keys.length - 1]!;
  return keys[Math.max(0, Math.min(keys.length - 1, i + delta))]!;
}

// ─────────────────────────── frozen order ───────────────────────────

/**
 * While frozen, rows keep the order they had (`previous` keys); rows that disappeared are dropped and new rows are
 * appended in their sorted order, so nothing moves under the pointer.
 */
export function freezeOrder<R>(previous: readonly string[], sorted: readonly R[], rowKey: (r: R) => string): R[] {
  const byKey = new Map(sorted.map((r) => [rowKey(r), r] as const));
  const out: R[] = [];
  const seen = new Set<string>();
  for (const k of previous) {
    const r = byKey.get(k);
    if (r !== undefined) {
      out.push(r);
      seen.add(k);
    }
  }
  for (const r of sorted) if (!seen.has(rowKey(r))) out.push(r);
  return out;
}

// ─────────────────────────── the whole view ───────────────────────────

export interface ViewInput<R> {
  rows: readonly R[];
  columns: readonly ColumnModel<R>[];
  rowKey: (r: R) => string;
  sort: readonly SortKey[];
  filter: string;
  shown: number;
  /** When set, the order is frozen to these keys. */
  frozen?: readonly string[] | null;
}

export interface View<R> extends Bounded<R> {
  /** Whole-set count before filtering. */
  all: number;
  /** Keys of every filtered row in display order. */
  order: string[];
}

export function deriveView<R>(v: ViewInput<R>): View<R> {
  const filtered = filterRows(v.rows, v.columns, v.filter);
  const sorted = sortRows(filtered, v.columns, v.sort);
  const ordered = v.frozen ? freezeOrder(v.frozen, sorted, v.rowKey) : sorted;
  return { ...bounded(ordered, v.shown), all: v.rows.length, order: ordered.map(v.rowKey) };
}

/** Which cells changed between two renders: `rowKey|colId` of every cell whose shown text differs. */
export function changedCells(prev: ReadonlyMap<string, string>, next: ReadonlyMap<string, string>): Set<string> {
  const out = new Set<string>();
  for (const [k, v] of next) {
    const p = prev.get(k);
    if (p !== undefined && p !== v) out.add(k);
  }
  return out;
}

/**
 * The footer count of a table: `Showing 50 of 120`, `(filtered from 300)` when a text filter is on, and against the
 * whole server list when it is larger than what is loaded: `Showing 50 of 1,234 (500 loaded)`.
 */
export function footerText(shown: number, matching: number, loaded: number, serverTotal: number | null): string {
  const f = (n: number) => n.toLocaleString('en-US');
  const more = serverTotal !== null && serverTotal > loaded;
  if (matching !== loaded)
    return `Showing ${f(shown)} of ${f(matching)} (filtered from ${f(loaded)}${more ? ` loaded of ${f(serverTotal)}` : ''})`;
  return more
    ? `Showing ${f(shown)} of ${f(serverTotal)} (${f(loaded)} loaded)`
    : `Showing ${f(shown)} of ${f(loaded)}`;
}
