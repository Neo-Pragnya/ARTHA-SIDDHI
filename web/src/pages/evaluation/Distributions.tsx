/**
 * Distributions (docs/12 §6.6): histogram of R and MAE against MFE, each with its count; the trades table below is
 * their adjacent table. Values outside the histogram's domain are counted, not dropped silently.
 */
import { int, num, rMultiple } from '../../lib/format.ts';
import type { Trade } from '../../lib/types.ts';
import { Scatter } from '../../ui/charts/stats.tsx';
import { Histogram } from '../../ui/charts/svg.tsx';
import { Empty } from '../../ui/kit.tsx';
import { excursions, MIN_TRADES, median, R_DOMAIN, rDistribution } from './model.ts';

export function RHistogram({ trades }: { trades: readonly Trade[] }) {
  if (trades.length === 0) return <Empty title="No closed trades yet." />;
  const d = rDistribution(trades);
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <Histogram
        bins={d.bins}
        label="Distribution of R per trade"
        width={360}
        height={120}
        format={(x) => rMultiple(x, 1)}
      />
      <p className="m-0 text-meta text-muted tabular">
        Median {rMultiple(median(trades.map((t) => t.r)))} · domain {rMultiple(R_DOMAIN[0], 1)} to{' '}
        {rMultiple(R_DOMAIN[1], 1)}
        {d.below + d.above > 0 ? ` · outside: ${int(d.below)} below, ${int(d.above)} above` : ''}
        {trades.length < MIN_TRADES ? ' · n too small to read a shape' : ''}
      </p>
    </div>
  );
}

export function Excursions({ trades }: { trades: readonly Trade[] }) {
  if (trades.length === 0) return <Empty title="No closed trades yet." />;
  const pts = excursions(trades);
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <Scatter
        points={pts}
        label="Maximum adverse against maximum favourable excursion, in R"
        xLabel="MAE (R)"
        yLabel="MFE (R)"
        width={340}
        height={200}
        diagonal
        format={(x) => num(x, 1)}
      />
      <p className="m-0 text-meta text-muted tabular">
        Median MAE {num(median(pts.map((p) => p.x)), 2)}R · median MFE {num(median(pts.map((p) => p.y)), 2)}R · dashed:
        MFE = MAE
      </p>
    </div>
  );
}
