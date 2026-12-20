/**
 * Statistics charts (docs/12 §6.6–6.7): SignedBars (daily results, per-seed results), Scatter (MAE against MFE) and
 * RangeBar (a 5–95 % spread with its median). SVG with token colours; each carries a text name and its sample size,
 * and the page puts the same numbers in an adjacent table (docs/12 §8).
 */
import { int } from '../../lib/format.ts';
import { bandGeom, domainOf, plotBox, rangeGeom, signedBars } from './stats-geometry.ts';

/** Signed values as bars around a zero line: above is positive, below negative (position carries the sign). */
export function SignedBars({
  values,
  label,
  width = 480,
  height = 96,
  format,
}: {
  values: readonly { key: string; value: number }[];
  label: string;
  width?: number;
  height?: number;
  format: (x: number) => string;
}) {
  const { bars, zero } = signedBars(
    values.map((v) => v.value),
    width,
    height,
    values.length > 60 ? 0 : 1,
  );
  const pos = values.filter((v) => v.value > 0).length;
  const neg = values.filter((v) => v.value < 0).length;
  const best = values.length ? Math.max(...values.map((v) => v.value)) : null;
  const worst = values.length ? Math.min(...values.map((v) => v.value)) : null;
  return (
    <figure className="m-0 flex min-w-0 flex-col gap-1">
      <svg
        width="100%"
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${label}: ${values.length} values, ${pos} positive, ${neg} negative`}
        className="max-w-full"
      >
        {bars.map((b, i) => (
          <rect
            key={values[i]!.key}
            x={b.x}
            y={b.y}
            width={b.w}
            height={b.h}
            className={b.sign >= 0 ? 'fill-up' : 'fill-down'}
          />
        ))}
        <line x1={0} x2={width} y1={zero} y2={zero} className="stroke-control" strokeWidth={1} />
      </svg>
      <figcaption className="flex flex-wrap justify-between gap-2 text-meta text-muted tabular">
        <span>
          n={int(values.length)} · ▲ {int(pos)} above zero · ▼ {int(neg)} below
        </span>
        <span>
          best {best === null ? '—' : format(best)} · worst {worst === null ? '—' : format(worst)}
        </span>
      </figcaption>
    </figure>
  );
}

/** Points with axes and tick labels; optional diagonal (y = x). */
export function Scatter({
  points,
  label,
  xLabel,
  yLabel,
  width = 320,
  height = 220,
  diagonal = false,
  format = (x: number) => String(x),
}: {
  points: readonly { x: number; y: number }[];
  label: string;
  xLabel: string;
  yLabel: string;
  width?: number;
  height?: number;
  diagonal?: boolean;
  format?: (x: number) => string;
}) {
  const xd = domainOf(
    points.map((p) => p.x),
    [0],
  );
  const yd = domainOf(
    points.map((p) => p.y),
    [0],
  );
  const g = plotBox(xd, yd, width, height, 36, 30);
  const lo = Math.max(xd[0], yd[0]);
  const hi = Math.min(xd[1], yd[1]);
  return (
    <figure className="m-0 flex min-w-0 flex-col gap-1">
      <svg
        width={width}
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-label={`${label}: ${points.length} points; ${xLabel} across, ${yLabel} up`}
        className="max-w-full h-auto"
      >
        <rect x={g.x0} y={g.y1} width={g.x1 - g.x0} height={g.y0 - g.y1} className="fill-inset stroke-border" />
        {g.xTicks.map((t) => (
          <g key={`x${t}`}>
            <line x1={g.sx(t)} x2={g.sx(t)} y1={g.y0} y2={g.y0 + 3} className="stroke-control" />
            <text x={g.sx(t)} y={g.y0 + 13} textAnchor="middle" className="fill-muted text-meta tabular">
              {format(t)}
            </text>
          </g>
        ))}
        {g.yTicks.map((t) => (
          <g key={`y${t}`}>
            <line x1={g.x0 - 3} x2={g.x0} y1={g.sy(t)} y2={g.sy(t)} className="stroke-control" />
            <text x={g.x0 - 5} y={g.sy(t) + 4} textAnchor="end" className="fill-muted text-meta tabular">
              {format(t)}
            </text>
          </g>
        ))}
        {diagonal && hi > lo && (
          <line
            x1={g.sx(lo)}
            y1={g.sy(lo)}
            x2={g.sx(hi)}
            y2={g.sy(hi)}
            className="stroke-control"
            strokeDasharray="4 3"
          />
        )}
        {points.map((p, i) => (
          <circle
            // biome-ignore lint/suspicious/noArrayIndexKey: points have no identity beyond their order
            key={i}
            cx={g.sx(p.x)}
            cy={g.sy(p.y)}
            r={2.5}
            className="fill-p-3 stroke-text"
            strokeWidth={0.4}
            fillOpacity={0.8}
          />
        ))}
        <text x={(g.x0 + g.x1) / 2} y={height - 2} textAnchor="middle" className="fill-muted text-meta">
          {xLabel}
        </text>
        <text
          x={10}
          y={(g.y0 + g.y1) / 2}
          textAnchor="middle"
          transform={`rotate(-90 10 ${(g.y0 + g.y1) / 2})`}
          className="fill-muted text-meta"
        >
          {yLabel}
        </text>
      </svg>
      <figcaption className="text-meta text-muted tabular">n={int(points.length)}</figcaption>
    </figure>
  );
}

/** A 5–95 % band with a median tick on a shared domain; a dashed line marks zero when it is in range. */
export function RangeBar({
  spread,
  domain,
  label,
  width = 160,
}: {
  spread: { p05: number; median: number; p95: number };
  domain: readonly [number, number];
  label: string;
  width?: number;
}) {
  const g = rangeGeom(spread, domain, width);
  const h = 14;
  return (
    <svg width={width} height={h} viewBox={`0 0 ${width} ${h}`} role="img" aria-label={label} className="flex-none">
      <line x1={4} x2={width - 4} y1={h / 2} y2={h / 2} className="stroke-border" />
      {g.zero !== null && (
        <line x1={g.zero} x2={g.zero} y1={1} y2={h - 1} className="stroke-control" strokeDasharray="2 2" />
      )}
      <rect x={g.lo} y={3} width={Math.max(1, g.hi - g.lo)} height={h - 6} rx={2} className="fill-p-2" />
      <line x1={g.median} x2={g.median} y1={1} y2={h - 1} className="stroke-text" strokeWidth={2} />
    </svg>
  );
}

/**
 * Equity across seeds: the 5–95 % band as an area and the median as a line, one point per session, as equity ÷
 * starting cash; the dashed line is the starting cash. The page puts the numbers in an adjacent table.
 */
export function EquityBand({
  points,
  label,
  width = 480,
  height = 140,
  format,
}: {
  points: readonly { day_index: number; p05: number; p50: number; p95: number }[];
  label: string;
  width?: number;
  height?: number;
  format: (x: number) => string;
}) {
  const g = bandGeom(points, width, height);
  const last = points[points.length - 1];
  return (
    <figure className="m-0 flex min-w-0 flex-col gap-1">
      <svg
        width="100%"
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${label}: ${points.length} sessions${last ? `, last session median ${format(last.p50)}, band ${format(last.p05)} to ${format(last.p95)}` : ''}`}
        className="max-w-full"
      >
        <polygon points={g.area} className="fill-accent-bg stroke-none" />
        <line
          x1={0}
          x2={width}
          y1={g.base}
          y2={g.base}
          className="stroke-control"
          strokeWidth={1}
          strokeDasharray="4 3"
        />
        <polyline points={g.median} className="fill-none stroke-accent" strokeWidth={2} />
      </svg>
      <figcaption className="flex flex-wrap justify-between gap-2 text-meta text-muted tabular">
        <span>
          {int(points.length)} sessions · shaded: 5th–95th percentile across seeds · line: median · dashed: starting
          cash
        </span>
        <span>
          range {format(g.lo)} to {format(g.hi)}
        </span>
      </figcaption>
    </figure>
  );
}
