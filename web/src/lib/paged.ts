/**
 * Lists that load further pages from the server (docs/12 §3.2 "Lists", docs/04 §1 pagination): each page is asked with
 * `?limit=&offset=` and the envelope's `meta.total` says how big the whole filtered list is, so a table can say
 * "Showing 50 of 1,234" and offer to load the next page instead of stopping silently at the first one.
 *
 * Pages are `SERVER_PAGE` rows (the API maximum); the table still reveals them 50 rows at a time. Pages are refetched
 * together when the list is invalidated (TanStack Query refetches an infinite query page by page from the first),
 * so a list that grows at the head while more pages are loaded is consistent after each refetch.
 */
import { type QueryKey, useInfiniteQuery } from '@tanstack/react-query';
import type { Envelope } from './types.ts';

/** Rows per server page (the API's maximum `limit`). */
export const SERVER_PAGE = 500;

/** What the loaded pages add up to. */
export interface PageState<T> {
  items: T[];
  /** The whole filtered list's size from `meta.total`; null when the server did not say. */
  total: number | null;
  /** The offset of the next page, or null when every row is loaded (or the total is unknown and a page came short). */
  nextOffset: number | null;
}

/** Joins loaded pages (in order) into one list and decides whether another page exists. */
export function pageState<T>(pages: readonly Envelope<T[]>[], pageSize = SERVER_PAGE): PageState<T> {
  const items = pages.flatMap((p) => p.data);
  const last = pages.at(-1);
  const total = last?.meta.total ?? null;
  let nextOffset: number | null = null;
  if (last) {
    if (total !== null) nextOffset = items.length < total && last.data.length > 0 ? items.length : null;
    else nextOffset = last.data.length >= pageSize ? items.length : null;
  }
  return { items, total, nextOffset };
}

export interface PagedList<T> {
  data: T[] | undefined;
  total: number | null;
  hasMore: boolean;
  loadMore: () => void;
  loadingMore: boolean;
  isLoading: boolean;
  isPending: boolean;
  isFetching: boolean;
  isError: boolean;
  error: unknown;
  refetch: () => Promise<unknown>;
}

/**
 * A list read page by page. `fetchPage(offset, limit)` returns the envelope (use `unwrapEnvelope`). Extra query
 * options (`enabled`, `refetchInterval`) pass through.
 */
export function usePagedList<T>(
  queryKey: QueryKey,
  fetchPage: (offset: number, limit: number) => Promise<Envelope<T[]>>,
  opts: { enabled?: boolean; refetchInterval?: (items: T[] | undefined) => number | false; pageSize?: number } = {},
): PagedList<T> {
  const size = opts.pageSize ?? SERVER_PAGE;
  const q = useInfiniteQuery({
    queryKey: [...queryKey, { paged: size }],
    enabled: opts.enabled,
    initialPageParam: 0,
    queryFn: ({ pageParam }) => fetchPage(pageParam, size),
    getNextPageParam: (_last, pages) => pageState(pages, size).nextOffset ?? undefined,
    refetchInterval: opts.refetchInterval
      ? (query) =>
          opts.refetchInterval?.(query.state.data ? pageState(query.state.data.pages, size).items : undefined) ?? false
      : undefined,
  });
  const st = q.data ? pageState(q.data.pages, size) : null;
  return {
    data: st?.items,
    total: st?.total ?? null,
    hasMore: !!q.hasNextPage,
    loadMore: () => {
      if (q.hasNextPage && !q.isFetchingNextPage) void q.fetchNextPage();
    },
    loadingMore: q.isFetchingNextPage,
    isLoading: q.isLoading,
    isPending: q.isPending,
    isFetching: q.isFetching,
    isError: q.isError,
    error: q.error,
    refetch: q.refetch,
  };
}

/** The `paging` prop of `DataTable` from a paged list. */
export function pagingOf(l: Pick<PagedList<unknown>, 'total' | 'hasMore' | 'loadMore' | 'loadingMore'>) {
  return { total: l.total, hasMore: l.hasMore, loadMore: l.loadMore, loadingMore: l.loadingMore };
}
