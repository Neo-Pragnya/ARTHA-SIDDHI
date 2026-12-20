/**
 * Portfolio screen logic (docs/12 §6.4, docs/09 §1–3), free of React: the cash figures (available = settled −
 * reserved), pending settlements derived from the ledger, the ledger with running balances and a replay check,
 * bucket rows (window, weight, envelope that does not refill, current and disabled marks), positions with R and
 * time in trade, and exposure against the policy limits.
 */
import { codeText, int, money, pct } from '../../lib/format.ts';
import { minutesBetween } from '../../lib/time.ts';
import type {
  BucketId,
  BucketState,
  BucketWindow,
  CashState,
  LedgerEntry,
  LedgerKind,
  Policy,
  PortfolioSnapshot,
  Position,
  Sector,
  SymbolInfo,
  TradingDay,
  Ts,
} from '../../lib/types.ts';

/** Money compares to the cent (the wire carries dollars with up to six decimals). */
const CENT = 0.005;
const same = (a: number, b: number) => Math.abs(a - b) < CENT;

// ─────────────────────────── cash ───────────────────────────

export interface CashView extends CashState {
  /** settled − reserved: what a new entry may use. */
  available: number;
}

export function cashView(c: CashState): CashView {
  return { ...c, available: c.settled - c.reserved };
}

export interface Settlement {
  settles_on: TradingDay;
  amount: number;
  /** Sales that make up the amount. */
  sales: number;
}

/**
 * Sale proceeds still unsettled, by settle date: every `sell` entry adds to its date, every `settle` entry removes
 * the oldest amounts first. `complete` says whether the dates add up to the snapshot's unsettled cash (they do not
 * when the loaded ledger page misses older entries).
 */
export function pendingSettlements(
  entries: readonly LedgerEntry[],
  unsettledNow: number | null,
): { rows: Settlement[]; total: number; complete: boolean } {
  const byDay = new Map<TradingDay, { amount: number; sales: number }>();
  let settled = 0;
  for (const e of [...entries].sort((a, b) => a.seq - b.seq)) {
    if (e.kind === 'sell' && e.d_unsettled > 0) {
      const day = e.settles_on ?? 'unknown';
      const cur = byDay.get(day) ?? { amount: 0, sales: 0 };
      byDay.set(day, { amount: cur.amount + e.d_unsettled, sales: cur.sales + 1 });
    } else if (e.d_unsettled < 0) settled += -e.d_unsettled;
  }
  const rows: Settlement[] = [];
  for (const [day, v] of [...byDay.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    const used = Math.min(settled, v.amount);
    settled -= used;
    const left = v.amount - used;
    if (left > CENT) rows.push({ settles_on: day, amount: left, sales: v.sales });
  }
  const total = rows.reduce((s, r) => s + r.amount, 0);
  return { rows, total, complete: unsettledNow === null || same(total, unsettledNow) };
}

// ─────────────────────────── ledger ───────────────────────────

export interface LedgerRow extends LedgerEntry {
  available: number;
  /** The previous entry's balances plus this entry's changes give this entry's balances. Null for the first loaded. */
  replays: boolean | null;
}

export const LEDGER_KINDS: readonly LedgerKind[] = ['deposit', 'reserve', 'release', 'buy', 'sell', 'fee', 'settle'];

/** What each ledger kind does to cash (docs/09 §2). */
export const LEDGER_MEANING: Record<LedgerKind, string> = {
  deposit: 'Starting cash added to settled.',
  reserve: 'An accepted entry order sets aside cash; available falls, settled does not.',
  release: 'A reservation is returned (fill, cancel, expiry or rejection).',
  buy: 'A buy fill is paid from settled cash.',
  sell: 'Sale proceeds, net of fees, go to unsettled until the next session.',
  fee: 'A fee is paid from settled cash.',
  settle: 'Proceeds due today move from unsettled to settled at the open.',
};

/** Entries in sequence order with available cash and the replay check of docs/09 §2. */
export function ledgerRows(entries: readonly LedgerEntry[]): LedgerRow[] {
  const sorted = [...entries].sort((a, b) => a.seq - b.seq);
  return sorted.map((e, i) => {
    const prev = sorted[i - 1];
    const base =
      prev && prev.seq === e.seq - 1 ? prev.after : e.seq === 1 ? { settled: 0, unsettled: 0, reserved: 0 } : null;
    const replays = base
      ? same(base.settled + e.d_settled, e.after.settled) &&
        same(base.unsettled + e.d_unsettled, e.after.unsettled) &&
        same(base.reserved + e.d_reserved, e.after.reserved)
      : null;
    return { ...e, available: e.after.settled - e.after.reserved, replays };
  });
}

export function parseLedgerKind(s: string | null | undefined): LedgerKind | null {
  return s && (LEDGER_KINDS as readonly string[]).includes(s) ? (s as LedgerKind) : null;
}

// ─────────────────────────── buckets ───────────────────────────

export type BucketStatus = 'current' | 'open' | 'no_entries' | 'disabled' | 'later' | 'past';

export interface BucketRow extends BucketState {
  window: string;
  weightText: string;
  /** envelope − used − reserved (may be negative when over). */
  free: number;
  current: boolean;
  status: BucketStatus;
  /** Why the bucket takes no entries, or its cut-off; null when nothing to say. */
  note: string | null;
}

const hhmm = (t: readonly [number, number]) => `${String(t[0]).padStart(2, '0')}:${String(t[1]).padStart(2, '0')}`;

/** Wall-clock minutes of the window's cut-off (end minus `entry_cutoff_min`). */
function cutoff(w: BucketWindow): string | null {
  if (!w.entry_cutoff_min) return null;
  const m = w.end[0] * 60 + w.end[1] - w.entry_cutoff_min;
  return hhmm([Math.floor(m / 60), m % 60]);
}

/** One row per bucket in policy order (falls back to the snapshot order without a policy). */
export function bucketRows(
  buckets: readonly BucketState[],
  windows: readonly BucketWindow[] | undefined,
  current: BucketId | null | undefined,
): BucketRow[] {
  const order = windows?.map((w) => w.id) ?? buckets.map((b) => b.id);
  const byId = new Map(buckets.map((b) => [b.id, b]));
  const currentIdx = current ? order.indexOf(current) : -1;
  return order.flatMap((id, i) => {
    const b = byId.get(id);
    if (!b) return [];
    const w = windows?.find((x) => x.id === id);
    const isCurrent = id === current;
    let status: BucketStatus;
    let note: string | null = null;
    if (!b.enabled || (w && !w.enabled)) {
      status = 'disabled';
      note = 'Disabled by policy: its capital stays in cash and is not given to other buckets.';
    } else if (w && !w.entries) {
      status = 'no_entries';
      note = 'Observation window: no new entries.';
    } else if (isCurrent) status = 'current';
    else if (currentIdx >= 0 && i < currentIdx) status = 'past';
    else if (currentIdx >= 0 && i > currentIdx) status = 'later';
    else status = 'open';
    const cut = w ? cutoff(w) : null;
    if (cut && status !== 'disabled') note = `No new entries after ${cut} ET.`;
    return [
      {
        ...b,
        window: w ? `${hhmm(w.start)}–${hhmm(w.end)}` : '—',
        weightText: w
          ? `${w.weight_num}/${w.weight_den} · ${pct(w.weight_den ? w.weight_num / w.weight_den : null)}`
          : pct(b.weight),
        free: b.envelope - b.used - b.reserved,
        current: isCurrent,
        status,
        note,
      },
    ];
  });
}

export interface BucketTotals {
  envelope: number;
  used: number;
  reserved: number;
  open_risk: number;
  realized_day: number;
  /** Share of equity that may be deployed in the session (sum of enabled envelopes). */
  deployable: number | null;
}

export function bucketTotals(rows: readonly BucketState[], equity: number | null): BucketTotals {
  const sum = (f: (b: BucketState) => number) => rows.reduce((s, b) => s + f(b), 0);
  const envelope = sum((b) => b.envelope);
  return {
    envelope,
    used: sum((b) => b.used),
    reserved: sum((b) => b.reserved),
    open_risk: sum((b) => b.open_risk),
    realized_day: sum((b) => b.realized_day),
    deployable: equity && equity > 0 ? envelope / equity : null,
  };
}

// ─────────────────────────── positions ───────────────────────────

export interface PositionRow extends Position {
  ticker: string;
  tick: number | undefined;
  sector: Sector | null;
  /** Risk per share used for R: the plan's R per share, else the distance to the stop. */
  r_unit: number | null;
  r_source: 'plan' | 'stop' | null;
  unrealized_r: number | null;
  minutes: number | null;
  mae_r: number | null;
  mfe_r: number | null;
  /** Position value at the last price. */
  value: number;
}

/** Positions with ticker, R and time in trade. `planR` maps plan id → R per share when the plans are loaded. */
export function positionRows(
  positions: readonly Position[],
  symbols: Map<number, SymbolInfo>,
  planR: Map<number, number>,
  now: Ts | null | undefined,
): PositionRow[] {
  return positions.map((p) => {
    const s = symbols.get(p.symbol);
    const fromPlan = p.plan !== null ? planR.get(p.plan) : undefined;
    const fromStop = p.stop_px !== null && p.avg_px - p.stop_px > 0 ? p.avg_px - p.stop_px : undefined;
    const r_unit = fromPlan && fromPlan > 0 ? fromPlan : (fromStop ?? null);
    const risk = r_unit !== null ? r_unit * p.qty : null;
    return {
      ...p,
      ticker: s?.ticker ?? `#${p.symbol}`,
      tick: s?.tick,
      sector: s?.sector ?? null,
      r_unit,
      r_source: fromPlan && fromPlan > 0 ? 'plan' : fromStop ? 'stop' : null,
      unrealized_r: risk ? p.unrealized / risk : null,
      minutes: minutesBetween(p.opened, now),
      mae_r: r_unit ? (p.mae_px - p.avg_px) / r_unit : null,
      mfe_r: r_unit ? (p.mfe_px - p.avg_px) / r_unit : null,
      value: p.qty * p.last_px,
    };
  });
}

// ─────────────────────────── exposure ───────────────────────────

export interface LimitRow {
  id: string;
  label: string;
  /** The amount now (money or a count). */
  value: string;
  /** The same as a share of equity, when it is one. */
  share: string;
  limit: string;
  /** value ÷ limit (≥ 1 means at or past the limit); null when unknown. */
  used: number | null;
  meaning: string;
}

/** Equity at the session open, from equity and the day's result. */
export const equityAtOpen = (s: Pick<PortfolioSnapshot, 'equity' | 'day_pnl'>) => s.equity - s.day_pnl;

export function exposureRows(s: PortfolioSnapshot, policy: Policy | null | undefined): LimitRow[] {
  const eq = s.equity;
  const eqOpen = equityAtOpen(s);
  const ratio = (v: number, l: number | null) => (l && l > 0 ? v / l : null);
  const gl = policy ? policy.max_gross_frac * eq : null;
  const rl = policy ? policy.max_open_risk * eq : null;
  const loss = Math.max(0, -s.day_pnl);
  const lossFrac = eqOpen > 0 ? loss / eqOpen : null;
  return [
    {
      id: 'gross',
      label: 'Gross exposure',
      value: money(s.gross_exposure),
      share: pct(eq > 0 ? s.gross_exposure / eq : null),
      limit: policy ? pct(policy.max_gross_frac, 0) : '—',
      used: ratio(s.gross_exposure, gl),
      meaning: 'Value of all positions; a new order may not take it past the limit.',
    },
    {
      id: 'open_risk',
      label: 'Open risk',
      value: money(s.open_risk),
      share: pct(eq > 0 ? s.open_risk / eq : null, 2),
      limit: policy ? pct(policy.max_open_risk, 1) : '—',
      used: ratio(s.open_risk, rl),
      meaning: 'Loss if every position hit its stop.',
    },
    {
      id: 'positions',
      label: 'Open positions',
      value: int(s.open_positions),
      share: '',
      limit: policy ? `< ${int(policy.max_open_positions)}` : '—',
      used: policy ? ratio(s.open_positions, policy.max_open_positions) : null,
      meaning: 'Positions plus working entries must stay below the maximum.',
    },
    {
      id: 'daily_loss',
      label: 'Day loss',
      value: money(loss, 2),
      share: pct(lossFrac, 2),
      limit: policy ? pct(policy.max_daily_loss, 1) : '—',
      used: policy && lossFrac !== null ? ratio(lossFrac, policy.max_daily_loss) : null,
      meaning: 'At the limit, no new entries for the rest of the session.',
    },
    {
      id: 'drawdown',
      label: 'Drawdown',
      value: money(s.peak_equity - s.equity, 2),
      share: pct(s.drawdown, 2),
      limit: policy ? pct(policy.max_drawdown, 1) : '—',
      used: policy ? ratio(s.drawdown, policy.max_drawdown) : null,
      meaning: 'At the limit, the kill switch engages.',
    },
  ];
}

export interface SectorRow {
  sector: Sector;
  label: string;
  value: number;
  frac: number | null;
  used: number | null;
  positions: number;
}

/** Exposure by sector against `max_sector_frac × equity`, largest first. */
export function sectorRows(
  rows: readonly Pick<PositionRow, 'sector' | 'value'>[],
  equity: number,
  policy: Policy | null | undefined,
): SectorRow[] {
  const m = new Map<Sector, { value: number; positions: number }>();
  for (const r of rows) {
    if (!r.sector) continue;
    const cur = m.get(r.sector) ?? { value: 0, positions: 0 };
    m.set(r.sector, { value: cur.value + r.value, positions: cur.positions + 1 });
  }
  return [...m.entries()]
    .map(([sector, v]) => {
      const frac = equity > 0 ? v.value / equity : null;
      return {
        sector,
        label: codeText(sector),
        value: v.value,
        frac,
        used: policy && frac !== null ? frac / policy.max_sector_frac : null,
        positions: v.positions,
      };
    })
    .sort((a, b) => b.value - a.value || a.sector.localeCompare(b.sector));
}

/** Tone for a used-of-limit ratio: warn from 80%, danger at the limit. */
export function usedTone(used: number | null): 'ok' | 'warn' | 'danger' | 'muted' {
  if (used === null) return 'muted';
  if (used >= 1) return 'danger';
  if (used >= 0.8) return 'warn';
  return 'ok';
}
