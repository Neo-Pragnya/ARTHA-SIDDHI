/**
 * The Features tab: the whole `FeatureSet` as a grouped table (docs/06 §3–4), missing values as `—` with the reason,
 * stale values muted with a clock, and the data-quality flags above.
 */
import { formatDateTime, formatTime } from '../../lib/time.ts';
import type { FeatureSet } from '../../lib/types.ts';
import { Badge, Empty, ErrorBox, Missing, Skeleton, Stale } from '../../ui/kit.tsx';
import { type FeatureGroup, featureGroups, featureTotals } from './model.ts';

function GroupTable({ groups, caption }: { groups: FeatureGroup[]; caption: string }) {
  return (
    <table className="as-table">
      <caption className="sr-only">{caption}</caption>
      <thead>
        <tr>
          <th scope="col">Field</th>
          <th scope="col" className="text-right">
            Value
          </th>
        </tr>
      </thead>
      {groups.map((g) => (
        <tbody key={g.id} data-testid={`feature-group-${g.id}`}>
          <tr>
            <th scope="colgroup" colSpan={2} className="static bg-surface-2 text-text">
              {g.label}
              {g.missing > 0 && <span className="ml-2 font-normal text-muted">{g.missing} missing</span>}
            </th>
          </tr>
          {g.rows.map((r) => (
            <tr key={r.id}>
              <th scope="row" className="static h-row bg-transparent font-normal text-text">
                <span className="truncate">{r.label}</span> <span className="mono text-meta text-muted">{r.key}</span>
              </th>
              <td className="num max-w-none">
                {r.missing ? (
                  <Missing why={r.why ?? 'Not available'} />
                ) : r.stale ? (
                  <Stale why="Data is stale">{r.text}</Stale>
                ) : (
                  r.text
                )}
              </td>
            </tr>
          ))}
        </tbody>
      ))}
    </table>
  );
}

export function FeaturesView({
  data,
  error,
  loading,
  onRetry,
}: {
  data: FeatureSet | null | undefined;
  error: unknown;
  loading: boolean;
  onRetry: () => void;
}) {
  if (error) return <ErrorBox error={error} onRetry={onRetry} title="Could not load the features." />;
  if (loading) return <Skeleton rows={12} />;
  if (!data) return <Empty title="No feature set for this symbol yet.">Features appear after the first bar.</Empty>;
  const groups = featureGroups(data);
  const t = featureTotals(groups);
  const q = data.quality;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2 text-meta">
        <span className="text-muted">
          As of <span className="tabular text-text">{formatDateTime(data.as_of)}</span> · schema {data.schema} ·{' '}
          <span className="tabular">{t.fields}</span> fields, <span className="tabular">{t.missing}</span> missing
        </span>
        <Badge tone={q.warm ? 'ok' : 'warn'}>{q.warm ? '✓ WARM' : '! NOT WARM'}</Badge>
        <Badge tone={q.stale ? 'warn' : 'muted'}>{q.stale ? '◷ STALE' : 'FRESH'}</Badge>
        {q.halted && <Badge tone="danger">⏹ HALTED</Badge>}
        <span className="text-muted">
          Bars missing today <span className="tabular text-text">{q.bars_missing_today}</span> · last bar{' '}
          <span className="tabular text-text">{formatTime(q.last_bar)}</span>
        </span>
      </div>
      <div className="grid items-start gap-4 xl:grid-cols-2">
        <GroupTable groups={groups.filter((g) => g.scope === 'intraday')} caption="Intraday features" />
        <GroupTable
          groups={groups.filter((g) => g.scope === 'daily')}
          caption="Daily features (as of the last close)"
        />
      </div>
    </div>
  );
}
