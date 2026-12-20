/**
 * Paired comparison of two backtest reports (WP-46 §5, docs/04 §8a): for net return, expectancy, max drawdown and
 * trades, the mean difference B − A over seeds with its 90 % bootstrap interval, and the per-seed values. Both reports
 * must have run the same seeds, sessions, first day, burn-in and market; otherwise the server refuses (`422`) and the
 * view offers the unpaired comparison. `?pair=a,b` and `unpaired=1` in the URL.
 */
import { useState } from 'react';
import { useSearchParams } from 'react-router';
import { ApiError } from '../../../lib/api.ts';
import type { BacktestListItem } from '../../../lib/types.ts';
import { Button, Card, ErrorBox, Field, Skeleton } from '../../../ui/kit.tsx';
import { ResultNotice } from '../../../ui/ResultNotice.tsx';
import { metricRows, parsePair, seedRows } from './model.ts';
import { useComparison } from './queries.ts';

/** Two report pickers and Compare (on the Backtests tab). */
export function PairPicker({ items }: { items: readonly BacktestListItem[] }) {
  const [sp, setSp] = useSearchParams();
  const done = items.filter((b) => b.status === 'completed');
  const [a, setA] = useState('');
  const [b, setB] = useState('');
  const open = () => {
    const next = new URLSearchParams(sp);
    next.set('pair', `${a},${b}`);
    next.delete('unpaired');
    setSp(next);
  };
  const label = (x: BacktestListItem) => `${x.report_id}${x.label ? ` · ${x.label}` : ''} · ${x.seeds} seeds`;
  return (
    <div className="flex flex-wrap items-end gap-3" data-testid="pair-picker">
      <Field label="Report A">
        <select value={a} onChange={(e) => setA(e.target.value)} className="w-72">
          <option value="">Choose a completed report</option>
          {done.map((x) => (
            <option key={x.report_id} value={x.report_id}>
              {label(x)}
            </option>
          ))}
        </select>
      </Field>
      <Field label="Report B">
        <select value={b} onChange={(e) => setB(e.target.value)} className="w-72">
          <option value="">Choose a completed report</option>
          {done.map((x) => (
            <option key={x.report_id} value={x.report_id}>
              {label(x)}
            </option>
          ))}
        </select>
      </Field>
      <Button variant="primary" disabled={!a || !b || a === b} onClick={open}>
        Compare by seed
      </Button>
      <span className="text-meta text-muted">B − A per seed; both reports must have run the same seeds.</span>
    </div>
  );
}

export function PairView() {
  const [sp, setSp] = useSearchParams();
  const pair = parsePair(sp.get('pair'));
  const unpaired = sp.get('unpaired') === '1';
  const q = useComparison(pair, unpaired);
  const set = (changes: Record<string, string | null>) => {
    const next = new URLSearchParams(sp);
    for (const [k, v] of Object.entries(changes)) {
      if (v === null) next.delete(k);
      else next.set(k, v);
    }
    setSp(next);
  };
  const header = (
    <div className="flex flex-wrap items-center gap-2">
      <Button onClick={() => set({ pair: null, unpaired: null })}>← All backtests</Button>
      <h2 className="m-0 text-section font-semibold">
        {unpaired ? 'Unpaired' : 'Paired'} comparison <span className="mono">{pair?.[0]}</span> →{' '}
        <span className="mono">{pair?.[1]}</span>
      </h2>
    </div>
  );
  if (!pair)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <ErrorBox title="Choose two different reports." error={new Error('The pair in the address is not valid.')} />
      </div>
    );
  if (q.error) {
    const refused = q.error instanceof ApiError && q.error.status === 422 && !unpaired;
    return (
      <div className="flex flex-col gap-3">
        {header}
        <ErrorBox
          title={refused ? 'These reports cannot be paired.' : 'Could not compare the reports.'}
          error={q.error}
          onRetry={refused ? undefined : () => void q.refetch()}
        />
        {refused && (
          <p className="m-0 flex flex-wrap items-center gap-2 text-row">
            <Button onClick={() => set({ unpaired: '1' })}>Compare unpaired</Button>
            <span className="text-meta text-muted">
              Unpaired: the two sets of seeds are treated as independent samples (no per-seed difference).
            </span>
          </p>
        )}
      </div>
    );
  }
  if (!q.data)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <Skeleton rows={6} />
      </div>
    );
  const c = q.data;
  const rows = metricRows(c);
  return (
    <div className="flex min-w-0 flex-col gap-3" data-testid="pair-view">
      {header}
      <ResultNotice notice={c.notice} />
      <Card
        title={`Mean difference B − A with a 90 % bootstrap interval (${c.resamples.toLocaleString('en-US')} resamples)`}
      >
        <div className="overflow-x-auto">
          <table className="as-table w-full" data-testid="pair-metrics">
            <caption className="sr-only">Mean difference per metric</caption>
            <thead>
              <tr>
                <th scope="col">Metric</th>
                <th scope="col" className="num">
                  Seeds
                </th>
                <th scope="col" className="num">
                  Mean B − A
                </th>
                <th scope="col" className="num">
                  90 % interval
                </th>
                <th scope="col">Reading</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.metric}>
                  <th scope="row" className="font-normal">
                    {r.label}
                  </th>
                  <td className="num">{r.n}</td>
                  <td className="num">{r.mean}</td>
                  <td className="num max-w-none">{r.interval}</td>
                  <td className="max-w-none text-meta">
                    {r.excludesZero === null
                      ? '—'
                      : r.excludesZero
                        ? 'interval excludes zero'
                        : 'interval includes zero: no difference shown'}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>
      {c.paired && (
        <Card title="Per seed">
          <div className="grid gap-3 lg:grid-cols-2">
            {c.metrics.map((m) => (
              <div key={m.metric} className="min-w-0 overflow-x-auto">
                <table className="as-table w-full">
                  <caption className="text-left text-row font-semibold">
                    {rows.find((r) => r.metric === m.metric)?.label ?? m.metric}
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col" className="num">
                        Seed
                      </th>
                      <th scope="col" className="num">
                        A
                      </th>
                      <th scope="col" className="num">
                        B
                      </th>
                      <th scope="col" className="num">
                        B − A
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {seedRows(m).map((s) => (
                      <tr key={s.seed}>
                        <th scope="row" className="num font-normal">
                          {s.seed}
                        </th>
                        <td className="num">{s.a}</td>
                        <td className="num">{s.b}</td>
                        <td className="num">{s.diff}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  );
}
