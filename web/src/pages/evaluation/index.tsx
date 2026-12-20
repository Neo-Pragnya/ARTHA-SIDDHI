/**
 * Evaluation (docs/12 §6.6): headline results with sample sizes, equity and daily results, attribution, calibration,
 * distributions, abstention coverage and the trades behind them, for the active run or `?run=` (a stored run).
 * Grouping (`by`), table sort/filter/selection live in the URL.
 */

import { Link, useSearchParams } from 'react-router';
import { sessionBars } from '../../lib/adapt/evaluation.ts';
import { ApiError, useRunId } from '../../lib/api.ts';
import { int, moneySigned } from '../../lib/format.ts';
import { CURRENT } from '../../lib/keys.ts';
import { isExercise, isNullMarket, resultNotice } from '../../lib/notice.ts';
import { useTrades } from '../../lib/queries.ts';
import { formatDateTime, formatDay } from '../../lib/time.ts';
import { EquityChart } from '../../ui/charts/EquityChart.tsx';
import { SignedBars } from '../../ui/charts/stats.tsx';
import { Card, Empty, ErrorBox, PageHeader, Skeleton } from '../../ui/kit.tsx';
import { ResultNotice } from '../../ui/ResultNotice.tsx';
import { useMeta } from '../../ui/shell/queries.ts';
import { NoActiveRun } from '../../ui/shell/RunGate.tsx';
import { withRun } from '../../ui/shell/screens.ts';
import { Attribution } from './Attribution.tsx';
import { CalibrationPanel } from './Calibration.tsx';
import { CoveragePanel } from './Coverage.tsx';
import { Excursions, RHistogram } from './Distributions.tsx';
import { calibrationNote, dailyBars, parseGroupBy } from './model.ts';
import {
  useCalibration,
  useEquity,
  useEvalSummary,
  useEvaluationLive,
  useGroups,
  useRun,
  useSessionEquity,
} from './queries.ts';
import { HeadlineTiles } from './Tiles.tsx';
import { TradesTable } from './Trades.tsx';

const SUB = 'Results, attribution and calibration on the synthetic market.';

function DailyResults({ run }: { run: string }) {
  const q = useGroups(run, 'day');
  const sessions = useSessionEquity(run);
  const summary = useEvalSummary(run);
  if (q.error) return <ErrorBox error={q.error} onRetry={() => void q.refetch()} />;
  if (!q.data) return <Skeleton rows={4} />;
  // Every session, from the equity at each close; the day groups alone only know days with closed trades.
  const fromSessions =
    sessions.data && summary.data ? sessionBars(sessions.data, summary.data.start_equity, q.data) : [];
  const bars = fromSessions.length > 0 ? fromSessions : dailyBars(q.data);
  if (bars.length === 0) return <Empty title="No session has closed yet." />;
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <SignedBars values={bars} label="Net result per session" height={180} format={(x) => moneySigned(x)} />
      <details>
        <summary className="cursor-pointer text-meta text-muted">Daily results as a table</summary>
        <table className="as-table mt-1">
          <caption className="sr-only">Net result per session</caption>
          <thead>
            <tr>
              <th scope="col">Session</th>
              <th scope="col" className="text-right">
                Trades
              </th>
              <th scope="col" className="text-right">
                Net
              </th>
            </tr>
          </thead>
          <tbody>
            {bars.map((b) => (
              <tr key={b.key}>
                <td>{formatDay(b.day)}</td>
                <td className="num">{int(b.trades)}</td>
                <td className="num">{moneySigned(b.value)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </div>
  );
}

function Equity({ run }: { run: string }) {
  const q = useEquity(run);
  if (q.error) return <ErrorBox error={q.error} onRetry={() => void q.refetch()} />;
  if (!q.data) return <Skeleton className="h-56" />;
  if (q.data.length < 2) return <Empty title="Not enough equity points to draw a curve yet." />;
  return (
    <div className="flex flex-col gap-1">
      <EquityChart points={q.data} height={220} label={`Equity curve with drawdown beneath, ${q.data.length} points`} />
      <p className="m-0 text-meta text-muted tabular">
        {int(q.data.length)} points · drawdown shaded beneath · times in ET
      </p>
    </div>
  );
}

export default function EvaluationPage() {
  const run = useRunId();
  const [sp] = useSearchParams();
  const by = parseGroupBy(sp.get('by'));
  useEvaluationLive(run);
  const summary = useEvalSummary(run);
  const info = useRun(run);
  const groups = useGroups(run, by);
  const calibration = useCalibration(run);
  const trades = useTrades(run);
  const meta = useMeta();

  if (summary.error instanceof ApiError && summary.error.status === 404 && run === CURRENT) {
    return (
      <div>
        <PageHeader title="Evaluation" subtitle={SUB} />
        <div className="px-4 pb-4">
          <NoActiveRun>Evaluation reads the active paper run, or a stored run chosen in Lab.</NoActiveRun>
        </div>
      </div>
    );
  }

  const s = summary.data;
  const label = info.data?.config.label;
  // The server's notice for the active run; for a stored run the same words built from its configuration.
  const notice =
    run === CURRENT && meta.data && meta.data.active_run?.run_id === info.data?.config.id
      ? meta.data.notice
      : resultNotice(isExercise(info.data?.config), isNullMarket(info.data?.config));
  const subtitle = (
    <>
      {label ? `${label} · ` : ''}
      <span className="mono">{info.data?.config.id ?? run}</span>
      {s ? ` · as of ${formatDateTime(s.as_of)} · ${int(s.sessions)} sessions · synthetic market` : ` · ${SUB}`}
    </>
  );
  const tradeRows = trades.data ?? [];

  return (
    <div className="flex flex-col pb-6">
      <PageHeader
        title="Evaluation"
        subtitle={subtitle}
        actions={
          <Link to={withRun('/lab', `?${sp}`)} className="text-row">
            Runs and backtests in Lab
          </Link>
        }
      />
      <div className="flex min-w-0 flex-col gap-3 px-4">
        {info.data && <ResultNotice notice={notice} truthRevealed={info.data.truth_revealed ?? false} />}
        {summary.error ? (
          <ErrorBox error={summary.error} title="Could not load the results." onRetry={() => void summary.refetch()} />
        ) : (
          <HeadlineTiles summary={s} loading={summary.isLoading} />
        )}
        <div className="grid min-w-0 gap-3 xl:grid-cols-5">
          <Card title="Equity" className="xl:col-span-3">
            <Equity run={run} />
          </Card>
          <Card title="Daily results" className="xl:col-span-2">
            <DailyResults run={run} />
          </Card>
        </div>
        <Card title="Attribution">
          <Attribution
            rows={groups.data}
            loading={groups.isLoading}
            fetching={groups.isFetching}
            error={groups.error}
            onRetry={() => void groups.refetch()}
            pNote={calibrationNote(calibration.data)}
          />
        </Card>
        <Card title="Calibration of P(target)">
          {calibration.error ? (
            <ErrorBox error={calibration.error} onRetry={() => void calibration.refetch()} />
          ) : calibration.data ? (
            <CalibrationPanel report={calibration.data} burnIn={info.data ? info.data.burn_in : undefined} />
          ) : (
            <Skeleton rows={8} />
          )}
        </Card>
        <div className="grid min-w-0 gap-3 lg:grid-cols-2 2xl:grid-cols-3">
          <Card title="Distribution of R">
            {trades.error ? (
              <ErrorBox error={trades.error} onRetry={() => void trades.refetch()} />
            ) : trades.data ? (
              <RHistogram trades={tradeRows} />
            ) : (
              <Skeleton className="h-32" />
            )}
          </Card>
          <Card title="MAE against MFE">
            {trades.error ? (
              <ErrorBox error={trades.error} onRetry={() => void trades.refetch()} />
            ) : trades.data ? (
              <Excursions trades={tradeRows} />
            ) : (
              <Skeleton className="h-48" />
            )}
          </Card>
          <Card title="Abstention coverage" className="lg:col-span-2 2xl:col-span-1">
            {summary.error ? (
              <ErrorBox error={summary.error} onRetry={() => void summary.refetch()} />
            ) : s ? (
              <CoveragePanel summary={s} />
            ) : (
              <Skeleton rows={6} />
            )}
          </Card>
        </div>
        <Card title={`Closed trades${trades.data ? ` · n=${int(trades.data.length)}` : ''}`}>
          <TradesTable
            trades={trades.data}
            loading={trades.isLoading}
            error={trades.error}
            onRetry={() => void trades.refetch()}
          />
        </Card>
      </div>
    </div>
  );
}
