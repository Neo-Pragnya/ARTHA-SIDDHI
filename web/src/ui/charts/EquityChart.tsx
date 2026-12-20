/**
 * Equity curve with drawdown beneath (docs/12 §6.6), over Lightweight Charts 5. The adjacent numbers (tiles, tables)
 * are the page's job; this chart carries a text name.
 */
import { AreaSeries, createChart, HistogramSeries, type IChartApi, type UTCTimestamp } from 'lightweight-charts';
import { useEffect, useRef } from 'react';
import { money } from '../../lib/format.ts';
import { useTheme } from '../../lib/theme.ts';
import { chartTime } from '../../lib/time.ts';
import type { PortfolioPoint } from '../../lib/types.ts';
import { chartColours, withAlpha } from './chartTheme.ts';

export function EquityChart({
  points,
  height = 240,
  label,
}: {
  points: readonly PortfolioPoint[];
  height?: number;
  label: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const chart = useRef<IChartApi | null>(null);
  const { theme } = useTheme();

  // biome-ignore lint/correctness/useExhaustiveDependencies: theme is a trigger to redraw with the new token colours
  useEffect(() => {
    if (!host.current) return;
    const c = chartColours();
    const ch = createChart(host.current, {
      height,
      autoSize: true,
      layout: { background: { color: c.bg }, textColor: c.muted, fontSize: 11, attributionLogo: false },
      grid: { vertLines: { color: c.border }, horzLines: { color: c.border } },
      rightPriceScale: { borderColor: c.control, scaleMargins: { top: 0.08, bottom: 0.3 } },
      timeScale: { borderColor: c.control, timeVisible: true },
      // Money on the axis reads like every other money figure: thousands separators, whole units.
      localization: { priceFormatter: (v: number) => money(v) },
    });
    const eq = ch.addSeries(AreaSeries, {
      lineColor: c.accent,
      topColor: withAlpha(c.accent, 0.25),
      bottomColor: withAlpha(c.accent, 0.02),
      lineWidth: 2,
      priceLineVisible: false,
    });
    const dd = ch.addSeries(HistogramSeries, { priceScaleId: 'dd', priceLineVisible: false, lastValueVisible: false });
    ch.priceScale('dd').applyOptions({ scaleMargins: { top: 0.75, bottom: 0 }, visible: false });
    const seen = new Set<number>();
    const pts = points
      .map((p) => ({ p, t: chartTime(p.ts) as UTCTimestamp }))
      .filter(({ t }) => {
        if (seen.has(t)) return false;
        seen.add(t);
        return true;
      })
      .sort((a, b) => a.t - b.t);
    eq.setData(pts.map(({ p, t }) => ({ time: t, value: p.equity })));
    dd.setData(pts.map(({ p, t }) => ({ time: t, value: -Math.abs(p.drawdown), color: withAlpha(c.danger, 0.5) })));
    ch.timeScale().fitContent();
    chart.current = ch;
    return () => {
      ch.remove();
      chart.current = null;
    };
  }, [points, height, theme]);

  return (
    <div className="relative min-w-0">
      <div ref={host} role="img" aria-label={label} style={{ height }} className="w-full" />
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
