/**
 * Bucket envelopes (docs/12 §6.4, docs/08 §2): window, weight, envelope fixed at the open, used (never decreases
 * during the session), reserved, free, open risk and realised result, with a stacked bar; the current bucket and
 * disabled buckets are marked in words.
 */
import { money, moneySigned, pct } from '../../lib/format.ts';
import type { BucketId, BucketState, BucketWindow } from '../../lib/types.ts';
import { BucketMark } from '../../ui/BucketMark.tsx';
import { BUCKET_META } from '../../ui/buckets.ts';
import { BucketBar } from '../../ui/charts/svg.tsx';
import { Badge, Card, Empty, Skeleton } from '../../ui/kit.tsx';
import { type BucketRow, type BucketStatus, bucketRows, bucketTotals } from './model.ts';

const STATUS_BADGE: Record<BucketStatus, { tone: 'accent' | 'muted' | 'neutral' | 'warn'; text: string } | null> = {
  current: { tone: 'accent', text: '▶ NOW' },
  disabled: { tone: 'muted', text: '⊘ DISABLED' },
  no_entries: { tone: 'neutral', text: '‖ NO ENTRIES' },
  past: { tone: 'muted', text: '■ ENDED' },
  later: null,
  open: null,
};

function Row({ r }: { r: BucketRow }) {
  const badge = STATUS_BADGE[r.status];
  const off = r.status === 'disabled';
  return (
    <tr data-bucket={r.id} data-status={r.status} aria-current={r.current ? 'time' : undefined}>
      <th scope="row" className={`static bg-transparent font-normal ${off ? 'text-muted' : 'text-text'}`}>
        <span className="inline-flex items-center gap-2">
          <BucketMark bucket={r.id} />
          {badge && <Badge tone={badge.tone}>{badge.text}</Badge>}
        </span>
      </th>
      <td className="tabular">{r.window}</td>
      <td className="num text-muted">{r.weightText}</td>
      <td className="num">{money(r.envelope)}</td>
      <td className="num">{money(r.used)}</td>
      <td className="num">{money(r.reserved)}</td>
      <td className={`num ${r.free < 0 ? 'text-danger' : ''}`}>{off ? '—' : money(r.free)}</td>
      <td className="num">{money(r.open_risk)}</td>
      <td className="num">{moneySigned(r.realized_day, 2)}</td>
      <td className="max-w-none">
        <div className="flex flex-col">
          <BucketBar
            used={r.used}
            reserved={r.reserved}
            envelope={r.envelope}
            label={`${BUCKET_META[r.id].label} bucket`}
            hue={BUCKET_META[r.id].hue}
            disabled={off}
            width={120}
          />
          {r.note && <span className="text-meta text-muted whitespace-normal">{r.note}</span>}
        </div>
      </td>
    </tr>
  );
}

export function BucketsCard({
  buckets,
  windows,
  current,
  equity,
  illustrative,
}: {
  buckets: readonly BucketState[] | undefined;
  windows: readonly BucketWindow[] | undefined;
  current: BucketId | null | undefined;
  equity: number | null;
  illustrative: boolean | undefined;
}) {
  if (!buckets)
    return (
      <Card title="Buckets">
        <Skeleton rows={8} />
      </Card>
    );
  if (buckets.length === 0)
    return (
      <Card title="Buckets">
        <Empty title="No bucket envelopes in this snapshot." />
      </Card>
    );
  const rows = bucketRows(buckets, windows, current);
  const t = bucketTotals(buckets, equity);
  return (
    <Card
      title="Buckets"
      actions={
        illustrative ? (
          <Badge tone="warn" title="The bucket weights are illustrative until the owner approves them">
            ILLUSTRATIVE WEIGHTS
          </Badge>
        ) : undefined
      }
      bodyClassName="flex flex-col gap-2 p-3"
    >
      <p className="m-0 text-meta text-muted">
        Each envelope is fixed at the session open (weight × equity at the open). Used grows with every buy and does not
        fall when a position closes: in a cash account the proceeds settle next session, so an envelope does not refill
        during the day. Free = envelope − used − reserved.
      </p>
      <div className="min-w-0 overflow-x-auto">
        <table className="as-table" data-testid="buckets">
          <caption className="sr-only">Bucket envelopes</caption>
          <thead>
            <tr>
              <th scope="col" className="w-44 xl:w-60">
                Bucket
              </th>
              <th scope="col" className="w-28">
                Window ET
              </th>
              <th scope="col" className="w-28 text-right">
                Weight
              </th>
              <th scope="col" className="text-right">
                Envelope
              </th>
              <th scope="col" className="text-right">
                Used
              </th>
              <th scope="col" className="text-right">
                Reserved
              </th>
              <th scope="col" className="text-right">
                Free
              </th>
              <th scope="col" className="text-right">
                Open risk
              </th>
              <th scope="col" className="text-right">
                Realised
              </th>
              <th scope="col" className="w-48 xl:w-64">
                Used · reserved · free
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <Row key={r.id} r={r} />
            ))}
          </tbody>
          <tfoot>
            <tr className="font-semibold">
              <th scope="row" className="static bg-transparent text-left text-text">
                Total
              </th>
              <td colSpan={2} className="max-w-none text-meta font-normal text-muted">
                {t.deployable === null ? '' : `${pct(t.deployable)} of equity deployable today`}
              </td>
              <td className="num">{money(t.envelope)}</td>
              <td className="num">{money(t.used)}</td>
              <td className="num">{money(t.reserved)}</td>
              <td className="num">{money(t.envelope - t.used - t.reserved)}</td>
              <td className="num">{money(t.open_risk)}</td>
              <td className="num">{moneySigned(t.realized_day, 2)}</td>
              <td />
            </tr>
          </tfoot>
        </table>
      </div>
    </Card>
  );
}
