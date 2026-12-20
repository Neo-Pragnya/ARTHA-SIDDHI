/**
 * Cash (settled, unsettled with settle dates, reserved, available) and exposure against the policy limits
 * (docs/12 §6.4, docs/09 §1–2, §5).
 */
import { int, money, pct } from '../../lib/format.ts';
import { formatDay } from '../../lib/time.ts';
import type { LedgerEntry, Policy, PortfolioSnapshot } from '../../lib/types.ts';
import { Card, ErrorBox, Skeleton } from '../../ui/kit.tsx';
import {
  cashView,
  exposureRows,
  type PositionRow,
  pendingSettlements,
  type SectorRow,
  sectorRows,
  usedTone,
} from './model.ts';

const TONE_BG = { ok: 'bg-ok', warn: 'bg-warn', danger: 'bg-danger', muted: 'bg-control' } as const;

/** A used-of-limit meter; the words beside it carry the same information. */
export function Meter({ used, label }: { used: number | null; label: string }) {
  const tone = usedTone(used);
  const w = used === null ? 0 : Math.min(1, Math.max(0, used));
  return (
    <span
      role="img"
      aria-label={`${label}: ${used === null ? 'limit unknown' : `${pct(used, 0)} of the limit`}`}
      className="relative inline-block h-2 w-20 flex-none overflow-hidden rounded-1 border border-control bg-inset"
    >
      <span className={`absolute inset-y-0 left-0 ${TONE_BG[tone]}`} style={{ width: `${w * 100}%` }} />
    </span>
  );
}

function Figure({ label, value, hint, testId }: { label: string; value: string; hint: string; testId: string }) {
  return (
    <div className="flex min-w-0 flex-col gap-0.5 rounded-1 border border-border bg-surface-2 px-3 py-2">
      <span className="text-meta text-muted">{label}</span>
      <span className="text-section font-semibold tabular" data-testid={testId}>
        {value}
      </span>
      <span className="text-meta text-muted">{hint}</span>
    </div>
  );
}

export function CashCard({
  snapshot,
  ledger,
  error,
  onRetry,
}: {
  snapshot: PortfolioSnapshot | undefined;
  ledger: readonly LedgerEntry[] | undefined;
  error: unknown;
  onRetry: () => void;
}) {
  if (error && !snapshot)
    return (
      <Card title="Cash">
        <ErrorBox error={error} onRetry={onRetry} title="Could not load the portfolio." />
      </Card>
    );
  if (!snapshot)
    return (
      <Card title="Cash">
        <Skeleton rows={6} />
      </Card>
    );
  const c = cashView(snapshot.cash);
  const pending = pendingSettlements(ledger ?? [], ledger ? c.unsettled : null);
  return (
    <Card title="Cash" bodyClassName="flex flex-col gap-3 p-3">
      <div className="grid grid-cols-2 gap-2 2xl:grid-cols-4">
        <Figure label="Settled" value={money(c.settled, 2)} hint="Spendable after reservations" testId="cash-settled" />
        <Figure
          label="Unsettled"
          value={money(c.unsettled, 2)}
          hint="Sale proceeds, settle next session"
          testId="cash-unsettled"
        />
        <Figure label="Reserved" value={money(c.reserved, 2)} hint="Held for working entries" testId="cash-reserved" />
        <Figure label="Available" value={money(c.available, 2)} hint="= settled − reserved" testId="cash-available" />
      </div>
      <p className="m-0 text-meta text-muted">
        A cash account: purchases are paid from settled cash, and sale proceeds settle on the next trading session
        (T+1); they cannot be spent before then.
      </p>
      <div className="flex flex-col gap-1">
        <h3 className="m-0 text-row font-semibold">Unsettled by settle date</h3>
        {!ledger ? (
          <Skeleton rows={2} />
        ) : pending.rows.length === 0 ? (
          <p className="m-0 text-muted">
            {c.unsettled > 0.005
              ? `${money(c.unsettled, 2)} unsettled, but the loaded ledger shows no pending sale.`
              : 'Nothing unsettled: no sales are waiting to settle.'}
          </p>
        ) : (
          <table className="as-table" data-testid="settlements">
            <caption className="sr-only">Unsettled proceeds by settle date</caption>
            <thead>
              <tr>
                <th scope="col">Settles on</th>
                <th scope="col" className="text-right">
                  Sales
                </th>
                <th scope="col" className="text-right">
                  Amount
                </th>
              </tr>
            </thead>
            <tbody>
              {pending.rows.map((r) => (
                <tr key={r.settles_on}>
                  <td className="max-w-none">{formatDay(r.settles_on)}</td>
                  <td className="num">{int(r.sales)}</td>
                  <td className="num">{money(r.amount, 2)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {ledger && !pending.complete && (
          <p className="m-0 text-meta font-semibold text-warn">
            <span aria-hidden="true">⚠ </span>The pending sales add up to {money(pending.total, 2)}, not the{' '}
            {money(c.unsettled, 2)} unsettled in the snapshot (older ledger entries may not be loaded).
          </p>
        )}
      </div>
    </Card>
  );
}

function SectorTable({ rows, policy }: { rows: readonly SectorRow[]; policy: Policy | undefined }) {
  if (rows.length === 0) return <p className="m-0 text-muted">No positions, so no sector exposure.</p>;
  return (
    <table className="as-table">
      <caption className="sr-only">Exposure by sector</caption>
      <thead>
        <tr>
          <th scope="col">Sector</th>
          <th scope="col" className="text-right">
            Positions
          </th>
          <th scope="col" className="text-right">
            Value
          </th>
          <th scope="col" className="text-right">
            Of equity
          </th>
          <th scope="col">Limit {policy ? pct(policy.max_sector_frac, 0) : ''}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.sector}>
            <td className="max-w-none whitespace-normal">{r.label}</td>
            <td className="num">{int(r.positions)}</td>
            <td className="num">{money(r.value)}</td>
            <td className="num">{pct(r.frac)}</td>
            <td className="max-w-none">
              <Meter used={r.used} label={`${r.label} sector`} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function ExposureCard({
  snapshot,
  positions,
  policy,
  error,
}: {
  snapshot: PortfolioSnapshot | undefined;
  positions: readonly PositionRow[] | undefined;
  policy: Policy | undefined;
  error: unknown;
}) {
  if (!snapshot)
    return (
      <Card title="Exposure and limits">
        {error ? (
          <p className="m-0 text-muted">Not available while the portfolio fails to load.</p>
        ) : (
          <Skeleton rows={6} />
        )}
      </Card>
    );
  const rows = exposureRows(snapshot, policy);
  return (
    <Card
      title="Exposure and limits"
      actions={
        <span className="text-meta text-muted tabular">
          Equity {money(snapshot.equity, 2)} · peak {money(snapshot.peak_equity, 2)}
        </span>
      }
      bodyClassName="flex flex-col gap-3 p-3"
    >
      <table className="as-table" data-testid="limits">
        <caption className="sr-only">Exposure against policy limits</caption>
        <thead>
          <tr>
            <th scope="col">Measure</th>
            <th scope="col" className="text-right">
              Now
            </th>
            <th scope="col" className="text-right">
              Of equity
            </th>
            <th scope="col" className="text-right">
              Limit
            </th>
            <th scope="col">Used</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.id} data-limit={r.id}>
              <th scope="row" className="static bg-transparent font-normal text-text" title={r.meaning}>
                {r.label}
              </th>
              <td className="num">{r.value}</td>
              <td className="num">{r.share}</td>
              <td className="num text-muted">{r.limit}</td>
              <td className="max-w-none">
                <span className="inline-flex items-center gap-2">
                  <Meter used={r.used} label={r.label} />
                  <span className="text-meta tabular text-muted">{r.used === null ? '—' : pct(r.used, 0)}</span>
                </span>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="flex flex-col gap-1">
        <h3 className="m-0 text-row font-semibold">By sector</h3>
        {positions ? (
          <SectorTable rows={sectorRows(positions, snapshot.equity, policy)} policy={policy} />
        ) : (
          <Skeleton rows={2} />
        )}
      </div>
    </Card>
  );
}
