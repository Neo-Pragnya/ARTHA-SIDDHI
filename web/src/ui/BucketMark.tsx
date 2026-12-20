/** A bucket shown the same way everywhere: its letter mark on the bucket hue, plus the name (never colour alone). */
import type { BucketId } from '../lib/types.ts';
import { BUCKET_META } from './buckets.ts';

/** A bucket: letter mark on its hue and the name (never colour alone). */
export function BucketMark({ bucket, short = false }: { bucket: BucketId; short?: boolean }) {
  const m = BUCKET_META[bucket];
  return (
    <span className="inline-flex min-w-0 items-center gap-1" title={m.label}>
      <span
        aria-hidden="true"
        className="inline-grid h-4 w-4 flex-none place-items-center rounded-1 text-meta font-semibold text-bg"
        style={{ background: `var(--as-bucket-${m.hue})` }}
      >
        {m.letter}
      </span>
      <span className={short ? 'sr-only' : 'truncate'}>{m.label}</span>
    </span>
  );
}
