/** A read-only key/value table of one configuration section, marking values that differ from the defaults. */
import type { ConfigRow } from './model.ts';

export function ConfigTable({ rows, caption }: { rows: readonly ConfigRow[]; caption: string }) {
  const changed = rows.filter((r) => r.changedFrom !== null).length;
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <table className="as-table">
        <caption className="sr-only">{caption}</caption>
        <thead>
          <tr>
            <th scope="col">Setting</th>
            <th scope="col" className="text-right">
              Value
            </th>
            <th scope="col">Against default</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key}>
              <th scope="row" className="font-normal text-text max-w-none" title={r.key}>
                {r.label}
              </th>
              <td className={`num max-w-none ${r.changedFrom !== null ? 'font-semibold' : ''}`}>{r.value}</td>
              <td className="max-w-none text-meta">
                {r.changedFrom !== null ? (
                  <span className="text-warn">● changed from {r.changedFrom}</span>
                ) : (
                  <span className="text-muted">default</span>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="m-0 text-meta text-muted tabular">
        {rows.length} settings · {changed} changed from the defaults
      </p>
    </div>
  );
}
