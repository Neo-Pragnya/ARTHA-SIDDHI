/** The current bucket: letter mark on its hue plus the name (never colour alone). */
import type { BucketId } from '../../lib/types.ts';
import { BUCKET_META } from '../buckets.ts';

export function BucketChip({ bucket }: { bucket: BucketId | null | undefined }) {
  if (!bucket) return <span className="text-meta text-muted">No bucket</span>;
  const m = BUCKET_META[bucket];
  return (
    <span className="inline-flex items-center gap-1 text-meta font-semibold" data-testid="bucket-chip">
      <span
        aria-hidden="true"
        className="inline-grid h-4 w-4 place-items-center rounded-1 text-meta text-bg"
        style={{ background: `var(--as-bucket-${m.hue})` }}
      >
        {m.letter}
      </span>
      {m.label}
    </span>
  );
}
