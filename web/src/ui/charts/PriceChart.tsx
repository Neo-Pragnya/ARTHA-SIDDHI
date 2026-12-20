/**
 * Price chart over Lightweight Charts 5 (docs/12 §1, §5.4, §6.1): candles, volume histogram, line overlays, price
 * lines for entry/stop/targets, markers, shading of pre/post-market bars and vertical guides (bucket boundaries).
 * Live bars arrive imperatively — through the ref's `update(bar)` or the `liveChannel` prop — never through React
 * state. The time axis reads New York wall time; colours follow the theme tokens.
 */
import {
  CandlestickSeries,
  createChart,
  createSeriesMarkers,
  HistogramSeries,
  type IChartApi,
  type IPriceLine,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  LineSeries,
  LineStyle,
  type SeriesMarker,
  type Time,
  type UTCTimestamp,
} from 'lightweight-charts';
import { type Ref, useEffect, useImperativeHandle, useRef } from 'react';
import { barsOf } from '../../lib/adapt/live.ts';
import { onLiveFrame, useChannels } from '../../lib/live.ts';
import { useTheme } from '../../lib/theme.ts';
import { chartTime } from '../../lib/time.ts';
import type { Bar, BarsChannel, Ts } from '../../lib/types.ts';
import { type ChartColours, chartColours, withAlpha } from './chartTheme.ts';

export type ChartTone = 'accent' | 'up' | 'down' | 'muted' | 'warn' | 'danger' | 'ok' | 'p-1' | 'p-2' | 'p-3' | 'p-4';

export interface Overlay {
  id: string;
  label: string;
  points: readonly { ts: Ts; value: number | null }[];
  tone: ChartTone;
  dashed?: boolean;
}
export interface ChartPriceLine {
  price: number;
  kind: 'entry' | 'stop' | 'target';
  label?: string;
}
export interface ChartMarker {
  ts: Ts;
  position: 'aboveBar' | 'belowBar';
  shape: 'circle' | 'square' | 'arrowUp' | 'arrowDown';
  text?: string;
  tone: ChartTone;
}

export interface PriceChartHandle {
  /** Adds or replaces the last bar (same open time) — the live path. */
  update(bar: Bar): void;
  setBars(bars: readonly Bar[]): void;
  fit(): void;
}

export interface PriceChartProps {
  bars: readonly Bar[];
  overlays?: readonly Overlay[];
  priceLines?: readonly ChartPriceLine[];
  markers?: readonly ChartMarker[];
  /** Times of vertical guides (e.g. bucket boundaries). */
  guides?: readonly Ts[];
  /** Shade bars outside the regular session. */
  shadeSessions?: boolean;
  /** Subscribe to a bars channel and apply each completed bar. */
  liveChannel?: BarsChannel;
  height?: number;
  label: string;
  ref?: Ref<PriceChartHandle>;
}

const tone = (c: ChartColours, t: ChartTone): string =>
  t.startsWith('p-') ? c.ramp[Number(t.slice(2)) as 0] : (c[t as keyof ChartColours] as string);

const time = (ts: Ts) => chartTime(ts) as UTCTimestamp;

function candle(b: Bar) {
  return { time: time(b.ts), open: b.o, high: b.h, low: b.l, close: b.c };
}
function volume(b: Bar, c: ChartColours) {
  return { time: time(b.ts), value: b.v, color: withAlpha(b.c >= b.o ? c.up : c.down, 0.45) };
}
function shade(b: Bar, c: ChartColours) {
  return {
    time: time(b.ts),
    value: 1,
    color: b.session === 'regular' ? withAlpha(c.shade, 0) : withAlpha(c.shade, 0.9),
  };
}

function chartOptions(c: ChartColours, height: number) {
  return {
    height,
    autoSize: true,
    layout: {
      background: { color: c.bg },
      textColor: c.muted,
      fontFamily: getComputedStyle(document.documentElement).getPropertyValue('--as-font-ui'),
      fontSize: 11,
      attributionLogo: false,
    },
    grid: { vertLines: { color: c.border }, horzLines: { color: c.border } },
    rightPriceScale: { borderColor: c.control },
    timeScale: { borderColor: c.control, timeVisible: true, secondsVisible: false },
    crosshair: { vertLine: { color: c.control }, horzLine: { color: c.control } },
  };
}

export function PriceChart(p: PriceChartProps) {
  const host = useRef<HTMLDivElement>(null);
  const chart = useRef<IChartApi | null>(null);
  const series = useRef<{
    candles: ISeriesApi<'Candlestick'>;
    vol: ISeriesApi<'Histogram'>;
    shade: ISeriesApi<'Histogram'>;
    guides: ISeriesApi<'Histogram'>;
    markers: ISeriesMarkersPluginApi<Time>;
  } | null>(null);
  const colours = useRef<ChartColours | null>(null);
  const { theme } = useTheme();
  const height = p.height ?? 360;
  // Series and price lines that belong to the current chart instance; cleared when the chart is removed (StrictMode
  // mounts effects twice, and a height change recreates the chart).
  const overlaySeries = useRef(new Map<string, ISeriesApi<'Line'>>());
  const lines = useRef<IPriceLine[]>([]);

  // Create once.
  useEffect(() => {
    if (!host.current) return;
    const c = chartColours();
    colours.current = c;
    const ch = createChart(host.current, chartOptions(c, height));
    const shadeS = ch.addSeries(HistogramSeries, {
      priceScaleId: 'shade',
      priceLineVisible: false,
      lastValueVisible: false,
    });
    ch.priceScale('shade').applyOptions({ scaleMargins: { top: 0, bottom: 0 }, visible: false });
    const guides = ch.addSeries(HistogramSeries, {
      priceScaleId: 'guides',
      priceLineVisible: false,
      lastValueVisible: false,
    });
    ch.priceScale('guides').applyOptions({ scaleMargins: { top: 0, bottom: 0 }, visible: false });
    const vol = ch.addSeries(HistogramSeries, {
      priceScaleId: 'vol',
      priceFormat: { type: 'volume' },
      priceLineVisible: false,
      lastValueVisible: false,
    });
    ch.priceScale('vol').applyOptions({ scaleMargins: { top: 0.8, bottom: 0 }, visible: false });
    const candles = ch.addSeries(CandlestickSeries, {
      upColor: c.up,
      downColor: c.down,
      wickUpColor: c.up,
      wickDownColor: c.down,
      borderVisible: false,
    });
    candles.priceScale().applyOptions({ scaleMargins: { top: 0.08, bottom: 0.25 } });
    const markers = createSeriesMarkers(candles, []);
    chart.current = ch;
    series.current = { candles, vol, shade: shadeS, guides, markers };
    return () => {
      ch.remove();
      chart.current = null;
      series.current = null;
      overlaySeries.current.clear();
      lines.current = [];
    };
  }, [height]);

  // Theme changes recolour in place.
  useEffect(() => {
    const ch = chart.current;
    const s = series.current;
    if (!ch || !s || !theme) return;
    const c = chartColours();
    colours.current = c;
    ch.applyOptions(chartOptions(c, height));
    s.candles.applyOptions({ upColor: c.up, downColor: c.down, wickUpColor: c.up, wickDownColor: c.down });
  }, [theme, height]);

  // Data.
  const setBars = (bars: readonly Bar[]) => {
    const s = series.current;
    const c = colours.current;
    if (!s || !c) return;
    s.candles.setData(bars.map(candle));
    s.vol.setData(bars.map((b) => volume(b, c)));
    s.shade.setData(p.shadeSessions === false ? [] : bars.map((b) => shade(b, c)));
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: setBars reads refs only
  useEffect(() => {
    setBars(p.bars);
    chart.current?.timeScale().fitContent();
  }, [p.bars, theme, p.shadeSessions]);

  const update = (bar: Bar) => {
    const s = series.current;
    const c = colours.current;
    if (!s || !c) return;
    try {
      s.candles.update(candle(bar));
      s.vol.update(volume(bar, c));
      if (p.shadeSessions !== false) s.shade.update(shade(bar, c));
    } catch {
      // An out-of-order bar (older than the last) is ignored; the next REST load corrects the series.
    }
  };
  useImperativeHandle(p.ref, () => ({ update, setBars, fit: () => chart.current?.timeScale().fitContent() }));

  // Overlays.
  // biome-ignore lint/correctness/useExhaustiveDependencies: theme is a trigger to recolour from the tokens
  useEffect(() => {
    const ch = chart.current;
    const c = colours.current;
    if (!ch || !c) return;
    const map = overlaySeries.current;
    const wanted = new Set((p.overlays ?? []).map((o) => o.id));
    for (const [id, s] of map)
      if (!wanted.has(id)) {
        ch.removeSeries(s);
        map.delete(id);
      }
    for (const o of p.overlays ?? []) {
      let s = map.get(o.id);
      const opts = {
        color: tone(c, o.tone),
        lineWidth: 1 as const,
        lineStyle: o.dashed ? LineStyle.Dashed : LineStyle.Solid,
        priceLineVisible: false,
        lastValueVisible: false,
        title: o.label,
      };
      if (!s) {
        s = ch.addSeries(LineSeries, opts);
        map.set(o.id, s);
      } else s.applyOptions(opts);
      s.setData(
        o.points.map((pt) => (pt.value === null ? { time: time(pt.ts) } : { time: time(pt.ts), value: pt.value })),
      );
    }
  }, [p.overlays, theme]);

  // Price lines.
  // biome-ignore lint/correctness/useExhaustiveDependencies: theme is a trigger to recolour from the tokens
  useEffect(() => {
    const s = series.current;
    const c = colours.current;
    if (!s || !c) return;
    for (const l of lines.current) s.candles.removePriceLine(l);
    lines.current = (p.priceLines ?? []).map((l) =>
      s.candles.createPriceLine({
        price: l.price,
        color: l.kind === 'stop' ? c.danger : l.kind === 'target' ? c.ok : c.accent,
        lineWidth: 1,
        lineStyle: l.kind === 'entry' ? LineStyle.Solid : LineStyle.Dashed,
        axisLabelVisible: true,
        title: l.label ?? l.kind,
      }),
    );
  }, [p.priceLines, theme]);

  // Markers and guides.
  // biome-ignore lint/correctness/useExhaustiveDependencies: theme is a trigger to recolour from the tokens
  useEffect(() => {
    const s = series.current;
    const c = colours.current;
    if (!s || !c) return;
    const ms: SeriesMarker<Time>[] = (p.markers ?? [])
      .map((m) => ({ time: time(m.ts), position: m.position, shape: m.shape, color: tone(c, m.tone), text: m.text }))
      .sort((a, b) => (a.time as number) - (b.time as number));
    s.markers.setMarkers(ms);
    s.guides.setData(
      [...(p.guides ?? [])]
        .map((g) => ({ time: time(g), value: 1, color: withAlpha(c.control, 0.6) }))
        .sort((a, b) => (a.time as number) - (b.time as number)),
    );
  }, [p.markers, p.guides, theme]);

  // Live channel.
  useChannels(p.liveChannel ? [p.liveChannel] : []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: update reads refs only
  useEffect(() => {
    if (!p.liveChannel) return;
    return onLiveFrame(p.liveChannel, (f) => {
      for (const bar of barsOf(f)) update(bar);
    });
  }, [p.liveChannel]);

  return (
    <div className="relative min-w-0">
      <div ref={host} role="img" aria-label={p.label} style={{ height }} className="w-full" />
      <a
        href="https://www.tradingview.com/lightweight-charts/"
        target="_blank"
        rel="noreferrer noopener"
        className="absolute top-1 left-1 z-sticky rounded-1 bg-surface px-1 text-meta text-muted"
      >
        Charts: TradingView Lightweight Charts
      </a>
    </div>
  );
}
