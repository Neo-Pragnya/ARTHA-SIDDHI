/**
 * One case (WP-46 §6): what it shows (linked to its rule and its example page on the docs site), the setup and the
 * script in words, the expectations, and two actions — Run (stored runs at speed 0, then the expectation table with
 * met or not and the observed values, and Open run) and Step through (started paused as the active paper run, stepped
 * to the decisive moment, then the Desk on the case's symbol).
 */
import { Link, useNavigate } from 'react-router';
import { ApiError } from '../../../lib/api.ts';
import type { CaseDetail, CaseResult, RunId } from '../../../lib/types.ts';
import { Badge, Button, Card, Empty, ErrorBox, Skeleton } from '../../../ui/kit.tsx';
import {
  caseScreenLinks,
  decisiveMoment,
  docsUrl,
  examplesUrl,
  minuteClock,
  scriptedSymbol,
  scriptLines,
} from './model.ts';
import { useCase, useRunCase, useRunSymbols, useStepThrough } from './queries.ts';
import { ExpectationList, ResultTable } from './ResultTable.tsx';

function OpenRunLinks({ detail, runId, controlId }: { detail: CaseDetail; runId: RunId; controlId: RunId | null }) {
  const syms = useRunSymbols(runId);
  const sym = scriptedSymbol(detail.case.run);
  const ticker = sym === null ? null : (syms.data?.find((s) => s.id === sym)?.ticker ?? null);
  const links = caseScreenLinks(ticker, runId);
  const navigate = useNavigate();
  return (
    <div className="flex flex-wrap items-center gap-2" data-testid="open-run">
      <Button variant="primary" onClick={() => navigate(links.desk)}>
        Open run{ticker ? ` on ${ticker}` : ''}
      </Button>
      <Link to={links.plans}>Plans</Link>
      <Link to={links.orders}>Orders</Link>
      <Link to={links.portfolio}>Portfolio</Link>
      {controlId && <Link to={caseScreenLinks(ticker, controlId).desk}>Control run</Link>}
      <span className="mono text-meta text-muted">{runId}</span>
    </div>
  );
}

function Worked({ worked }: { worked: unknown }) {
  if (worked === null || worked === undefined) return null;
  return (
    <details>
      <summary className="cursor-pointer text-meta text-muted">The unit test's worked numbers</summary>
      <pre className="m-0 mt-1 max-h-64 overflow-auto rounded-1 bg-inset p-2 text-meta">
        {JSON.stringify(worked, null, 2)}
      </pre>
    </details>
  );
}

export function CaseView({ id }: { id: string }) {
  const q = useCase(id);
  const run = useRunCase();
  const step = useStepThrough();
  const navigate = useNavigate();
  if (q.isPending) return <Skeleton rows={8} />;
  if (q.error)
    return (
      <ErrorBox
        title={`Could not load case ${id}.`}
        error={q.error}
        onRetry={q.error instanceof ApiError && q.error.status === 404 ? undefined : () => void q.refetch()}
      />
    );
  const d = q.data;
  if (!d) return <Empty title={`No case ${id}.`} />;
  const c = d.case;
  const mine = run.data && run.data.case_id === id ? run.data : null;
  const result: CaseResult | null = mine?.result ?? d.last;
  const moment = decisiveMoment(c, result);
  const unit = c.level === 'unit';
  const lines = scriptLines(c.run);
  return (
    <article className="flex min-w-0 flex-col gap-3" aria-labelledby="case-title" data-testid="case-view">
      <header className="flex flex-col gap-1">
        <p className="m-0 flex flex-wrap items-center gap-2 text-meta text-muted">
          <span className="mono">{c.id}</span>
          <Badge tone={unit ? 'warn' : 'muted'}>{unit ? 'unit case' : 'run case'}</Badge>
          {d.case.control && <Badge tone="muted">with control run</Badge>}
        </p>
        <h2 id="case-title" className="m-0 text-section font-semibold">
          {c.title}
        </h2>
        <p className="m-0 text-meta">
          Shows{' '}
          <a href={docsUrl(c.shows)} target="_blank" rel="noreferrer" className="mono break-all">
            {c.shows}
          </a>{' '}
          · <a href={examplesUrl(d.group)} target="_blank" rel="noreferrer">{`the ${d.group} examples page`}</a>
          <span className="text-muted"> (documentation site, served by make docs-serve)</span>
        </p>
      </header>

      <Card title="Setup">
        <div className="flex flex-col gap-2">
          {c.explain?.setup && <p className="m-0">{c.explain.setup}</p>}
          {unit ? (
            <p className="m-0 text-muted">
              Unit case ({c.unit}): {c.why_unit}
            </p>
          ) : (
            <ul className="m-0 flex flex-col gap-1 pl-5 text-meta" aria-label="The script in words">
              {lines.map((l) => (
                <li key={l} className="break-words">
                  {l}
                </li>
              ))}
            </ul>
          )}
          {moment && (
            <p className="m-0 text-meta text-muted" data-testid="decisive-moment">
              Decisive moment: {minuteClock(moment.minute)} of session {moment.dayOffset + 1}
              {moment.symbol !== null ? ` on symbol ${moment.symbol}` : ''} (the {moment.from} expectation).
            </p>
          )}
        </div>
      </Card>

      <div className="flex flex-wrap items-center gap-2">
        <Button
          variant="primary"
          busy={run.isPending}
          busyLabel="Running…"
          onClick={() => run.mutate(id)}
          data-testid="case-run"
        >
          Run
        </Button>
        <Button
          disabled={unit}
          title={unit ? 'A unit case has no run to step through.' : undefined}
          busy={step.isPending}
          busyLabel="Starting…"
          onClick={() =>
            step.mutate({ id, moment }, { onSuccess: (r) => navigate(caseScreenLinks(r.ticker, null).desk) })
          }
          data-testid="case-step"
        >
          Step through
        </Button>
        <span className="text-meta text-muted">
          {unit
            ? 'Run executes the unit test and prints its worked numbers.'
            : 'Run stores the run and checks it; Step through makes it the active paper run, paused at the decisive moment.'}
        </span>
      </div>
      {run.error && <ErrorBox title="The case could not run." error={run.error} />}
      {step.error && (
        <ErrorBox
          title={
            step.error instanceof ApiError && step.error.status === 409
              ? 'Another paper run is live: stop it in Lab › Runs, then step through again.'
              : 'Could not start the case paused.'
          }
          error={step.error}
        />
      )}

      <Card title={result ? (mine ? 'Result of this run' : 'Last result in this server') : 'Expectations'}>
        {result ? (
          <div className="flex flex-col gap-3">
            <ResultTable result={result} />
            <Worked worked={result.worked} />
            {mine?.run_id && <OpenRunLinks detail={d} runId={mine.run_id} controlId={mine.control_run_id} />}
          </div>
        ) : (
          <ExpectationList items={d.expectations} />
        )}
      </Card>

      {c.explain?.text && (
        <Card title="Why">
          <p className="m-0 whitespace-pre-line">{c.explain.text}</p>
        </Card>
      )}
    </article>
  );
}
