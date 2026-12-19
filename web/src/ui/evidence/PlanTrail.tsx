/**
 * The trail of one plan (docs/12 §6.3): plan → allocation → risk decision → orders → fills → trade, each step present
 * with its status or marked "not reached". An ordered list, so the sequence reads the same without colour.
 */
import type { PlanTrailResponse } from '../../lib/types.ts';
import { StateBadge } from '../kit.tsx';
import { trailSteps } from './model.ts';

export function PlanTrail({ trail }: { trail: Partial<PlanTrailResponse> | null | undefined }) {
  const steps = trailSteps(trail);
  return (
    <ol aria-label="Plan trail" className="m-0 flex list-none flex-col gap-0 p-0">
      {steps.map((s, i) => (
        <li key={s.id} className="relative grid grid-cols-[1.25rem_minmax(0,1fr)] gap-2 pb-3">
          <span aria-hidden="true" className="flex flex-col items-center">
            <span
              className={`mt-1 h-3 w-3 rounded-full border-2 ${s.reached ? 'border-accent bg-accent' : 'border-control bg-transparent'}`}
            />
            {i < steps.length - 1 && <span className="mt-1 w-px flex-1 bg-control" />}
          </span>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className={`font-semibold ${s.reached ? '' : 'text-muted'}`}>{s.label}</span>
              {s.reached && s.state ? (
                <StateBadge state={s.state} />
              ) : (
                <span className="text-meta text-muted">not reached</span>
              )}
            </div>
            {s.reached && <p className="m-0 truncate text-meta text-muted">{s.summary}</p>}
          </div>
        </li>
      ))}
    </ol>
  );
}
