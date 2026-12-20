/**
 * The Truth tab (docs/12 §6.2, docs/04 §8): the generator's hidden labels for one symbol-day next to what inference
 * said at the time, kept in two clearly separate columns, with lead time. For a day the clock has not passed the
 * server answers 409; the tab explains why and offers an explicit reveal that warns it marks the run.
 */
import { useState } from 'react';
import { useSearchParams } from 'react-router';
import { ApiError } from '../../lib/api.ts';
import { prob as probText } from '../../lib/format.ts';
import { etInstant, formatDay, formatTime, toTs } from '../../lib/time.ts';
import type { TradingDay } from '../../lib/types.ts';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { Badge, Button, Card, Dialog, Empty, ErrorBox, Field, Missing, Skeleton } from '../../ui/kit.tsx';
import { patternLabel, truthRows, truthView } from './model.ts';
import { useInferenceHistory, useTruth } from './queries.ts';

export function TruthTab({ ticker, today, readOnly }: { ticker: string; today: TradingDay | null; readOnly: boolean }) {
  const [sp, setSp] = useSearchParams();
  const dayParam = sp.get('day');
  const day = dayParam && /^\d{4}-\d{2}-\d{2}$/.test(dayParam) ? dayParam : today;
  const [revealed, setRevealed] = useState<Record<string, boolean>>({});
  const reveal = !!(day && revealed[`${ticker}|${day}`]);
  const [confirm, setConfirm] = useState(false);
  const truth = useTruth(ticker, day, reveal);
  const from = day ? toTs(etInstant(day, 4, 0)) : undefined;
  const to = day ? toTs(etInstant(day, 20, 0)) : undefined;
  const history = useInferenceHistory(ticker, from, to);
  const setDay = (d: string) => {
    const q = new URLSearchParams(sp);
    if (!d || d === today) q.delete('day');
    else q.set('day', d);
    setSp(q, { replace: true });
  };

  const hidden = truth.error instanceof ApiError && truth.error.status === 409;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-end gap-3">
        <Field label="Trading day" hint={today ? `Today in the run: ${formatDay(today)}` : undefined}>
          <input type="date" value={day ?? ''} onChange={(e) => setDay(e.target.value)} className="w-40" />
        </Field>
        {reveal && (
          <Badge tone="warn" title="This run is marked truth_revealed">
            ! REVEALED EARLY · run marked truth_revealed
          </Badge>
        )}
      </div>

      {!day ? (
        <Empty title="No trading day yet.">The truth tab needs a day; the run has no bars yet.</Empty>
      ) : truth.isLoading ? (
        <Skeleton rows={8} />
      ) : hidden ? (
        <section
          aria-labelledby="truth-hidden-h"
          className="flex flex-col gap-2 rounded-2 border border-warn bg-warn-bg p-4"
          data-testid="truth-hidden"
        >
          <h3 id="truth-hidden-h" className="m-0 text-section font-semibold text-text">
            Truth for {formatDay(day)} is hidden until the clock has passed the day
          </h3>
          <p className="m-0 max-w-3xl text-text">
            The generator's labels (day type, episode, drift profile) are kept from the console while the session is
            running, so inference is never judged — or steered — by what it could not have known. They appear here once
            the session is over.
          </p>
          <p className="m-0 max-w-3xl text-text">
            You can reveal them now. Doing so <strong>marks this run as truth_revealed</strong>; the mark is permanent
            and is shown wherever the run's results are reported.
          </p>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="danger" onClick={() => setConfirm(true)} disabled={readOnly} data-testid="truth-reveal">
              Reveal truth for {ticker} on {day}…
            </Button>
            {readOnly && (
              <span className="text-meta text-text">Stored runs are read-only; reveal is for paper runs.</span>
            )}
          </div>
          <p className="m-0 text-meta text-muted">
            Server: {truth.error instanceof ApiError ? truth.error.errorText() : ''}
          </p>
        </section>
      ) : truth.error ? (
        <ErrorBox error={truth.error} onRetry={() => void truth.refetch()} title="Could not load the truth labels." />
      ) : truth.data ? (
        <TruthCompare
          ticker={ticker}
          truth={truth.data}
          history={history.data}
          historyError={history.error}
          historyLoading={history.isLoading}
        />
      ) : null}

      <Dialog
        open={confirm}
        onClose={() => setConfirm(false)}
        title="Reveal the hidden labels early?"
        actions={
          <>
            <Button onClick={() => setConfirm(false)}>Cancel</Button>
            <Button
              variant="danger"
              onClick={() => {
                setConfirm(false);
                if (day) setRevealed((r) => ({ ...r, [`${ticker}|${day}`]: true }));
              }}
              data-testid="truth-reveal-confirm"
            >
              Reveal and mark the run
            </Button>
          </>
        }
      >
        <p className="m-0">
          This shows the generator's day type and episode for {ticker} on {day} before the session is over. The run will
          be marked <span className="mono">truth_revealed</span> permanently, and its evaluation will say so.
        </p>
      </Dialog>
    </div>
  );
}

function TruthCompare({
  ticker,
  truth,
  history,
  historyError,
  historyLoading,
}: {
  ticker: string;
  truth: NonNullable<ReturnType<typeof useTruth>['data']>;
  history: ReturnType<typeof useInferenceHistory>['data'];
  historyError: unknown;
  historyLoading: boolean;
}) {
  const v = truthView(history ?? [], truth);
  return (
    <div className="grid gap-3 lg:grid-cols-2">
      <Card title="What inference said at the time" className="min-w-0">
        <p className="m-0 mb-2 text-meta text-muted">
          Day-type posterior at the scoring times, from snapshots stored during the session (latest at or before each
          time). Nothing in this column could see the labels.
        </p>
        {historyError ? (
          <ErrorBox error={historyError} title="Could not load the inference history." />
        ) : historyLoading ? (
          <Skeleton rows={5} />
        ) : v.snapshots === 0 ? (
          <Empty title="No inference snapshots stored for this day.">
            The comparison needs the inference history of {ticker} on {truth.day}.
          </Empty>
        ) : (
          <>
            <table className="as-table" data-testid="truth-inference">
              <caption className="sr-only">Inference at the scoring times</caption>
              <thead>
                <tr>
                  <th scope="col">Time</th>
                  <th scope="col">Top day type</th>
                  <th scope="col">P(top)</th>
                  <th scope="col">P(true: {patternLabel(truth.day_type)})</th>
                  <th scope="col">Match</th>
                </tr>
              </thead>
              <tbody>
                {v.checkpoints.map((c) => (
                  <tr key={c.at}>
                    <th scope="row" className="static h-row bg-transparent font-normal tabular text-text">
                      {c.at}
                      {c.snapshotAt && <span className="ml-1 text-meta text-muted">({formatTime(c.snapshotAt)})</span>}
                    </th>
                    <td>
                      {c.top ? (
                        patternLabel(c.top)
                      ) : (
                        <Missing why="No snapshot covers this time (not reached, or before the first)" />
                      )}
                    </td>
                    <td className="max-w-none">
                      <ProbCell prob={c.topProb} label={`P(${patternLabel(c.top)}) at ${c.at}`} />
                    </td>
                    <td className="max-w-none">
                      <ProbCell prob={c.trueProb} label={`P(${patternLabel(truth.day_type)}) at ${c.at}`} />
                    </td>
                    <td>{c.hit === null ? <Missing why="No snapshot" /> : c.hit ? '✓ yes' : '✕ no'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <dl className="m-0 mt-3 grid grid-cols-[12rem_minmax(0,1fr)] gap-x-3 gap-y-1 text-row">
              <dt className="text-muted">Lead time</dt>
              <dd className="m-0 tabular" data-testid="truth-lead">
                {v.leadMinutes === null
                  ? 'Never settled on the true day type'
                  : `${v.leadMinutes} min after the open (from ${formatTime(v.leadFrom)})`}
              </dd>
              <dt className="text-muted">Top episode (latest)</dt>
              <dd className="m-0">
                {patternLabel(v.episodeTop)} · {probText(v.episodeTopProb).text}
              </dd>
              <dt className="text-muted">P(true episode)</dt>
              <dd className="m-0">{probText(v.episodeTrueProb).text}</dd>
              <dt className="text-muted">Snapshots that day</dt>
              <dd className="m-0 tabular">{v.snapshots}</dd>
            </dl>
          </>
        )}
      </Card>
      <Card title="What the generator did" className="min-w-0">
        <p className="m-0 mb-2 text-meta text-muted">
          Hidden labels of the synthetic market for {ticker} on {formatDay(truth.day)}. These drove the price path;
          inference never reads them.
        </p>
        <dl className="m-0 grid grid-cols-[12rem_minmax(0,1fr)] gap-x-3 gap-y-1 text-row" data-testid="truth-generator">
          {truthRows(truth).map((r) => (
            <div key={r.label} className="contents">
              <dt className="text-muted">{r.label}</dt>
              <dd className="m-0 break-words tabular">{r.value}</dd>
            </div>
          ))}
        </dl>
      </Card>
    </div>
  );
}
