/**
 * The expectation table of a case: before a run, each expectation as written (kind, required count, matchers, the
 * rule it states); after a run, each one met or not with the observed value beside the expected one, and the output
 * hashes against the stored ones.
 */
import type { CaseExpect, CaseResult } from '../../../lib/types.ts';
import { Badge } from '../../../ui/kit.tsx';
import { countText, expectationRows, hashRows, matcherFields, resultLine, valueText } from './model.ts';

function Met({ passed }: { passed: boolean }) {
  return passed ? (
    <Badge tone="ok">
      <span aria-hidden="true">✓</span> met
    </Badge>
  ) : (
    <Badge tone="danger">
      <span aria-hidden="true">✕</span> not met
    </Badge>
  );
}

/** The expectations as the case file states them (before the case is run). */
export function ExpectationList({ items }: { items: readonly CaseExpect[] }) {
  return (
    <ol className="m-0 flex list-none flex-col gap-2 p-0" aria-label="Expectations">
      {items.map((e, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: expectations are in file order and never reordered
        <li key={i} className="rounded-1 border border-border p-2">
          <p className="m-0 flex flex-wrap items-baseline gap-2">
            <span className="font-semibold">{e.kind}</span>
            {(e.run ?? 'main') !== 'main' && <Badge tone="muted">{e.run} run</Badge>}
            <span className="text-meta text-muted">rows required: {countText(e.count)}</span>
          </p>
          <p className="m-0 text-meta text-muted">{e.note}</p>
          {matcherFields(e).length > 0 && (
            <dl className="m-0 mt-1 grid grid-cols-[minmax(0,max-content)_minmax(0,1fr)] gap-x-3 text-meta">
              {matcherFields(e).map(([k, v]) => (
                <div key={k} className="contents">
                  <dt className="mono break-all text-muted">{k}</dt>
                  <dd className="m-0 mono break-all">{valueText(v)}</dd>
                </div>
              ))}
            </dl>
          )}
        </li>
      ))}
    </ol>
  );
}

/** The result of a run: one block per expectation, met or not, with expected against observed. */
export function ResultTable({ result }: { result: CaseResult }) {
  const rows = expectationRows(result);
  return (
    <div className="flex min-w-0 flex-col gap-2" data-testid="case-result">
      <p className={`m-0 font-semibold ${result.passed ? 'text-ok' : 'text-danger'}`} data-testid="case-result-line">
        <span aria-hidden="true">{result.passed ? '✓ ' : '✕ '}</span>
        {resultLine(result)}
      </p>
      {result.error && (
        <p className="m-0 text-danger" role="alert">
          {result.error}
        </p>
      )}
      <ol className="m-0 flex list-none flex-col gap-2 p-0" aria-label="Expectation results">
        {rows.map((r) => (
          <li
            key={r.index}
            className={`rounded-1 border p-2 ${r.passed ? 'border-border' : 'border-danger'}`}
            data-testid="expectation"
            data-passed={r.passed}
          >
            <p className="m-0 flex flex-wrap items-baseline gap-2">
              <Met passed={r.passed} />
              <span className="font-semibold">{r.kind}</span>
              {r.run !== 'main' && <Badge tone="muted">{r.run} run</Badge>}
              <span className="text-meta text-muted">{r.countLine}</span>
            </p>
            <p className="m-0 text-meta text-muted">{r.note}</p>
            {r.fields.length > 0 && (
              <div className="mt-1 overflow-x-auto">
                <table className="as-table w-full text-meta">
                  <caption className="sr-only">Expected and observed values of expectation {r.index + 1}</caption>
                  <thead>
                    <tr>
                      <th scope="col">Field</th>
                      <th scope="col">Expected</th>
                      <th scope="col">Observed</th>
                    </tr>
                  </thead>
                  <tbody>
                    {r.fields.map((f) => (
                      <tr key={f.key}>
                        <th scope="row" className="mono font-normal break-all">
                          {f.key}
                        </th>
                        <td className="mono max-w-none break-all">{f.expected}</td>
                        <td
                          className={`mono max-w-none break-all ${f.agrees === false ? 'font-semibold text-danger' : ''}`}
                        >
                          {f.agrees === false && <span aria-hidden="true">≠ </span>}
                          {f.observed}
                          {f.agrees === false && <span className="sr-only"> (differs)</span>}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </li>
        ))}
      </ol>
      <table className="as-table text-meta">
        <caption className="sr-only">Output hashes</caption>
        <thead>
          <tr>
            <th scope="col">Run</th>
            <th scope="col">Output hash</th>
            <th scope="col">Stored</th>
            <th scope="col">Same</th>
          </tr>
        </thead>
        <tbody>
          {hashRows(result).map((h) => (
            <tr key={h.run}>
              <th scope="row" className="font-normal">
                {h.run}
              </th>
              <td className="mono max-w-none">{h.hash}</td>
              <td className="mono max-w-none">{h.stored}</td>
              <td className="max-w-none">{h.equal ? '✓ equal' : '✕ differs'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
