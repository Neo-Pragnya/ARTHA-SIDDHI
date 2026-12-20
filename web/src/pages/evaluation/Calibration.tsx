/**
 * Calibration (docs/12 §6.6, docs/07 §7): the reliability diagram of stated P(target) against outcomes with each
 * bin's count and 90 % interval, the adjacent bin table, Brier score and log loss against the base-rate baseline,
 * calibration status counts and Brier by strategy. Cases are shadow-resolved plans, not only funded trades; the
 * panel says how many came from burn-in sessions and from shadow plans, and states the run's burn-in summary.
 */
import { CALIBRATION_LABEL, int, num, pct } from '../../lib/format.ts';
import type { BurnInSummary, CalibrationReport } from '../../lib/types.ts';
import { Reliability } from '../../ui/charts/svg.tsx';
import { Badge, Empty, StateBadge } from '../../ui/kit.tsx';
import { binSummary, burnInText, calibrationScores, caseSourcesText, MIN_TRADES } from './model.ts';

/** Where the cases came from: the run's burn-in (when given) and the report's burn-in / shadow / real split. */
function Sources({ report, burnIn }: { report: CalibrationReport; burnIn?: BurnInSummary | null }) {
  return (
    <div className="flex flex-col gap-0.5 text-meta" data-testid="calibration-sources">
      {burnIn !== undefined && (
        <p className="m-0" data-testid="burn-in-summary">
          {burnInText(burnIn)}
        </p>
      )}
      <p className="m-0 text-muted">{caseSourcesText(report)}</p>
    </div>
  );
}

export function CalibrationPanel({
  report,
  burnIn,
  label = 'Reliability of stated P(target)',
}: {
  report: CalibrationReport;
  /** The run's burn-in summary (`RunInfo.burn_in`); omit where there is no single run (backtest reports). */
  burnIn?: BurnInSummary | null;
  label?: string;
}) {
  const bins = binSummary(report.bins);
  if (report.n === 0) {
    return (
      <div className="flex flex-col gap-2">
        <Sources report={report} burnIn={burnIn} />
        <Empty title="No resolved plans yet.">
          Calibration is scored on plans whose outcome is known (target, stop or time-out), so it starts after the first
          resolution.
        </Empty>
      </div>
    );
  }
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Sources report={report} burnIn={burnIn} />
      <p className="m-0 flex flex-wrap items-center gap-2 text-meta text-muted tabular" data-testid="calibration-n">
        <span>
          n={int(report.n)} resolved plans · base rate {pct(report.base_rate)} · {bins.filled} of {report.bins.length}{' '}
          bins filled
          {bins.empty > 0 ? ` (${bins.empty} empty, shown as —)` : ''}
        </span>
        {report.n < MIN_TRADES && (
          <Badge tone="warn">
            <span aria-hidden="true">⚠</span> n too small to judge calibration
          </Badge>
        )}
      </p>
      <div className="flex min-w-0 flex-wrap items-start gap-6">
        <div className="flex min-w-0 flex-col gap-1">
          <Reliability bins={report.bins} label={label} size={220} intervals />
          <p className="m-0 max-w-prose text-meta text-muted">
            Across: stated P(target); up: observed frequency. Dashed: perfect calibration. Whiskers: 90% Wilson
            interval; dot area grows with the bin's count.
          </p>
        </div>
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          <table className="as-table w-auto">
            <caption className="sr-only">Scores against the base-rate baseline</caption>
            <thead>
              <tr>
                <th scope="col">Score</th>
                <th scope="col" className="text-right">
                  Value
                </th>
                <th scope="col" className="text-right">
                  Baseline
                </th>
                <th scope="col">Against baseline</th>
              </tr>
            </thead>
            <tbody>
              {calibrationScores(report).map((s) => (
                <tr key={s.label}>
                  <th scope="row" className="font-normal text-text">
                    {s.label}
                  </th>
                  <td className="num max-w-none">{s.value}</td>
                  <td className="num max-w-none text-muted">{s.baseline}</td>
                  <td className="max-w-none">
                    <span aria-hidden="true">{s.mark} </span>
                    {s.verdict}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="flex flex-wrap items-center gap-2 text-meta text-muted">
            <span>Status of the probabilities used:</span>
            {report.status_counts.map((c) => (
              <span key={c.status} className="inline-flex items-center gap-1 tabular">
                <StateBadge
                  state={c.status}
                  label={CALIBRATION_LABEL[c.status]}
                  tone={c.status === 'calibrated' ? 'ok' : c.status === 'shrunk' ? 'neutral' : 'warn'}
                />
                n={int(c.count)}
              </span>
            ))}
          </div>
          {report.by_strategy.length > 0 && (
            <table className="as-table w-auto">
              <caption className="sr-only">Brier score by strategy</caption>
              <thead>
                <tr>
                  <th scope="col">Strategy</th>
                  <th scope="col" className="text-right">
                    n
                  </th>
                  <th scope="col" className="text-right">
                    Brier
                  </th>
                  <th scope="col" className="text-right">
                    Baseline
                  </th>
                  <th scope="col">Against baseline</th>
                  <th scope="col" className="text-right" title="End-of-run playbook offset against the pooled map">
                    Offset δ
                  </th>
                  <th scope="col" className="text-right" title="Weight of the offset, n / (n + 50)">
                    Weight w
                  </th>
                </tr>
              </thead>
              <tbody>
                {report.by_strategy.map((x) => (
                  <tr key={x.id}>
                    <th scope="row" className="mono font-normal text-text">
                      {x.id}
                    </th>
                    <td className="num max-w-none">{int(x.n)}</td>
                    <td className="num max-w-none">{num(x.brier, 3)}</td>
                    <td className="num max-w-none text-muted">{num(x.brier_baseline, 3)}</td>
                    <td className="max-w-none">
                      {x.n < MIN_TRADES ? (
                        <span className="text-muted">n too small</span>
                      ) : x.brier < x.brier_baseline ? (
                        '✓ better'
                      ) : (
                        '✕ worse'
                      )}
                    </td>
                    <td className="num max-w-none">{num(x.offset_delta ?? 0, 3)}</td>
                    <td className="num max-w-none text-muted">{num(x.offset_weight ?? 0, 2)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
    </div>
  );
}
