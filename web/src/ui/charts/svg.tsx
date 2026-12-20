/**
 * Small SVG charts (docs/12 §1): Sparkline, ProbBar, Histogram, Reliability, BucketBar. Colours come from tokens
 * through Tailwind's `fill-*`/`stroke-*` utilities; every chart has a text name, and the larger ones carry an
 * adjacent table with the same numbers (docs/12 §8).
 */
import { int, money, num, pct, prob as probText, probValue } from '../../lib/format.ts';
import type { Prob, ReliabilityBin } from '../../lib/types.ts';
import { type Bin, binRects, bucketSegments, probGeom, rampStep, reliabilityPoints, sparkPath } from './geometry.ts';

const RAMP_FILL = ['fill-p-0', 'fill-p-1', 'fill-p-2', 'fill-p-3', 'fill-p-4'] as const;
const RAMP_STROKE = ['stroke-p-0', 'stroke-p-1', 'stroke-p-2', 'stroke-p-3', 'stroke-p-4'] as const;

/** A trend line of up to 40 closes; coloured by direction of first to last, with a text name. */
export function Sparkline({
  values,
  width = 64,
  height = 18,
  label,
}: {
  values: readonly (number | null)[];
  width?: number;
  height?: number;
  label?: string;
}) {
  const d = sparkPath(values, width, height);
  const finite = values.filter((v): v is number => v !== null && Number.isFinite(v));
  const first = finite[0];
  const last = finite[finite.length - 1];
  const dir = first === undefined || last === undefined ? 'flat' : last > first ? 'up' : last < first ? 'down' : 'flat';
  const cls = dir === 'up' ? 'stroke-up' : dir === 'down' ? 'stroke-down' : 'stroke-flat';
  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      role="img"
      aria-label={label ?? (d ? `Trend ${dir}` : 'No trend data')}
      className="inline-block align-middle"
    >
      {d && <path d={d} fill="none" className={cls} strokeWidth={1.25} strokeLinejoin="round" />}
    </svg>
  );
}

/**
 * A probability as a bar: filled (ramp colour) when calibrated or shrunk, outlined when uncalibrated, with the 90 %
 * interval as a whisker. The text beside it carries the same information.
 */
export function ProbBar({
  prob,
  width = 80,
  showText = true,
  label,
  wrap = false,
}: {
  prob: Prob | null | undefined;
  width?: number;
  showText?: boolean;
  label?: string;
  /** Let the text wrap onto a second line instead of cutting it (narrow panels such as the Desk inspector). */
  wrap?: boolean;
}) {
  const t = probText(prob);
  const h = 10;
  if (!prob) {
    return <span className="text-faint">{t.text}</span>;
  }
  const g = probGeom(prob.p, prob.lo, prob.hi, width);
  const step = rampStep(prob.p);
  return (
    <span className="inline-flex min-w-0 items-center gap-2">
      <svg
        width={width}
        height={h + 4}
        viewBox={`0 0 ${width} ${h + 4}`}
        role="img"
        aria-label={`${label ? `${label}: ` : ''}${t.text}`}
        className="flex-none"
      >
        <rect x={0} y={2} width={width} height={h} rx={2} className="fill-inset stroke-control" strokeWidth={1} />
        {t.calibrated ? (
          <rect x={0} y={2} width={g.fill} height={h} rx={2} className={RAMP_FILL[step]} />
        ) : (
          <rect
            x={0.5}
            y={2.5}
            width={Math.max(0, g.fill - 1)}
            height={h - 1}
            rx={2}
            fill="none"
            className={RAMP_STROKE[step]}
            strokeWidth={1.5}
            strokeDasharray="3 2"
          />
        )}
        {g.hi > g.lo && (
          <g className="stroke-text" strokeWidth={1.25}>
            <line x1={g.lo} x2={g.hi} y1={7} y2={7} />
            <line x1={g.lo} x2={g.lo} y1={4} y2={10} />
            <line x1={g.hi} x2={g.hi} y1={4} y2={10} />
          </g>
        )}
      </svg>
      {showText && (
        <span
          className={`${wrap ? 'min-w-0 whitespace-normal' : 'truncate'} text-meta tabular ${t.calibrated ? 'text-text' : 'text-muted'}`}
          title={t.text}
        >
          {t.text}
        </span>
      )}
    </span>
  );
}

/** Bars of binned counts with axis labels at the ends and a total. */
export function Histogram({
  bins,
  width = 240,
  height = 80,
  label,
  format = (x: number) => num(x, 2),
}: {
  bins: readonly Bin[];
  width?: number;
  height?: number;
  label: string;
  format?: (x: number) => string;
}) {
  const rects = binRects(bins, width, height);
  const total = bins.reduce((s, b) => s + b.n, 0);
  return (
    <figure className="m-0 flex flex-col gap-1">
      <svg
        width="100%"
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-label={`${label}: ${total} values in ${bins.length} bins`}
        className="max-w-full"
        preserveAspectRatio="none"
      >
        <line x1={0} x2={width} y1={height - 0.5} y2={height - 0.5} className="stroke-control" />
        {rects.map((r, i) => (
          <rect key={bins[i]!.lo} x={r.x} y={r.y} width={r.w} height={r.h} className="fill-p-2" />
        ))}
      </svg>
      <figcaption className="flex justify-between text-meta text-muted tabular">
        <span>{bins[0] ? format(bins[0].lo) : ''}</span>
        <span>n={int(total)}</span>
        <span>{bins.length ? format(bins[bins.length - 1]!.hi) : ''}</span>
      </figcaption>
    </figure>
  );
}

/** Reliability diagram: stated probability against observed frequency, point size by count, with the bin table. */
export function Reliability({
  bins,
  size = 180,
  label,
  intervals = false,
}: {
  bins: readonly ReliabilityBin[];
  size?: number;
  label: string;
  /** Draw each bin's interval as a whisker and add an interval column to the table. */
  intervals?: boolean;
}) {
  const pts = reliabilityPoints(bins, size);
  const sy = (v: number) => size - 4 - Math.min(1, Math.max(0, v)) * (size - 8);
  return (
    <figure className="m-0 flex flex-wrap items-start gap-4">
      <svg
        width={size}
        height={size}
        viewBox={`0 0 ${size} ${size}`}
        role="img"
        aria-label={`${label} (table follows)`}
      >
        <rect x={4} y={4} width={size - 8} height={size - 8} className="fill-inset stroke-border" />
        <line x1={4} y1={size - 4} x2={size - 4} y2={4} className="stroke-control" strokeDasharray="4 3" />
        {intervals &&
          bins
            .filter((b) => b.n > 0)
            .map((b) => {
              const x = 4 + Math.min(1, Math.max(0, b.mean_stated)) * (size - 8);
              return (
                <g key={`ci-${b.lo}`} className="stroke-text" strokeWidth={1}>
                  <line x1={x} x2={x} y1={sy(b.ci.lo)} y2={sy(b.ci.hi)} />
                  <line x1={x - 3} x2={x + 3} y1={sy(b.ci.lo)} y2={sy(b.ci.lo)} />
                  <line x1={x - 3} x2={x + 3} y1={sy(b.ci.hi)} y2={sy(b.ci.hi)} />
                </g>
              );
            })}
        {pts.map((p) => (
          <circle key={`${p.x}-${p.y}`} cx={p.x} cy={p.y} r={p.r} className="fill-p-3 stroke-text" strokeWidth={0.75} />
        ))}
      </svg>
      <table className="as-table w-auto">
        <caption className="sr-only">{label}: bins</caption>
        <thead>
          <tr>
            <th scope="col">Bin</th>
            <th scope="col" className="text-right">
              n
            </th>
            <th scope="col" className="text-right">
              Stated
            </th>
            <th scope="col" className="text-right">
              Observed
            </th>
            {intervals && (
              <th scope="col" className="text-right">
                Interval
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {bins.map((b) => (
            <tr key={b.lo}>
              <td className="tabular max-w-none">
                {probValue(b.lo)}–{probValue(b.hi)}
              </td>
              <td className="num max-w-none">{int(b.n)}</td>
              <td className="num max-w-none">{probValue(b.mean_stated)}</td>
              <td className="num max-w-none">{b.n > 0 ? probValue(b.observed) : '—'}</td>
              {intervals && (
                <td className="num max-w-none">{b.n > 0 ? `${probValue(b.ci.lo)}–${probValue(b.ci.hi)}` : '—'}</td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

/** A bucket envelope as stacked used / reserved / free, with the numbers in text. */
export function BucketBar({
  used,
  reserved,
  envelope,
  width = 160,
  label,
  hue = 1,
  disabled = false,
}: {
  used: number;
  reserved: number;
  envelope: number;
  width?: number;
  label: string;
  /** Bucket hue 1–8. */
  hue?: number;
  disabled?: boolean;
}) {
  const { segments, over } = bucketSegments(used, reserved, envelope, width);
  const h = 10;
  const usedSeg = segments[0]!;
  const resSeg = segments[1]!;
  const text = disabled
    ? 'disabled'
    : `used ${money(used)} · reserved ${money(reserved)} · free ${money(segments[2]!.value)} of ${money(envelope)}${over ? ' · over envelope' : ''}`;
  return (
    <span className="inline-flex min-w-0 items-center gap-2">
      <svg width={width} height={h} viewBox={`0 0 ${width} ${h}`} role="img" aria-label={`${label}: ${text}`}>
        <rect x={0} y={0} width={width} height={h} rx={2} className="fill-inset stroke-control" strokeWidth={1} />
        {!disabled && (
          <>
            <rect x={usedSeg.x} y={0} width={usedSeg.w} height={h} style={{ fill: `var(--as-bucket-${hue})` }} />
            <rect
              x={resSeg.x}
              y={0}
              width={resSeg.w}
              height={h}
              fill="none"
              style={{ stroke: `var(--as-bucket-${hue})` }}
              strokeWidth={1.5}
              strokeDasharray="2 2"
            />
          </>
        )}
      </svg>
      <span className={`truncate text-meta tabular ${over ? 'text-danger' : 'text-muted'}`}>
        {disabled ? 'Disabled' : `${pct(envelope > 0 ? used / envelope : null, 0)} used`}
      </span>
    </span>
  );
}
