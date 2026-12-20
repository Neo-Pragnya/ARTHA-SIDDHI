/**
 * The Desk screener (docs/12 §6.1): tabs Candidates / Rejected (with rejection codes as chips) / Held, a tag filter
 * and a text filter (all in the URL), and a live table keyed by ticker. Last, change and RVOL cells subscribe to
 * their own `quote:TICKER` key, so one symbol's quote re-renders one row; the row order freezes while pointed at.
 */
import { useMemo } from 'react';
import { useSearchParams } from 'react-router';
import { bps, change, codeText, compact, multiple, pct, pctSigned, price } from '../../lib/format.ts';
import { quoteKey, useLive } from '../../lib/live.ts';
import { formatTime } from '../../lib/time.ts';
import type { QuoteRow, ScreenerRow, ScreenerSnapshot } from '../../lib/types.ts';
import { Sparkline } from '../../ui/charts/svg.tsx';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { Badge, Empty, Missing, Tabs } from '../../ui/kit.tsx';
import { type Column, DataTable } from '../../ui/table/DataTable.tsx';
import {
  filterScreener,
  parseScreenerTab,
  parseTag,
  SCREENER_TABS,
  type ScreenerTab,
  scoreFrac,
  tabCounts,
  tabRows,
  tagCounts,
  tagText,
} from './model.ts';

/** One live number of a row: the pushed quote when present, else the scan's value. */
function QuoteCell({ ticker, index, fallback }: { ticker: string; index: 1 | 2 | 3; fallback: number | null }) {
  const v = useLive<QuoteRow, number | null | undefined>(quoteKey(ticker), (q) => (q ? q[index] : undefined));
  const value = v === undefined ? fallback : v;
  if (index === 1) return price(value);
  if (index === 3) return value === null ? <Missing why="Relative volume warming up" /> : multiple(value);
  const cls = value === null ? '' : value > 0 ? 'text-up' : value < 0 ? 'text-down' : '';
  return <span className={cls}>{change(value)}</span>;
}

function ScoreCell({ score }: { score: number }) {
  return (
    <span className="inline-flex items-center justify-end gap-1">
      <span className="relative inline-block h-2 w-6 rounded-1 bg-inset" aria-hidden="true">
        <span className="absolute inset-y-0 left-0 rounded-1 bg-p-3" style={{ width: `${scoreFrac(score) * 100}%` }} />
      </span>
      <span className="tabular">{score.toFixed(1)}</span>
    </span>
  );
}

const missing = (why: string) => <Missing why={why} />;
/**
 * Cells that size to their content instead of truncating. The screener has 44% of the screen, so the secondary
 * columns (gap, ATR, dollar volume, spread, tags) appear only where they fit without sideways scrolling; tags show
 * as chips above the chart and every value is on the Symbol page.
 */
const FIT = 'max-w-none';

function columnsFor(tab: ScreenerTab): Column<ScreenerRow>[] {
  const cols: (Column<ScreenerRow> | false)[] = [
    tab !== 'rejected' && {
      id: 'rank',
      header: '#',
      numeric: true,
      sortValue: (r) => r.rank,
      cell: (r) => r.rank ?? missing('Not ranked: not eligible'),
      className: FIT,
    },
    {
      id: 'ticker',
      header: 'Ticker',
      sortValue: (r) => r.ticker,
      className: FIT,
      cell: (r) => (
        <span className="inline-flex items-center gap-1">
          <span className="mono font-semibold">{r.ticker}</span>
          {r.has_plan && (
            <span className="rounded-1 border border-accent px-0.5 text-meta" title="Has an active plan">
              P<span className="sr-only">lan</span>
            </span>
          )}
          {r.has_position && (
            <span className="rounded-1 border border-ok px-0.5 text-meta text-ok" title="Position held">
              H<span className="sr-only">eld</span>
            </span>
          )}
        </span>
      ),
    },
    {
      id: 'score',
      className: FIT,
      header: 'Score',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.score,
      text: (r) => r.score.toFixed(1),
      cell: (r) => <ScoreCell score={r.score} />,
    },
    {
      id: 'last',
      className: FIT,
      header: 'Last',
      numeric: true,
      sortValue: (r) => r.last,
      cell: (r) => <QuoteCell ticker={r.ticker} index={1} fallback={r.last} />,
    },
    {
      id: 'chg',
      className: FIT,
      header: 'Chg',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.change_pct,
      cell: (r) => <QuoteCell ticker={r.ticker} index={2} fallback={r.change_pct} />,
    },
    {
      id: 'gap',
      className: `${FIT} hidden 2xl:table-cell`,
      header: 'Gap',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.gap_pct,
      text: (r) => pctSigned(r.gap_pct),
      cell: (r) => (r.gap_pct === null ? missing('No regular open yet') : pctSigned(r.gap_pct)),
    },
    {
      id: 'rvol',
      className: FIT,
      header: 'RVOL',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.rvol,
      cell: (r) => <QuoteCell ticker={r.ticker} index={3} fallback={r.rvol} />,
    },
    {
      id: 'atr',
      className: `${FIT} hidden 2xl:table-cell`,
      header: 'ATR%',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.atr_pct,
      text: (r) => pct(r.atr_pct),
      cell: (r) => (r.atr_pct === null ? missing('Not warm') : pct(r.atr_pct)),
    },
    {
      id: 'dv',
      className: `${FIT} hidden xl:table-cell`,
      header: '$Vol',
      numeric: true,
      firstDir: 'desc',
      sortValue: (r) => r.dollar_volume,
      text: (r) => compact(r.dollar_volume),
      cell: (r) => (r.dollar_volume === null ? missing('No volume yet') : compact(r.dollar_volume)),
    },
    {
      id: 'spread',
      className: `${FIT} hidden min-[112.5rem]:table-cell`,
      header: 'Sprd',
      numeric: true,
      sortValue: (r) => r.spread_bps,
      text: (r) => bps(r.spread_bps),
      cell: (r) => (r.spread_bps === null ? missing('No quote') : bps(r.spread_bps, 0)),
    },
    {
      id: 'pattern',
      header: 'Top pattern',
      className: 'w-44',
      sortValue: (r) => r.top_pattern?.prob.p,
      firstDir: 'desc',
      cell: (r) =>
        r.top_pattern === null ? (
          missing('No hypothesis yet')
        ) : (
          <span className="inline-flex min-w-0 items-center gap-1">
            <span className="truncate">{codeText(r.top_pattern.kind)}</span>
            <ProbCell prob={r.top_pattern.prob} label={`P(${codeText(r.top_pattern.kind)}) for ${r.ticker}`} />
          </span>
        ),
    },
    tab === 'rejected'
      ? {
          id: 'rejections',
          header: 'Rejected for',
          className: FIT,
          filterText: (r) => r.rejections.join(' '),
          cell: (r) => (
            <span className="inline-flex gap-1">
              {r.rejections.map((c) => (
                <Badge key={c} tone="danger">
                  {codeText(c)}
                </Badge>
              ))}
            </span>
          ),
        }
      : {
          id: 'tags',
          header: 'Tags',
          className: 'hidden max-w-36 min-[150rem]:table-cell',
          cell: (r) =>
            r.tags.length ? (
              <span title={r.tags.map(tagText).join(', ')}>{r.tags.map(tagText).join(', ')}</span>
            ) : (
              <span className="text-faint">none</span>
            ),
        },
    {
      id: 'spark',
      header: 'Trend',
      className: FIT,
      cell: (r) => (
        <Sparkline values={r.spark} width={40} height={16} label={`${r.ticker} trend, ${r.spark.length} closes`} />
      ),
    },
  ];
  return cols.filter((c): c is Column<ScreenerRow> => !!c);
}

const COLUMNS: Record<ScreenerTab, Column<ScreenerRow>[]> = {
  candidates: columnsFor('candidates'),
  rejected: columnsFor('rejected'),
  held: columnsFor('held'),
};

export function Screener({
  snapshot,
  loading,
  fetching,
  error,
  onRetry,
  selected,
  onSelect,
  onOpen,
}: {
  snapshot: ScreenerSnapshot | null;
  loading: boolean;
  fetching: boolean;
  error: unknown;
  onRetry: () => void;
  selected: string | null;
  onSelect: (ticker: string | null) => void;
  onOpen: (ticker: string) => void;
}) {
  const [sp, setSp] = useSearchParams();
  const tab = parseScreenerTab(sp.get('tab'));
  const tag = parseTag(sp.get('tag'));
  const q = sp.get('q') ?? '';
  const all = snapshot?.candidates;
  const counts = useMemo(() => tabCounts(all ?? []), [all]);
  const inTab = useMemo(() => tabRows(all ?? [], tab), [all, tab]);
  const rows = useMemo(() => (all ? filterScreener(inTab, q, tag) : undefined), [all, inTab, q, tag]);
  const tags = useMemo(() => tagCounts(inTab), [inTab]);
  const set = (k: string, v: string | null) => {
    const next = new URLSearchParams(sp);
    if (v === null || v === '') next.delete(k);
    else next.set(k, v);
    setSp(next, { replace: true });
  };

  const emptyText =
    all && all.length === 0
      ? {
          title: 'No scan yet.',
          body: 'The first scan runs at 09:45 ET, then every five minutes. Step the clock with . or Shift .',
        }
      : tab === 'held'
        ? { title: 'No positions held.', body: 'Held symbols appear here with their scan values.' }
        : tab === 'rejected'
          ? { title: 'Nothing rejected in this scan.', body: null }
          : { title: 'No eligible candidates in this scan.', body: 'See the Rejected tab for the reasons.' };

  return (
    <section aria-labelledby="screener-h" className="flex min-h-0 min-w-0 flex-col gap-2">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h2 id="screener-h" className="m-0 text-section font-semibold">
          Screener
        </h2>
        <span className="text-meta text-muted" data-testid="scan-as-of">
          {snapshot
            ? `Scan ${formatTime(snapshot.as_of)} · ${all?.length ?? 0} symbols`
            : loading
              ? 'Loading scan…'
              : ''}
        </span>
      </div>
      <Tabs label="Screener lists" tabs={SCREENER_TABS.map((t) => ({ ...t, count: all ? counts[t.id] : undefined }))} />
      <div className="flex flex-wrap items-center gap-1">
        <label className="flex items-center gap-1">
          <span className="sr-only">Filter by ticker, tag or code</span>
          <input
            type="search"
            className="as-input w-36"
            placeholder="Filter  /"
            value={q}
            data-symbol-search
            onChange={(e) => set('q', e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                set('q', null);
                (e.target as HTMLInputElement).blur();
              }
            }}
          />
        </label>
        <fieldset className="m-0 flex min-w-0 flex-wrap items-center gap-1 border-0 p-0">
          <legend className="sr-only">Filter by tag</legend>
          {tags.map(({ tag: t, n }) => (
            <button
              key={t}
              type="button"
              aria-pressed={tag === t}
              onClick={() => set('tag', tag === t ? null : t)}
              className={`as-btn h-6 min-h-0 px-1 text-meta ${tag === t ? '' : 'text-muted'}`}
              data-variant="ghost"
            >
              {tagText(t)} <span className="tabular">{n}</span>
            </button>
          ))}
          {tag && !tags.some((x) => x.tag === tag) && (
            <button
              type="button"
              aria-pressed
              className="as-btn h-6 min-h-0 px-1 text-meta"
              data-variant="ghost"
              onClick={() => set('tag', null)}
            >
              {tagText(tag)} 0
            </button>
          )}
        </fieldset>
      </div>
      <div
        className="min-h-0 min-w-0 flex-1 overflow-y-auto [&_td]:px-1 [&_th]:px-1 [&_tr[aria-selected=true]_.text-down]:text-text"
        data-testid="screener-table"
      >
        <DataTable
          caption={`Screener ${tab}`}
          // Own prefix: the screener's `q` filter (ticker, tags, codes) is applied above, not by the table.
          param="s"
          rows={rows}
          columns={COLUMNS[tab]}
          rowKey={(r) => r.ticker}
          rowLabel={(r) => `${r.ticker}${r.rank ? `, rank ${r.rank}` : ''}, score ${r.score.toFixed(1)}`}
          selected={selected}
          onSelect={onSelect}
          onOpen={onOpen}
          defaultSort={tab === 'rejected' ? 'score:desc' : 'rank'}
          loading={loading}
          fetching={fetching}
          error={error}
          onRetry={onRetry}
          live
          empty={
            <Empty title={q || tag ? 'No symbol matches the filter.' : emptyText.title}>
              {q || tag ? 'Clear the filter or pick another tab.' : emptyText.body}
            </Empty>
          }
        />
      </div>
    </section>
  );
}
