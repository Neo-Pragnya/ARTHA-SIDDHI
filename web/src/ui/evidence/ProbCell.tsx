/**
 * A probability in a table cell: compact bar plus value; uncalibrated values are muted with an outline bar, and the
 * full calibration text is the cell's accessible name and tooltip.
 */
import { prob as probText } from '../../lib/format.ts';
import type { Prob } from '../../lib/types.ts';
import { ProbBar } from '../charts/svg.tsx';

export function ProbCell({ prob, label }: { prob: Prob | null | undefined; label?: string }) {
  const t = probText(prob);
  if (!prob) {
    return (
      <span className="text-faint" title="No probability">
        <span aria-hidden="true">—</span>
        <span className="sr-only">No probability</span>
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1" title={t.text}>
      <ProbBar prob={prob} width={40} showText={false} label={label} />
      <span className={`tabular ${t.calibrated ? '' : 'text-muted'}`}>{t.value}</span>
      {!t.calibrated && <span className="text-meta text-muted">unc.</span>}
    </span>
  );
}
