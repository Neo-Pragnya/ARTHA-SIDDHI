/**
 * The evidence behind a score, hypothesis or plan (docs/12 §6.1): key, raw value, normalised bar, weight, and a mark
 * when missing. A real list, so it is also the accessible equivalent of any chart beside it.
 */
import { evidenceKey, uniqueEvidence } from '../../lib/adapt/evidence.ts';
import type { Evidence } from '../../lib/types.ts';
import { Icon } from '../icons.tsx';
import { evidenceView, orderEvidence } from './model.ts';

export function EvidenceList({
  items,
  label = 'Evidence',
  ordered = true,
  stale = false,
}: {
  items: readonly Evidence[];
  label?: string;
  /** Sort by contribution (default) or keep the given order. */
  ordered?: boolean;
  /** Mark every value as stale (muted with a clock). */
  stale?: boolean;
}) {
  if (items.length === 0) return <p className="m-0 text-muted">No evidence recorded.</p>;
  const unique = uniqueEvidence(items);
  const list = ordered ? orderEvidence(unique) : unique;
  return (
    <ul aria-label={label} className="m-0 flex list-none flex-col p-0">
      {list.map((e, i) => {
        const v = evidenceView(e);
        return (
          <li
            key={evidenceKey(e, i)}
            className="grid grid-cols-[minmax(0,1fr)_auto_5rem_3rem] items-center gap-2 border-b border-border py-1 text-row"
          >
            <span className="mono truncate text-meta" title={v.note ?? e.key}>
              {v.key}
            </span>
            <span className={`num ${v.missing ? 'text-faint' : stale ? 'text-muted' : ''}`}>
              {v.missing ? (
                <>
                  <span aria-hidden="true">—</span>
                  <span className="sr-only">missing{v.note ? `: ${v.note}` : ''}</span>
                </>
              ) : (
                <span className="inline-flex items-center gap-1">
                  {stale && <Icon name="clock" />}
                  {v.value}
                </span>
              )}
            </span>
            <span className="relative h-2 rounded-1 bg-inset" aria-hidden="true">
              {v.signed && <span className="absolute inset-y-0 left-1/2 w-px bg-control" />}
              {v.bar && (
                <span
                  className={`absolute inset-y-0 rounded-1 ${v.signed ? 'bg-p-1' : 'bg-p-3'}`}
                  style={{
                    left: `${Math.min(v.bar.from, v.bar.to) * 100}%`,
                    width: `${Math.abs(v.bar.to - v.bar.from) * 100}%`,
                  }}
                />
              )}
            </span>
            <span className="num text-meta text-muted" title="Weight in the score">
              {v.weight}
            </span>
          </li>
        );
      })}
    </ul>
  );
}
