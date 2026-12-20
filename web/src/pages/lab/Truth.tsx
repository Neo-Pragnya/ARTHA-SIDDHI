/**
 * Truth (docs/12 §6.7, docs/11 §5): inference scored against the generator's hidden labels — regime, the
 * retrospective labeller's confusion matrix, the day-type posterior through the day, episodes, volatility and plans by
 * true day type. Only for completed sessions; synthetic runs only. The run is `?truth=` (default: the active run).
 */
import type { ReactNode } from 'react';
import { useSearchParams } from 'react-router';
import { codeText, int, num, pct, rMultiple } from '../../lib/format.ts';
import type { TruthReport } from '../../lib/types.ts';
import { Card, Empty, ErrorBox, Skeleton } from '../../ui/kit.tsx';
import { useRuns, useTruth } from './queries.ts';
import { confusionView, dayTypeRows, hasTruth, scoreRows, VERDICT_TEXT } from './truth-model.ts';

function Th({ children, right }: { children: ReactNode; right?: boolean }) {
  return (
    <th scope="col" className={right ? 'text-right' : undefined}>
      {children}
    </th>
  );
}

export function TruthPanel({ report }: { report: TruthReport }) {
  if (!hasTruth(report))
    return (
      <Empty title="No completed session to score yet.">
        Truth is scored after a session closes, never during it. Pick a completed run above, or step the clock past the
        close.
      </Empty>
    );
  const cm = confusionView(report.labeller);
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <p className="m-0 text-meta text-muted tabular" data-testid="truth-n">
        {int(report.sessions)} sessions scored · labels come from the synthetic generator and never enter the engine
      </p>
      <div className="grid min-w-0 gap-3 xl:grid-cols-2">
        <Card title="Regime, episodes and volatility">
          <table className="as-table">
            <caption className="sr-only">Scores against baselines</caption>
            <thead>
              <tr>
                <Th>Score</Th>
                <Th right>Value</Th>
                <Th right>Baseline</Th>
                <Th>Baseline is</Th>
                <Th>Against baseline</Th>
              </tr>
            </thead>
            <tbody>
              {scoreRows(report).map((r) => (
                <tr key={r.label}>
                  <th scope="row" className="font-normal text-text">
                    {r.label}
                  </th>
                  <td className="num max-w-none">{r.value}</td>
                  <td className="num max-w-none text-muted">{r.baseline}</td>
                  <td className="max-w-none text-muted">{r.baselineName}</td>
                  <td className="max-w-none">{VERDICT_TEXT[r.verdict]}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <dl className="m-0 mt-3 grid grid-cols-2 gap-x-4 gap-y-1 text-row tabular sm:grid-cols-3">
            <dt className="text-muted">Regime change delay</dt>
            <dd className="m-0 sm:col-span-2">
              {report.regime_mean_delay === null ? '—' : `${num(report.regime_mean_delay, 1)} sessions (mean)`}
            </dd>
            <dt className="text-muted">Episode top-1</dt>
            <dd className="m-0 sm:col-span-2">{pct(report.episode_top1)}</dd>
            <dt className="text-muted">Volatility</dt>
            <dd className="m-0 sm:col-span-2">
              correlation {num(report.vol_corr, 2)} · forecast / true {num(report.vol_ratio, 2)}× · MAPE{' '}
              {pct(report.vol_mape)}
            </dd>
          </dl>
        </Card>
        <Card title={`Retrospective labeller · accuracy ${pct(report.labeller_accuracy)} · n=${int(cm.total)}`}>
          <div className="overflow-x-auto">
            <table className="as-table">
              <caption className="sr-only">
                Confusion matrix: rows are the true day type, columns the labeller's call
              </caption>
              <thead>
                <tr>
                  <th scope="col">True ↓ / called →</th>
                  {cm.labels.map((l) => (
                    <th key={l} scope="col" className="text-right">
                      {l}
                    </th>
                  ))}
                  <Th right>n</Th>
                </tr>
              </thead>
              <tbody>
                {cm.rows.map((r) => (
                  <tr key={r.truth}>
                    <th scope="row" className="font-normal text-text">
                      {r.truth}
                    </th>
                    {r.cells.map((c, j) => (
                      <td
                        key={cm.labels[j]}
                        className={`num max-w-none ${c.diagonal ? 'bg-accent-bg font-semibold' : ''}`}
                        title={`${c.share} of true ${r.truth}`}
                      >
                        {int(c.n)}
                        {c.diagonal && <span className="sr-only"> (correct)</span>}
                      </td>
                    ))}
                    <td className="num max-w-none text-muted">{int(r.total)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="m-0 mt-1 text-meta text-muted">Rows: true day type. Shaded diagonal: correct calls.</p>
        </Card>
      </div>
      <div className="grid min-w-0 gap-3 xl:grid-cols-2">
        <Card title="Day-type posterior through the day">
          <table className="as-table">
            <caption className="sr-only">Day-type log loss and top-1 accuracy by time</caption>
            <thead>
              <tr>
                <Th>At</Th>
                <Th right>n</Th>
                <Th right>Log loss</Th>
                <Th right>Uniform</Th>
                <Th right>Class freq.</Th>
                <Th right>Top-1</Th>
                <Th>Beats both</Th>
              </tr>
            </thead>
            <tbody>
              {dayTypeRows(report).map((d) => (
                <tr key={d.at}>
                  <td className="max-w-none">{d.at}</td>
                  <td className="num max-w-none">{d.n}</td>
                  <td className="num max-w-none">{d.logLoss}</td>
                  <td className="num max-w-none text-muted">{d.uniform}</td>
                  <td className="num max-w-none text-muted">{d.freq}</td>
                  <td className="num max-w-none">{d.top1}</td>
                  <td className="max-w-none">{d.beatsBoth ? '✓ yes' : '✕ no'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
        <Card title="Plans by true day type">
          {report.plans_by_true_day_type.length === 0 ? (
            <p className="m-0 text-muted">No plans in scored sessions.</p>
          ) : (
            <table className="as-table">
              <caption className="sr-only">Plans by strategy and true day type</caption>
              <thead>
                <tr>
                  <Th>Strategy</Th>
                  <Th>True day type</Th>
                  <Th right>Plans</Th>
                  <Th right>Entered</Th>
                  <Th right>Target rate</Th>
                  <Th right>Mean R</Th>
                </tr>
              </thead>
              <tbody>
                {report.plans_by_true_day_type.map((p) => (
                  <tr key={`${p.strategy}-${p.true_type}`}>
                    <td className="mono">{p.strategy}</td>
                    <td>{codeText(p.true_type)}</td>
                    <td className="num">{int(p.plans)}</td>
                    <td className="num">{int(p.entered)}</td>
                    <td className="num">
                      {p.target_rate === null ? '—' : pct(p.target_rate)}
                      {p.entered < 30 && <span className="text-muted"> (n={int(p.entered)})</span>}
                    </td>
                    <td className="num">{rMultiple(p.mean_r)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Card>
      </div>
    </div>
  );
}

export function TruthTab() {
  const [sp, setSp] = useSearchParams();
  const runs = useRuns();
  const run = sp.get('truth') ?? 'current';
  const truth = useTruth(run);
  const choices = (runs.data ?? []).filter((r) => r.config.mode === 'paper' || r.sessions_done > 0);
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <label className="flex items-center gap-2 text-row">
        <span className="text-muted">Run</span>
        <select
          aria-label="Run to score"
          className="as-input"
          value={run}
          onChange={(e) => {
            const next = new URLSearchParams(sp);
            if (e.target.value === 'current') next.delete('truth');
            else next.set('truth', e.target.value);
            setSp(next, { replace: true });
          }}
        >
          <option value="current">Active run</option>
          {choices.map((r) => (
            <option key={r.config.id} value={r.config.id}>
              {r.config.id} · {r.config.label ?? r.config.mode} · {r.sessions_done} sessions
            </option>
          ))}
        </select>
      </label>
      {truth.error ? (
        <ErrorBox error={truth.error} onRetry={() => void truth.refetch()} />
      ) : truth.data ? (
        <TruthPanel report={truth.data} />
      ) : (
        <Skeleton rows={8} />
      )}
    </div>
  );
}
