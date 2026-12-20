/**
 * A small time-series pane under the Symbol chart (RSI, probability history, realised-variance pace): one line on a
 * shared time axis, reference lines, and a text summary (last, range, count) that carries the same information.
 */

import { parseTs } from '../../lib/time.ts';
import type { Ts } from '../../lib/types.ts';
import { linear } from '../../ui/charts/geometry.ts';
import { barAxis, type PanePoint, paneSummary } from './chart-model.ts';

const W = 1000;
const H = 40;

export function Pane({
  title,
  points,
  domain,
  refs = [],
  span,
  axis,
  fmt,
  note,
  empty,
}: {
  title: string;
  points: readonly PanePoint[];
  /** Fixed y range; otherwise from the data. */
  domain?: [number, number];
  refs?: readonly number[];
  /** Time range of the x axis (the chart's bars). */
  span: [Ts, Ts] | null;
  /** The chart's bar times: when given, x follows the chart's evenly spaced bars instead of clock time. */
  axis?: readonly Ts[];
  fmt: (x: number) => string;
  note?: string;
  empty: string;
}) {
  const s0 = parseTs(span?.[0]);
  const s1 = parseTs(span?.[1]);
  // Only what lies on the chart's range is drawn and summarised.
  const shown = points.filter((p) => {
    const t = parseTs(p.ts);
    return t !== null && (s0 === null || t >= s0) && (s1 === null || t <= s1 + 60_000);
  });
  const s = paneSummary(shown, fmt);
  const finite = shown.filter((p) => p.value !== null && Number.isFinite(p.value)) as { ts: Ts; value: number }[];
  const t0 = s0 ?? parseTs(finite[0]?.ts) ?? 0;
  const t1 = s1 ?? parseTs(finite[finite.length - 1]?.ts) ?? 1;
  const onBars = axis && axis.length > 1 ? barAxis(axis) : null;
  const vals = finite.map((p) => p.value);
  const lo = domain?.[0] ?? Math.min(...vals, ...refs);
  const hi = domain?.[1] ?? Math.max(...vals, ...refs);
  const clock = linear([t0, t1 > t0 ? t1 : t0 + 1], [0, W]);
  const x = (t: number): number | null => (onBars ? ((f) => (f === null ? null : f * W))(onBars(t)) : clock(t));
  const y = linear([lo, hi > lo ? hi : lo + 1], [H - 4, 4]);
  let d = '';
  let pen = false;
  for (const p of shown) {
    const t = parseTs(p.ts);
    const px = t === null ? null : x(t);
    if (p.value === null || !Number.isFinite(p.value) || t === null || t < t0 || px === null) {
      pen = false;
      continue;
    }
    d += `${pen ? 'L' : 'M'}${px.toFixed(1)},${y(p.value).toFixed(1)}`;
    pen = true;
  }
  return (
    <figure className="m-0 flex flex-col gap-0.5 border-t border-border py-1 pr-14">
      <figcaption className="flex min-w-0 flex-wrap items-baseline gap-x-3 text-meta">
        <span className="font-semibold text-text">{title}</span>
        {s.n > 0 ? (
          <span className="tabular text-muted">
            last <span className="text-text">{s.last}</span> · range {s.min}–{s.max} · {s.n} points
          </span>
        ) : (
          <span className="text-muted">{empty}</span>
        )}
        {note && <span className="text-muted">{note}</span>}
      </figcaption>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        width="100%"
        height={H}
        role="img"
        aria-label={
          s.n > 0 ? `${title}: last ${s.last}, range ${s.min} to ${s.max}, ${s.n} points` : `${title}: ${empty}`
        }
        className="block min-w-0"
      >
        <rect x={0} y={0} width={W} height={H} className="fill-inset" />
        {s.n > 0 &&
          refs.map((r) => (
            <line
              key={r}
              x1={0}
              x2={W}
              y1={y(r)}
              y2={y(r)}
              className="stroke-control"
              strokeDasharray="4 4"
              vectorEffect="non-scaling-stroke"
            />
          ))}
        {d && <path d={d} fill="none" className="stroke-accent" strokeWidth={1.5} vectorEffect="non-scaling-stroke" />}
      </svg>
    </figure>
  );
}
