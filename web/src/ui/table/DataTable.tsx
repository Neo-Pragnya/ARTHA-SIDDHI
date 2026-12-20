/**
 * The console's table (docs/12 §3.2, §5.6–5.7, §8): a real `<table>` with header scopes and `aria-sort`, sort,
 * filter and shown count in the query string, row selection by key (j/k, ↑/↓, Enter to open) announced in the status
 * line, frozen row order while pointed at or focused, a brief flash on changed cells, and previous rows kept with
 * `aria-busy` during a refetch. The logic is in `model.ts`.
 */
import { type KeyboardEvent, type ReactNode, useEffect, useId, useMemo, useRef, useState } from 'react';
import { useSearchParams } from 'react-router';
import { useLive } from '../../lib/live.ts';
import type { ClockTick } from '../../lib/types.ts';
import { Icon } from '../icons.tsx';
import { Button, Empty, ErrorBox } from '../kit.tsx';
import { announce } from '../store.ts';
import {
  type ColumnModel,
  changedCells,
  deriveView,
  footerText,
  parseShown,
  parseSort,
  serializeSort,
  toggleSort,
} from './model.ts';

export interface Column<R> extends ColumnModel<R> {
  /** What the cell shows. */
  cell: (row: R) => ReactNode;
  /** The cell's text for change detection (flash); omit for cells that never flash. */
  text?: (row: R) => string;
  /** Extra classes for header and cells (width). */
  className?: string;
}

export interface DataTableProps<R> {
  /** Accessible name of the table (rendered as a visually hidden caption). */
  caption: string;
  rows: readonly R[] | undefined;
  columns: readonly Column<R>[];
  rowKey: (row: R) => string;
  /** Short words for announcing a selection, e.g. the ticker. */
  rowLabel?: (row: R) => string;
  selected?: string | null;
  onSelect?: (key: string | null) => void;
  onOpen?: (key: string) => void;
  /** Prefix of this table's query-string keys (`sort`, `q`, `n`), for pages with several tables. */
  param?: string;
  defaultSort?: string;
  filterable?: boolean;
  loading?: boolean;
  fetching?: boolean;
  error?: unknown;
  onRetry?: () => void;
  empty?: ReactNode;
  /** Live tables: freeze the order under the pointer and flash changed cells. */
  live?: boolean;
  /** Extra classes for a row (for example a marker for shadow plans); the row must also say it in words. */
  rowClassName?: (row: R) => string | undefined;
  /**
   * Server-paged lists (`lib/paged.ts`): the whole list's size from `meta.total`, whether the server has another
   * page, and how to load it. The footer then counts against the whole list and "Load more" asks for the next page
   * once every loaded row is shown.
   */
  paging?: { total: number | null; hasMore: boolean; loadMore: () => void; loadingMore: boolean };
}

export function DataTable<R>(p: DataTableProps<R>) {
  const { columns, rowKey, param = '' } = p;
  const [sp, setSp] = useSearchParams();
  const sortParam = `${param}sort`;
  const qParam = `${param}q`;
  const nParam = `${param}n`;
  const sort = useMemo(
    () => parseSort(sp.get(sortParam) ?? p.defaultSort ?? null, columns),
    [sp, sortParam, p.defaultSort, columns],
  );
  const filter = sp.get(qParam) ?? '';
  const shown = parseShown(sp.get(nParam));
  const setParam = (k: string, v: string | null) => {
    const next = new URLSearchParams(window.location.search);
    if (v === null || v === '') next.delete(k);
    else next.set(k, v);
    setSp(next, { replace: true });
  };

  // Frozen order while pointed at or focused (live tables only).
  const [hover, setHover] = useState(false);
  const [focusIn, setFocusIn] = useState(false);
  const frozen = !!p.live && (hover || focusIn);
  const lastOrder = useRef<string[]>([]);
  const view = useMemo(
    () =>
      deriveView({
        rows: p.rows ?? [],
        columns,
        rowKey,
        sort,
        filter,
        shown,
        frozen: frozen ? lastOrder.current : null,
      }),
    [p.rows, columns, rowKey, sort, filter, shown, frozen],
  );
  useEffect(() => {
    lastOrder.current = view.order;
  }, [view.order]);

  // Changed-cell flash: suppressed above 60× (and under reduced motion by CSS).
  const speed = useLive<ClockTick, number>('clock', (c) => c?.speed ?? 0);
  const prevText = useRef(new Map<string, string>());
  const nonce = useRef(0);
  const changed = useMemo(() => {
    const next = new Map<string, string>();
    for (const r of view.visible) for (const c of columns) if (c.text) next.set(`${rowKey(r)}|${c.id}`, c.text(r));
    const ch = p.live && speed <= 60 ? changedCells(prevText.current, next) : new Set<string>();
    prevText.current = next;
    if (ch.size > 0) nonce.current++;
    return ch;
  }, [view.visible, columns, rowKey, p.live, speed]);

  // Selection and keyboard.
  const rowRefs = useRef(new Map<string, HTMLTableRowElement>());
  const visibleKeys = view.visible.map(rowKey);
  // The row this table last selected, until the `selected` prop catches up: router updates render in a transition,
  // so `j` then `Enter` pressed quickly must not act on the previous selection.
  const chosen = useRef<string | null | undefined>(undefined);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `selected` value is the trigger
  useEffect(() => {
    chosen.current = undefined;
  }, [p.selected]);
  const select = (k: string | null, focus: boolean) => {
    chosen.current = k;
    p.onSelect?.(k);
    if (k !== null) {
      const row = view.visible.find((r) => rowKey(r) === k);
      if (row && p.rowLabel) announce(`Selected ${p.rowLabel(row)}`);
      if (focus) requestAnimationFrame(() => rowRefs.current.get(k)?.focus());
    }
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const cur = chosen.current !== undefined ? chosen.current : (p.selected ?? null);
    let delta = 0;
    if (e.key === 'j' || e.key === 'ArrowDown') delta = 1;
    else if (e.key === 'k' || e.key === 'ArrowUp') delta = -1;
    else if (e.key === 'Enter' && cur && p.onOpen) {
      e.preventDefault();
      p.onOpen(cur);
      return;
    }
    if (delta === 0) return;
    e.preventDefault();
    const i = cur === null ? -1 : visibleKeys.indexOf(cur);
    const j =
      i < 0 ? (delta > 0 ? 0 : visibleKeys.length - 1) : Math.max(0, Math.min(visibleKeys.length - 1, i + delta));
    const k = visibleKeys[j];
    if (k !== undefined) select(k, true);
  };
  const focusKey = p.selected && visibleKeys.includes(p.selected) ? p.selected : visibleKeys[0];

  const captionId = useId();
  const noRows = !p.rows || p.rows.length === 0;
  const busy = !!p.loading || (!!p.fetching && !noRows);

  return (
    <div className="flex min-w-0 flex-col gap-2">
      {(p.filterable || p.live) && (
        <div className="flex min-h-control flex-wrap items-center gap-2">
          {p.filterable && (
            <label className="flex items-center gap-1 text-meta text-muted">
              <Icon name="search" />
              <span className="sr-only">Filter {p.caption}</span>
              <input
                type="search"
                className="as-input w-48"
                placeholder="Filter"
                value={filter}
                onChange={(e) => setParam(qParam, e.target.value)}
              />
            </label>
          )}
          {/* Live tables keep the line's space, so pointing at the table never moves its rows under the pointer. */}
          {p.live && (
            <span
              className={`text-meta text-muted ${frozen ? '' : 'invisible'}`}
              data-testid={frozen ? 'sort-paused' : undefined}
              aria-hidden={!frozen}
            >
              Sort paused while you point at the table
            </span>
          )}
        </div>
      )}
      {p.error !== undefined && p.error !== null && <ErrorBox error={p.error} onRetry={p.onRetry} />}
      {!p.loading && noRows && !p.error ? (
        (p.empty ?? <Empty title="Nothing to show yet." />)
      ) : (
        <div className="min-w-0 overflow-x-auto">
          <table
            className="as-table"
            aria-busy={busy || undefined}
            aria-labelledby={captionId}
            onPointerEnter={() => setHover(true)}
            onPointerLeave={() => setHover(false)}
            onFocus={() => setFocusIn(true)}
            onBlur={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setFocusIn(false);
            }}
          >
            <caption id={captionId} className="sr-only">
              {p.caption}
            </caption>
            <thead>
              <tr>
                {columns.map((c) => {
                  const k = sort.find((s) => s.id === c.id);
                  const ariaSort = k ? (k.dir === 'asc' ? 'ascending' : 'descending') : undefined;
                  return (
                    <th
                      key={c.id}
                      scope="col"
                      aria-sort={sort[0]?.id === c.id ? ariaSort : undefined}
                      className={[c.numeric ? 'text-right' : '', c.className ?? ''].join(' ')}
                    >
                      {c.sortValue ? (
                        <button
                          type="button"
                          className={`inline-flex items-center gap-0.5 ${c.numeric ? 'flex-row-reverse' : ''} hover:text-text`}
                          onClick={(e) =>
                            setParam(sortParam, serializeSort(toggleSort(sort, c.id, e.shiftKey, c.firstDir)) || null)
                          }
                          title="Sort (Shift adds a key)"
                        >
                          <span>{c.header}</span>
                          {k && <Icon name={k.dir === 'asc' ? 'sortAsc' : 'sortDesc'} />}
                        </button>
                      ) : (
                        c.header
                      )}
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody onKeyDown={onKey}>
              {p.loading && noRows
                ? Array.from({ length: 8 }, (_, i) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: placeholder rows
                    <tr key={i} data-placeholder="">
                      {columns.map((c) => (
                        <td key={c.id}>
                          <div className="as-skeleton h-3" />
                        </td>
                      ))}
                    </tr>
                  ))
                : view.visible.map((r) => {
                    const k = rowKey(r);
                    const sel = p.selected === k;
                    return (
                      <tr
                        key={k}
                        ref={(el) => {
                          if (el) rowRefs.current.set(k, el);
                          else rowRefs.current.delete(k);
                        }}
                        tabIndex={k === focusKey ? 0 : -1}
                        aria-selected={p.onSelect ? sel : undefined}
                        className={p.rowClassName?.(r)}
                        onClick={() => select(k, false)}
                        onDoubleClick={() => p.onOpen?.(k)}
                      >
                        {columns.map((c) => {
                          const flash = changed.has(`${k}|${c.id}`);
                          return (
                            <td
                              key={flash ? `${c.id}:${nonce.current}` : c.id}
                              className={[c.numeric ? 'num' : '', flash ? 'as-flash' : '', c.className ?? ''].join(' ')}
                            >
                              {c.cell(r)}
                            </td>
                          );
                        })}
                      </tr>
                    );
                  })}
            </tbody>
          </table>
        </div>
      )}
      {!noRows && (
        <div className="flex flex-wrap items-center gap-2 text-meta text-muted">
          <span className="tabular" data-testid="table-count">
            {footerText(Math.min(shown, view.total), view.total, view.all, p.paging?.total ?? null)}
          </span>
          {view.hasMore && (
            <Button variant="ghost" onClick={() => setParam(nParam, String(view.next))}>
              Show {view.moreCount} more
            </Button>
          )}
          {!view.hasMore && p.paging?.hasMore && (
            <Button
              variant="ghost"
              busy={p.paging.loadingMore}
              busyLabel="Loading…"
              onClick={() => {
                p.paging?.loadMore();
                setParam(nParam, String(view.next));
              }}
            >
              Load more
            </Button>
          )}
        </div>
      )}
    </div>
  );
}

/** A selection kept in the query string (`?sel=`), for linking and reload. */
export function useUrlSelection(param = 'sel'): [string | null, (k: string | null) => void] {
  const [sp, setSp] = useSearchParams();
  const value = sp.get(param);
  const set = (k: string | null) => {
    // From the address bar, not the last render: router updates render in a transition, so a fast second key press
    // could otherwise start from a stale query string and undo the first.
    const next = new URLSearchParams(window.location.search);
    if (k === null) next.delete(param);
    else next.set(param, k);
    setSp(next, { replace: true });
  };
  return [value, set];
}
