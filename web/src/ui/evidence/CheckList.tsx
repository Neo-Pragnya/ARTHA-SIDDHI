/**
 * Risk-gate checks (docs/12 §6.3): every check with its value against its limit, failed ones first, each marked by a
 * symbol and words as well as colour.
 */
import type { RiskCheck } from '../../lib/types.ts';
import { StateBadge } from '../kit.tsx';
import { checkLabel, checkText, orderChecks } from './model.ts';

export function CheckList({ checks, label = 'Risk checks' }: { checks: readonly RiskCheck[]; label?: string }) {
  if (checks.length === 0) return <p className="m-0 text-muted">No checks ran.</p>;
  const failed = checks.filter((c) => !c.passed).length;
  return (
    <div className="flex flex-col gap-1">
      <p className="m-0 text-meta text-muted">
        {failed === 0 ? `All ${checks.length} checks passed.` : `${failed} of ${checks.length} checks failed.`}
      </p>
      <table className="as-table">
        <caption className="sr-only">{label}</caption>
        <thead>
          <tr>
            <th scope="col">Check</th>
            <th scope="col" className="text-right">
              Value
            </th>
            <th scope="col" className="text-right">
              Limit
            </th>
            <th scope="col">Result</th>
          </tr>
        </thead>
        <tbody>
          {orderChecks(checks).map((c) => {
            const t = checkText(c);
            return (
              <tr key={c.code}>
                <th scope="row" className={`font-normal ${c.passed ? '' : 'text-danger'}`}>
                  {checkLabel(c.code)}
                </th>
                <td className="num">{t ? t.value : <span className="text-faint">yes/no</span>}</td>
                <td className="num text-muted">{t ? t.limit : ''}</td>
                <td className="max-w-none">
                  <StateBadge state={c.passed ? 'passed' : 'rejected'} label={c.passed ? 'PASS' : 'FAIL'} />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
