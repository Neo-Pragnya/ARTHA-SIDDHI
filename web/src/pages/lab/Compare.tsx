/**
 * Compare two runs (docs/12 §6.7): headline metrics side by side with the difference (B − A), ratios only where both
 * runs have 30 trades or more, and what differs in their configuration. `?compare=a,b`.
 */
import { useSearchParams } from 'react-router';
import { int } from '../../lib/format.ts';
import { Button, Card, ErrorBox, Skeleton } from '../../ui/kit.tsx';
import { compareRows, configDiff, parseCompare } from './model.ts';
import { useRunInfoOf, useSummary } from './queries.ts';

const DIR_MARK = { up: '▲', down: '▼', flat: '▪' } as const;

export function CompareView() {
  const [sp, setSp] = useSearchParams();
  const [a = null, b = null] = parseCompare(sp.get('compare'));
  const sa = useSummary(a);
  const sb = useSummary(b);
  const ia = useRunInfoOf(a);
  const ib = useRunInfoOf(b);
  const close = () => {
    const next = new URLSearchParams(sp);
    next.delete('compare');
    setSp(next);
  };
  const error = sa.error ?? sb.error ?? ia.error ?? ib.error;
  const header = (
    <div className="flex flex-wrap items-center gap-2">
      <Button onClick={close}>← All runs</Button>
      <h2 className="m-0 text-section font-semibold">
        Compare <span className="mono">{a}</span> (A) with <span className="mono">{b}</span> (B)
      </h2>
    </div>
  );
  if (!a || !b)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <p className="m-0 text-muted">Pick two runs to compare.</p>
      </div>
    );
  if (error)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <ErrorBox error={error} onRetry={() => [sa, sb, ia, ib].forEach((q) => void q.refetch())} />
      </div>
    );
  if (!sa.data || !sb.data || !ia.data || !ib.data)
    return (
      <div className="flex flex-col gap-3">
        {header}
        <Skeleton rows={10} />
      </div>
    );
  const rows = compareRows(sa.data, sb.data);
  const diff = configDiff(ia.data.config, ib.data.config);
  return (
    <div className="flex min-w-0 flex-col gap-3">
      {header}
      <div className="grid min-w-0 gap-3 xl:grid-cols-5">
        <Card title="Headline metrics" className="xl:col-span-3">
          <table className="as-table" data-testid="compare-table">
            <caption className="sr-only">Headline metrics of run A and run B with the difference</caption>
            <thead>
              <tr>
                <th scope="col">Metric</th>
                <th scope="col" className="text-right">
                  A · {ia.data.config.label ?? a} · n={int(sa.data.overall.trades)}
                </th>
                <th scope="col" className="text-right">
                  B · {ib.data.config.label ?? b} · n={int(sb.data.overall.trades)}
                </th>
                <th scope="col" className="text-right">
                  B − A
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.label}>
                  <th scope="row" className="font-normal text-text">
                    {r.label}
                  </th>
                  <td className="num max-w-none">{r.a}</td>
                  <td className="num max-w-none">{r.b}</td>
                  <td className="num max-w-none">
                    {r.dir && <span aria-hidden="true">{DIR_MARK[r.dir]} </span>}
                    <span className={r.dir ? '' : 'text-muted'}>{r.diff}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="m-0 mt-2 text-meta text-muted">
            Ratios need 30 trades in both runs. One run on one seed is a single draw from the generator; compare
            backtests across seeds before reading a difference as real.
          </p>
        </Card>
        <Card title={`Configuration differences · ${diff.length}`} className="xl:col-span-2">
          {diff.length === 0 ? (
            <p className="m-0 text-muted">Same configuration (only the run identity differs).</p>
          ) : (
            <table className="as-table">
              <caption className="sr-only">Configuration differences</caption>
              <thead>
                <tr>
                  <th scope="col">Setting</th>
                  <th scope="col" className="text-right">
                    A
                  </th>
                  <th scope="col" className="text-right">
                    B
                  </th>
                </tr>
              </thead>
              <tbody>
                {diff.map((d) => (
                  <tr key={d.path}>
                    <td className="mono" title={d.path}>
                      {d.path}
                    </td>
                    <td className="num">{d.from}</td>
                    <td className="num">{d.to}</td>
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
