/**
 * Risk-gate checks (docs/12 §6.3): every check with its value against its limit, failed ones first, each marked by a
 * symbol and words as well as colour. With `explain`, each check also carries its plain-language meaning
 * (docs/09 §5), the comparator between value and limit, and a warning when the recorded result disagrees with them.
 */
import type { RiskCheck } from '../../lib/types.ts';
import { StateBadge } from '../kit.tsx';
import { checkConsistent, checkHeadline, checkText, orderChecks, RISK_CODE_MEANING, shownComparator } from './model.ts';

export function CheckList({
  checks,
  label = 'Risk checks',
  explain = false,
}: {
  checks: readonly RiskCheck[];
  label?: string;
  /** Show each code's meaning, the comparator and consistency warnings. */
  explain?: boolean;
}) {
  if (checks.length === 0) return <p className="m-0 text-muted">No checks ran.</p>;
  const failed = checks.filter((c) => !c.passed).length;
  return (
    <div className="flex flex-col gap-1">
      <p className="m-0 text-meta text-muted">
        {failed === 0 ? `All ${checks.length} checks passed.` : `${failed} of ${checks.length} checks failed.`}
      </p>
      <table className={`as-table ${explain ? 'table-fixed' : ''}`}>
        <caption className="sr-only">{label}</caption>
        <thead>
          <tr>
            <th scope="col">Check</th>
            <th scope="col" className={`text-right ${explain ? 'w-[4.5rem]' : ''}`}>
              Value
            </th>
            {explain && (
              <th scope="col" className="w-8 text-center">
                <span className="sr-only">Comparison</span>
              </th>
            )}
            <th scope="col" className={`text-right ${explain ? 'w-[4.5rem]' : ''}`}>
              Limit
            </th>
            <th scope="col" className={explain ? 'w-20' : ''}>
              Result
            </th>
          </tr>
        </thead>
        <tbody>
          {orderChecks(checks).map((c) => {
            const t = checkText(c);
            const consistent = explain ? checkConsistent(c) : null;
            const main = (
              <tr key={c.code} data-check={c.code} data-passed={c.passed}>
                <th
                  scope="row"
                  className={`static bg-transparent font-normal ${c.passed ? '' : 'text-danger'} ${explain ? 'border-b-0 whitespace-normal' : ''}`}
                >
                  {checkHeadline(c)}
                </th>
                <td className={`num ${explain ? 'border-b-0' : 'max-w-none'}`}>
                  {t ? t.value : <span className="text-muted">yes/no</span>}
                </td>
                {explain && (
                  <td className="border-b-0 text-center text-muted" aria-hidden="true">
                    {t ? shownComparator(c) : ''}
                  </td>
                )}
                <td className={`num text-muted ${explain ? 'border-b-0' : 'max-w-none'}`}>{t ? t.limit : ''}</td>
                <td className={`max-w-none ${explain ? 'border-b-0' : ''}`}>
                  <StateBadge state={c.passed ? 'passed' : 'rejected'} label={c.passed ? 'PASS' : 'FAIL'} />
                </td>
              </tr>
            );
            if (!explain) return main;
            return [
              main,
              <tr key={`${c.code}-meaning`} data-meaning={c.code}>
                <td colSpan={5} className="h-auto max-w-none whitespace-normal pb-1 text-meta text-muted">
                  {RISK_CODE_MEANING[c.code]}
                  {consistent === false && (
                    <span className="block font-semibold text-warn">
                      <span aria-hidden="true">⚠ </span>The recorded result disagrees with value and limit.
                    </span>
                  )}
                </td>
              </tr>,
            ];
          })}
        </tbody>
      </table>
    </div>
  );
}
