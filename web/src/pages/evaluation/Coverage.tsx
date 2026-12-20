/**
 * Abstention coverage (docs/12 §6.6): plans proposed, funded and entered, against abstentions by code and risk
 * rejections by code — so "why was nothing traded" has an answer with counts.
 */
import { codeText, int, pct } from '../../lib/format.ts';
import type { EvalSummary } from '../../lib/types.ts';
import { coverage } from './model.ts';

function ShareBar({ share, label }: { share: number | null; label: string }) {
  const w = 80;
  const fill = share === null ? 0 : Math.round(Math.min(1, Math.max(0, share)) * w);
  return (
    <svg
      width={w}
      height={8}
      viewBox={`0 0 ${w} 8`}
      role="img"
      aria-label={`${label}: ${pct(share)}`}
      className="flex-none"
    >
      <rect x={0} y={0} width={w} height={8} rx={2} className="fill-inset stroke-control" strokeWidth={1} />
      <rect x={0} y={0} width={fill} height={8} rx={2} className="fill-p-2" />
    </svg>
  );
}

export function CoveragePanel({ summary }: { summary: EvalSummary }) {
  const c = coverage(summary);
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <dl className="m-0 grid grid-cols-3 gap-2" aria-label="Plan funnel">
        {c.funnel.map((f) => (
          <div key={f.label} className="flex min-w-0 flex-col rounded-1 border border-border px-2 py-1">
            <dt className="text-meta text-muted">{f.label}</dt>
            <dd className="m-0 tabular">
              <span className="font-semibold">{int(f.count)}</span>{' '}
              <span className="text-meta text-muted">{f.share} of proposed</span>
            </dd>
          </div>
        ))}
      </dl>
      {c.rows.length === 0 ? (
        <p className="m-0 text-muted">No abstentions or rejections recorded.</p>
      ) : (
        <table className="as-table">
          <caption className="sr-only">Abstentions and rejections by code</caption>
          <thead>
            <tr>
              <th scope="col">Kind</th>
              <th scope="col">Code</th>
              <th scope="col" className="text-right">
                Count
              </th>
              <th scope="col">Share of its kind</th>
            </tr>
          </thead>
          <tbody>
            {c.rows.map((r) => (
              <tr key={`${r.kind}-${r.code}`}>
                <td>{r.kind === 'abstention' ? 'Abstained' : 'Rejected by risk'}</td>
                <td className="mono">{codeText(r.code)}</td>
                <td className="num">{int(r.count)}</td>
                <td>
                  <span className="inline-flex items-center gap-2 tabular">
                    <ShareBar share={r.share} label={codeText(r.code)} />
                    {pct(r.share)}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="m-0 text-meta text-muted tabular">
        {int(c.abstentions)} abstentions · {int(c.rejections)} rejections · {int(summary.plans_proposed)} plans proposed
      </p>
    </div>
  );
}
