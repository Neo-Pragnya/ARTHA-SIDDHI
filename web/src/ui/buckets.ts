/** Time buckets as the console shows them: label, letter mark and hue token (`--as-bucket-N`), docs/08 §2. */
import type { BucketId } from '../lib/types.ts';

export interface BucketMeta {
  label: string;
  letter: string;
  hue: number;
}

export const BUCKET_META: Record<BucketId, BucketMeta> = {
  premarket: { label: 'Premarket', letter: 'P', hue: 1 },
  open: { label: 'Open', letter: 'O', hue: 2 },
  late_morning: { label: 'Late morning', letter: 'L', hue: 3 },
  midday: { label: 'Midday', letter: 'M', hue: 4 },
  observation: { label: 'Observation', letter: 'V', hue: 5 },
  afternoon: { label: 'Afternoon', letter: 'A', hue: 6 },
  power_hour: { label: 'Power hour', letter: 'H', hue: 7 },
  overnight: { label: 'Overnight', letter: 'N', hue: 8 },
};
