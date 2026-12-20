/**
 * The price chart of one symbol, used by Desk and Symbol: candles and volume, VWAP and EMA 9/20, the opening range,
 * bucket boundaries, markers for plans, fills, halts and catalysts, and the price lines of the plan being looked at.
 * The timeframe lives in the URL (`?tf=`); `[` and `]` change it while the chart has focus. A legend underneath
 * carries the same information as text.
 */
import { type KeyboardEvent, useMemo } from 'react';
import { useSearchParams } from 'react-router';
import { useRunId } from '../../lib/api.ts';
import { price } from '../../lib/format.ts';
import { CURRENT } from '../../lib/keys.ts';
import { usePolicy } from '../../lib/queries.ts';
import { etInstant, formatTime, parseTs, tradingDayOf } from '../../lib/time.ts';
import type { Timeframe } from '../../lib/types.ts';
import { type ChartPriceLine, PriceChart } from '../../ui/charts/PriceChart.tsx';
import { Button, ErrorBox, Skeleton } from '../../ui/kit.tsx';
import {
  bucketGuides,
  chartEvents,
  indicatorOverlays,
  levelRows,
  openingRangeOverlays,
  parseTf,
  stepTf,
  TIMEFRAME_LABEL,
} from './chart-model.ts';
import {
  useBars,
  useCatalysts,
  useFeatures,
  useFills,
  useHalts,
  useIndicators,
  useSymbolDetail,
  useSymbolPlans,
} from './queries.ts';

export interface SymbolChartProps {
  ticker: string;
  /** Timeframes offered (Desk offers intraday only). */
  timeframes: readonly Timeframe[];
  height: number;
  /** Plan levels to draw (hovered or selected plan). */
  levels?: readonly ChartPriceLine[];
  /** Refreshes the overlays (e.g. the scan time). */
  version?: string;
  /** Show the list of chart events under the legend. */
  showEvents?: boolean;
  /** On 1m and 5m, start the chart at this ET wall time of the latest day (keeps a little pre-market). */
  startAt?: [number, number];
}

export function SymbolChart({
  ticker,
  timeframes,
  height,
  levels = [],
  version,
  showEvents,
  startAt,
}: SymbolChartProps) {
  const [sp, setSp] = useSearchParams();
  const tf = parseTf(sp.get('tf'), timeframes[0]);
  const run = useRunId();
  // The current query string, not the last render's: router updates render in a transition, so a second [ or ]
  // pressed before the re-render would otherwise step from the old timeframe.
  const liveTf = () => parseTf(new URLSearchParams(window.location.search).get('tf'), timeframes[0]);
  const setTf = (next: Timeframe) => {
    const q = new URLSearchParams(window.location.search);
    if (next === timeframes[0]) q.delete('tf');
    else q.set('tf', next);
    setSp(q, { replace: true });
  };
  const detail = useSymbolDetail(ticker);
  const bars = useBars(ticker, tf);
  const ind = useIndicators(ticker, tf, version);
  const features = useFeatures(ticker);
  const policy = usePolicy();
  const plans = useSymbolPlans(ticker);
  const fills = useFills(ticker);
  const halts = useHalts();
  const catalysts = useCatalysts(ticker);
  const symbolId = detail.data?.info.id;
  const tick = detail.data?.info.tick;
  const allBars = bars.data;
  const lastBar = allBars?.[allBars.length - 1];
  const day = lastBar ? tradingDayOf(parseTs(lastBar.ts) ?? 0) : null;
  const data = useMemo(() => {
    if (!allBars || !startAt || !day || (tf !== '1m' && tf !== '5m')) return allBars;
    const from = etInstant(day, startAt[0], startAt[1]);
    return allBars.filter((b) => (parseTs(b.ts) ?? 0) >= from);
  }, [allBars, startAt, day, tf]);

  const overlays = useMemo(
    () => [
      ...indicatorOverlays(ind.data, tf, data?.[0]?.ts),
      ...openingRangeOverlays(data ?? [], features.data?.intraday, day, tf),
    ],
    [ind.data, features.data, data, day, tf],
  );
  const events = useMemo(
    () =>
      chartEvents({
        bars: data ?? [],
        tf,
        symbol: symbolId,
        plans: plans.data,
        fills: fills.data,
        halts: halts.data,
        catalysts: catalysts.data,
      }),
    [data, tf, symbolId, plans.data, fills.data, halts.data, catalysts.data],
  );
  const guides = useMemo(() => bucketGuides(policy.data?.buckets, day, data ?? [], tf), [policy.data, day, data, tf]);
  const lines = useMemo(() => [...levels], [levels]);

  const onKey = (e: KeyboardEvent) => {
    if (e.target !== e.currentTarget) return;
    if (e.key === '[' || e.key === ']') {
      e.preventDefault();
      e.stopPropagation();
      setTf(stepTf(liveTf(), e.key === '[' ? -1 : 1, timeframes));
    }
  };

  const live = run === CURRENT && tf !== '1d' ? (`bars.${tf}:${ticker}` as const) : undefined;
  const overlayText = overlays
    .filter((o) => !o.id.startsWith('or_'))
    .map((o) => {
      const v = [...o.points].reverse().find((p) => p.value !== null)?.value ?? null;
      return { id: o.id, label: o.label, value: price(v, tick) };
    });
  const orHigh = features.data?.intraday.or_high ?? null;
  const orLow = features.data?.intraday.or_low ?? null;

  return (
    <div className="flex min-w-0 flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <fieldset className="m-0 flex items-center gap-1 border-0 p-0">
          <legend className="sr-only">Timeframe</legend>
          {timeframes.map((t) => (
            <Button
              key={t}
              variant="ghost"
              pressed={t === tf}
              busyLabel={TIMEFRAME_LABEL[t]}
              onClick={() => setTf(t)}
              data-testid={`tf-${t}`}
            >
              {TIMEFRAME_LABEL[t]}
            </Button>
          ))}
        </fieldset>
        <span className="text-meta text-muted">
          <kbd>[</kbd> <kbd>]</kbd> change timeframe while the chart has focus
        </span>
      </div>
      {/* The focusable region stays mounted across timeframe changes so [ and ] keep working while bars load. */}
      <section
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the chart region takes focus for its [ ] shortcuts
        tabIndex={0}
        aria-label={`${ticker} chart, ${TIMEFRAME_LABEL[tf]}. Press [ or ] to change the timeframe.`}
        aria-busy={!data && !bars.error}
        onKeyDown={onKey}
        className="min-w-0 rounded-1"
        data-testid="symbol-chart"
      >
        {bars.error ? (
          <ErrorBox error={bars.error} onRetry={() => void bars.refetch()} title="Could not load the bars." />
        ) : !data ? (
          <div style={{ height }}>
            <Skeleton className="h-full" />
          </div>
        ) : data.length === 0 ? (
          <div
            className="flex items-center justify-center rounded-2 border border-dashed border-control text-muted"
            style={{ height }}
          >
            No bars yet for {ticker} at {TIMEFRAME_LABEL[tf]}.
          </div>
        ) : (
          <PriceChart
            label={`${ticker} ${TIMEFRAME_LABEL[tf]} candles with VWAP, EMA 9/20, opening range, bucket boundaries, plan levels and markers`}
            bars={data}
            overlays={overlays}
            priceLines={lines}
            markers={events}
            guides={guides}
            liveChannel={live}
            height={height}
          />
        )}
      </section>
      <dl className="m-0 flex flex-wrap gap-x-4 gap-y-1 text-meta" aria-label="Chart legend">
        {overlayText.map((o) => (
          <div key={o.id} className="flex gap-1">
            <dt className="text-muted">{o.label}</dt>
            <dd className="m-0 tabular">{o.value}</dd>
          </div>
        ))}
        <div className="flex gap-1">
          <dt className="text-muted">Opening range</dt>
          <dd className="m-0 tabular">
            {orHigh === null || orLow === null
              ? 'forms until 09:45 ET'
              : `${price(orLow, tick)} – ${price(orHigh, tick)}`}
          </dd>
        </div>
        <div className="flex gap-1">
          <dt className="text-muted">Bucket guides</dt>
          <dd className="m-0 tabular">{guides.length}</dd>
        </div>
        <div className="flex gap-1">
          <dt className="text-muted">Markers</dt>
          <dd className="m-0 tabular">
            {(['plan', 'fill', 'halt', 'catalyst'] as const)
              .map((k) => `${events.filter((e) => e.kind === k).length} ${k}s`)
              .join(' · ')}
          </dd>
        </div>
        {levelRows(levels, tick).map((l) => (
          <div key={l.label} className="flex gap-1" data-testid="plan-level">
            <dt className="text-muted">{l.label}</dt>
            <dd className="m-0 tabular font-semibold">{l.value}</dd>
          </div>
        ))}
      </dl>
      {showEvents && events.length > 0 && (
        <details className="text-meta">
          <summary className="cursor-pointer text-muted">Chart events ({events.length})</summary>
          <ul className="m-0 mt-1 flex list-none flex-col gap-0.5 p-0">
            {events.map((e) => (
              <li key={`${e.kind}-${e.at}-${e.text}`} className="flex gap-2">
                <span className="tabular text-muted">{formatTime(e.at)}</span>
                <span>{e.description}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
