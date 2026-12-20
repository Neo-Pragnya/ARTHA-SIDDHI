/**
 * Backtest report (docs/12 §6.7, docs/11 §4.4, §6): the fixed synthetic-data notice, the across-seed spread with
 * per-seed results, the trial count and deflated Sharpe, pooled headline tiles and attribution, calibration and the
 * truth report. While running it shows progress and refreshes every second.
 */
import { Link, useSearchParams } from 'react-router';
import { backtestProgress, isStillRunning } from '../../lib/adapt/backtests.ts';
import { int, num, pctSigned, rMultiple } from '../../lib/format.ts';
import type { BacktestReport } from '../../lib/types.ts';
import { EquityBand, RangeBar, SignedBars } from '../../ui/charts/stats.tsx';
import { Button, Card, ErrorBox, Skeleton, StateBadge } from '../../ui/kit.tsx';
import { ResultNotice } from '../../ui/ResultNotice.tsx';
import { Attribution } from '../evaluation/Attribution.tsx';
import { CalibrationPanel } from '../evaluation/Calibration.tsx';
import { calibrationNote, gate, parseGroupBy } from '../evaluation/model.ts';
import { HeadlineTiles } from '../evaluation/Tiles.tsx';
import { ProgressBar } from './Backtests.tsx';
import { dsrText, positiveText, spreadRows } from './model.ts';
import { useBacktest, useBacktests } from './queries.ts';
import { TruthPanel } from './Truth.tsx';

function Spread({ r }: { r: BacktestReport }) {
  const rows = spreadRows(r);
  return (
    <table className="as-table">
      <caption className="sr-only">Across-seed spread of the headline metrics</caption>
      <thead>
        <tr>
          <th scope="col">Metric</th>
          <th scope="col" className="text-right">
            5th pct.
          </th>
          <th scope="col" className="text-right">
            Median
          </th>
          <th scope="col" className="text-right">
            95th pct.
          </th>
          <th scope="col">Spread across {int(r.seeds.length)} seeds</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((x) => {
          const lo = Math.min(0, x.raw.p05);
          const hi = Math.max(0, x.raw.p95);
          const pad = (hi - lo) * 0.1 || 1;
          return (
            <tr key={x.id}>
              <th scope="row" className="font-normal text-text">
                {x.label}
              </th>
              <td className="num max-w-none">{x.p05}</td>
              <td className="num max-w-none font-semibold whitespace-nowrap">{x.median}</td>
              <td className="num max-w-none">{x.p95}</td>
              <td className="max-w-none">
                {x.noValue ? (
                  <span className="text-meta text-muted">every seed below the sample-size gate</span>
                ) : (
                  <RangeBar
                    spread={x.raw}
                    domain={[lo - pad, hi + pad]}
                    label={`${x.label}: 5th percentile ${x.p05}, median ${x.median}, 95th ${x.p95}`}
                  />
                )}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** Equity ÷ starting cash as a signed percentage change: 1.0021 → +0.21%. */
const bandPct = (x: number) => pctSigned(x - 1, 2);

/** The across-seed equity band (docs/12 §6.7: median and 5–95 % band) with the same numbers in a table. */
function EquityBandView({ r }: { r: BacktestReport }) {
  return (
    <div className="flex min-w-0 flex-col gap-2" data-testid="equity-band">
      <EquityBand points={r.equity_band} label="Equity across seeds, change from starting cash" format={bandPct} />
      <details>
        <summary className="cursor-pointer text-meta text-muted">The band as a table</summary>
        <div className="max-h-64 overflow-y-auto">
          <table className="as-table">
            <caption className="sr-only">Equity across seeds by session, change from starting cash</caption>
            <thead>
              <tr>
                <th scope="col" className="text-right">
                  Session
                </th>
                <th scope="col" className="text-right">
                  5th pct.
                </th>
                <th scope="col" className="text-right">
                  Median
                </th>
                <th scope="col" className="text-right">
                  95th pct.
                </th>
              </tr>
            </thead>
            <tbody>
              {r.equity_band.map((b) => (
                <tr key={b.day_index}>
                  <td className="num max-w-none">{int(b.day_index + 1)}</td>
                  <td className="num max-w-none">{bandPct(b.p05)}</td>
                  <td className="num max-w-none font-semibold">{bandPct(b.p50)}</td>
                  <td className="num max-w-none">{bandPct(b.p95)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </div>
  );
}

function Seeds({ r }: { r: BacktestReport }) {
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <SignedBars
        values={[...r.seeds]
          .sort((a, b) => a.summary.net_return - b.summary.net_return)
          .map((s) => ({ key: String(s.seed), value: s.summary.net_return }))}
        label="Net return per seed, sorted"
        height={90}
        format={(x) => pctSigned(x, 2)}
      />
      <div className="max-h-80 overflow-y-auto">
        <table className="as-table">
          <caption className="sr-only">Results per seed</caption>
          <thead>
            <tr>
              <th scope="col" className="text-right">
                Seed
              </th>
              <th scope="col">Run</th>
              <th scope="col" className="text-right">
                Net return
              </th>
              <th scope="col" className="text-right">
                Trades
              </th>
              <th scope="col" className="text-right">
                Expectancy
              </th>
              <th scope="col" className="text-right">
                Sharpe
              </th>
              <th scope="col" className="text-right">
                Max DD
              </th>
              <th scope="col">Output hash</th>
            </tr>
          </thead>
          <tbody>
            {r.seeds.map((s) => {
              const n = s.summary.overall.trades;
              return (
                <tr key={s.seed}>
                  <td className="num max-w-none">{int(s.seed)}</td>
                  <td className="mono max-w-none">
                    <Link to={`/evaluation?run=${s.run_id}`}>{s.run_id}</Link>
                  </td>
                  <td className="num max-w-none">{pctSigned(s.summary.net_return, 2)}</td>
                  <td className="num max-w-none">{int(n)}</td>
                  <td className="num max-w-none">
                    {gate(s.summary.overall.expectancy_r, n, (x) => rMultiple(x)).text}
                  </td>
                  <td className="num max-w-none">{gate(s.summary.sharpe, n, (x) => num(x, 2)).text}</td>
                  <td className="num max-w-none">{pctSigned(-s.summary.max_drawdown, 1)}</td>
                  <td className="mono max-w-none text-muted" title={s.output_hash}>
                    {s.output_hash.slice(0, 8)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}

export function ReportView({ id }: { id: string }) {
  const [sp, setSp] = useSearchParams();
  const q = useBacktest(id);
  const item = useBacktests().data?.find((b) => b.report_id === id);
  const close = () => {
    const next = new URLSearchParams(sp);
    next.delete('report');
    setSp(next);
  };
  const r = q.data;
  const header = (
    <div className="flex flex-wrap items-center gap-2">
      <Button onClick={close}>← All backtests</Button>
      <h2 className="m-0 text-section font-semibold">
        Report <span className="mono">{id}</span>
        {r?.label ? ` · ${r.label}` : ''}
      </h2>
      {(r || item) && <StateBadge state={r?.status ?? item?.status ?? 'running'} />}
    </div>
  );
  if (!r && isStillRunning(q.error)) {
    const p = item ? backtestProgress(item) : null;
    return (
      <div className="flex flex-col gap-3">
        {header}
        <Card title="Running">
          <p className="m-0 flex flex-wrap items-center gap-3 text-row" data-testid="backtest-running">
            {p ? <ProgressBar fraction={p.fraction} text={p.text} /> : 'Waiting for the first seed.'}
            <span className="text-meta text-muted">The report appears when every seed has finished.</span>
          </p>
        </Card>
      </div>
    );
  }
  if (q.error)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <ErrorBox error={q.error} onRetry={() => void q.refetch()} />
      </div>
    );
  if (!r)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <Skeleton rows={10} />
      </div>
    );
  const dsr = dsrText(r);
  const by = parseGroupBy(sp.get('rby'));
  const groups = r.groups.find((g) => g.by === by)?.stats;
  const p = backtestProgress({
    status: r.status,
    seeds_total: item?.seeds_total ?? Math.max(r.seeds.length, 1),
    seeds_done: r.seeds.length,
    error: item?.error ?? null,
  });
  return (
    <div className="flex min-w-0 flex-col gap-3">
      {header}
      <ResultNotice
        notice={r.notice}
        extra={<span className="text-meta text-muted">market model v{int(r.market_model_version)}</span>}
      />
      <dl className="m-0 grid grid-cols-2 gap-2 lg:grid-cols-4">
        <div className="rounded-2 border border-border bg-surface px-3 py-2">
          <dt className="text-meta text-muted">Seeds</dt>
          <dd className="m-0 font-semibold tabular">
            {r.status === 'running' ? (
              <ProgressBar fraction={p.fraction} text={`${int(r.seeds.length)} done`} />
            ) : (
              int(r.seeds.length)
            )}
          </dd>
        </div>
        <div className="rounded-2 border border-border bg-surface px-3 py-2">
          <dt className="text-meta text-muted">Positive net result</dt>
          <dd className="m-0 font-semibold tabular">{positiveText(r)}</dd>
        </div>
        <div className="rounded-2 border border-border bg-surface px-3 py-2" data-testid="dsr">
          <dt className="text-meta text-muted">Deflated Sharpe</dt>
          <dd className="m-0 tabular">
            <span className="font-semibold">{dsr.value}</span>{' '}
            <span className="text-meta text-muted">{dsr.detail}</span>
          </dd>
        </div>
        <div className="min-w-0 rounded-2 border border-border bg-surface px-3 py-2">
          <dt className="text-meta text-muted">Config hash</dt>
          <dd className="m-0 truncate mono text-row" title={r.config_hash}>
            {r.config_hash}
          </dd>
        </div>
      </dl>
      {r.status === 'running' && (
        <p className="m-0 text-meta text-muted">
          Running: figures below cover the finished seeds and refresh every second.
        </p>
      )}
      <div className="grid min-w-0 items-start gap-3 xl:grid-cols-2">
        <Card title="Across seeds">
          {r.seeds.length === 0 ? <p className="m-0 text-muted">No seed has finished yet.</p> : <Spread r={r} />}
        </Card>
        <Card title="Per seed">
          {r.seeds.length === 0 ? <p className="m-0 text-muted">No seed has finished yet.</p> : <Seeds r={r} />}
        </Card>
      </div>
      <Card title="Equity across seeds">
        {r.equity_band.length === 0 ? (
          <p className="m-0 text-muted">No session has finished yet.</p>
        ) : (
          <EquityBandView r={r} />
        )}
      </Card>
      <Card title={`Pooled over all seeds · ${int(r.pooled.sessions)} sessions`}>
        <HeadlineTiles summary={r.pooled} />
      </Card>
      <Card title="Pooled attribution">
        <Attribution
          rows={groups ?? []}
          byParam="rby"
          bys={r.groups.map((g) => g.by)}
          caption="Pooled attribution"
          pNote={calibrationNote(r.calibration)}
        />
      </Card>
      <Card title="Calibration of P(target), pooled">
        <CalibrationPanel report={r.calibration} />
      </Card>
      <Card title="Truth report, pooled">
        <TruthPanel report={r.truth} />
      </Card>
    </div>
  );
}
