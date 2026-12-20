/**
 * Plans screen logic (docs/12 §6.3), free of React: the pipeline and its counts, filters, how entries and targets
 * read, "why this size" (every sizing bound of docs/09 §4.1 with the binding one marked and consistency notes),
 * what each trail step means when it was not reached, and the abstentions summary ("why was nothing proposed").
 */
import { codeText, int, money, num, price } from '../../lib/format.ts';
import { entryPrice } from '../../lib/plan.ts';
import { parseTs, tradingDayOf } from '../../lib/time.ts';
import type {
  AbstainCode,
  Abstention,
  AllocationDecision,
  BucketId,
  EntrySpec,
  Evidence,
  PlanStatus,
  PlanTrailResponse,
  Policy,
  SizingBound,
  Target,
  TradePlan,
  TradingDay,
} from '../../lib/types.ts';
import { ZERO_BOUND_WORDS } from '../../ui/evidence/model.ts';

// ─────────────────────────── pipeline ───────────────────────────

/** Plan statuses in pipeline order: Proposed → Sized → Approved / Rejected → Working → Open → Closed / Expired. */
export const PIPELINE: readonly PlanStatus[] = [
  'proposed',
  'sized',
  'approved',
  'rejected',
  'working',
  'open',
  'closed',
  'expired',
  'cancelled',
  'shadow',
  'superseded',
];

/** Statuses of shadow plans: tracked for calibration, never sized, gated or traded (docs/08 §5). */
export const SHADOW_STATUSES: ReadonlySet<PlanStatus> = new Set(['shadow', 'superseded']);

/** True for a shadow plan (it has a `shadow_reason`; status `shadow` or `superseded`). */
export const isShadow = (p: Pick<TradePlan, 'status' | 'shadow_reason'>): boolean =>
  p.shadow_reason !== null || SHADOW_STATUSES.has(p.status);

/** Statuses after which a plan no longer changes. */
export const TERMINAL: ReadonlySet<PlanStatus> = new Set(['rejected', 'closed', 'expired', 'cancelled', 'superseded']);

/** The Real / Shadow / All filter of the plans list (`?shadow=`), as the API's `shadow=` value. */
export type ShadowView = 'real' | 'shadow' | 'all';
export const SHADOW_VIEWS: readonly ShadowView[] = ['real', 'shadow', 'all'];
export const SHADOW_QUERY: Record<ShadowView, 'exclude' | 'only' | 'include'> = {
  real: 'exclude',
  shadow: 'only',
  all: 'include',
};
/** The filter from the query string; anything else is the default, Real. */
export function parseShadowView(s: string | null | undefined): ShadowView {
  return s === 'shadow' || s === 'all' ? s : 'real';
}

/** A status from the query string, or null for "all". */
export function parseStatus(s: string | null | undefined): PlanStatus | null {
  return s && (PIPELINE as readonly string[]).includes(s) ? (s as PlanStatus) : null;
}

/** Count of plans per status (every status present, zero when none). */
export function statusCounts(plans: readonly TradePlan[]): Record<PlanStatus, number> {
  const out = Object.fromEntries(PIPELINE.map((s) => [s, 0])) as Record<PlanStatus, number>;
  for (const p of plans) out[p.status]++;
  return out;
}

/** The New York trading day a plan was created on, or null for a bad time. */
export function planDay(p: Pick<TradePlan, 'created'>): TradingDay | null {
  const ms = parseTs(p.created);
  return ms === null ? null : tradingDayOf(ms);
}

export interface PlanFilter {
  status: PlanStatus | null;
  strategy: string | null;
  bucket: BucketId | null;
  /** Only plans of this trading day; null for every day. */
  day: TradingDay | null;
}

/** Plans of the day (all filters but status); the status filter is applied separately so counts stay whole. */
export function plansOfScope<P extends TradePlan>(plans: readonly P[], f: Omit<PlanFilter, 'status'>): P[] {
  return plans.filter(
    (p) =>
      (!f.strategy || p.strategy.id === f.strategy) &&
      (!f.bucket || p.bucket === f.bucket) &&
      (!f.day || planDay(p) === f.day),
  );
}

export function filterPlans<P extends TradePlan>(plans: readonly P[], f: PlanFilter): P[] {
  return plansOfScope(plans, f).filter((p) => !f.status || p.status === f.status);
}

/** Distinct strategy ids, sorted. */
export function strategiesOf(plans: readonly { strategy: { id: string } }[]): string[] {
  return [...new Set(plans.map((p) => p.strategy.id))].sort();
}

// ─────────────────────────── prices ───────────────────────────

/** The entry as words: `limit 12.34`, `stop 12.30 · limit 12.35`, `market`. */
export function entryText(e: EntrySpec, tick?: number): string {
  if (e.type === 'limit') return `limit ${price(e.px, tick)}`;
  if (e.type === 'stop_limit') return `stop ${price(e.trigger, tick)} · limit ${price(e.limit, tick)}`;
  return 'market';
}

/** The entry in a table cell: `lmt 12.34`, `stp 12.30` (a stop-limit's trigger), `mkt`. */
export function entryShort(e: EntrySpec, tick?: number): string {
  if (e.type === 'limit') return `lmt ${price(e.px, tick)}`;
  if (e.type === 'stop_limit') return `stp ${price(e.trigger, tick)}`;
  return 'mkt';
}

/** Targets: `12.80` for one, `12.80 (50%) · 13.10 (50%)` for several. */
export function targetText(targets: readonly Target[], tick?: number): string {
  if (targets.length === 0) return '—';
  if (targets.length === 1) return price(targets[0]!.px, tick);
  return targets.map((t) => `${price(t.px, tick)} (${num(t.frac * 100, 0)}%)`).join(' · ');
}

/** Reward to risk of the first target: (target − E) / R per share. */
export function rewardRisk(p: Pick<TradePlan, 'entry' | 'ref_px' | 'targets' | 'r_per_share'>): number | null {
  const t = p.targets[0];
  if (!t || !(p.r_per_share > 0)) return null;
  return (t.px - entryPrice(p)) / p.r_per_share;
}

// ─────────────────────────── why this size ───────────────────────────

export type SizingRowId = 'risk' | 'kelly' | 'cash' | 'position_cap' | 'liquidity' | 'bucket';

export interface SizingRow {
  id: SizingRowId;
  label: string;
  /** Shares this bound allows; null for the Kelly row (it scales the risk bound). */
  qty: number | null;
  /** The value shown in the bound column. */
  value: string;
  formula: string;
  /** Marked as the bound that set the quantity. */
  binding: boolean;
  /** The smallest of the five quantity bounds (ties broken in docs/09 order). */
  smallest: boolean;
}

/** The five quantity bounds in docs/09 tie-break order. */
const QTY_BOUNDS = ['risk', 'cash', 'position_cap', 'liquidity', 'bucket'] as const;
type QtyBound = (typeof QTY_BOUNDS)[number];

const qtyOf = (a: AllocationDecision, b: QtyBound): number =>
  b === 'risk'
    ? a.qty_by_risk
    : b === 'cash'
      ? a.qty_by_cash
      : b === 'position_cap'
        ? a.qty_by_position_cap
        : b === 'liquidity'
          ? a.qty_by_liquidity
          : a.qty_by_bucket;

/** The smallest quantity bound, ties broken Risk, Cash, PositionCap, Liquidity, Bucket. */
export function smallestBound(a: AllocationDecision): { bound: QtyBound; qty: number } {
  let best: { bound: QtyBound; qty: number } = { bound: 'risk', qty: a.qty_by_risk };
  for (const b of QTY_BOUNDS) {
    const q = qtyOf(a, b);
    if (q < best.qty) best = { bound: b, qty: q };
  }
  return best;
}

export const BOUND_LABEL: Record<SizingBound, string> = {
  risk: 'Risk',
  cash: 'Cash',
  position_cap: 'Position cap',
  liquidity: 'Liquidity',
  bucket: 'Bucket envelope',
  kelly: 'Kelly',
  slots: 'Open-position slots',
  min_notional: 'Minimum notional',
  zero: 'Zero',
};

/** Short bound names for a table cell. */
export const BOUND_SHORT: Record<SizingBound, string> = {
  risk: 'risk',
  cash: 'cash',
  position_cap: 'pos cap',
  liquidity: 'liquidity',
  bucket: 'bucket',
  kelly: 'kelly',
  slots: 'slots',
  min_notional: 'min notional',
  zero: 'zero',
};

/** Every bound behind one allocation, in docs/09 order, with the binding one marked. */
export function sizingRows(a: AllocationDecision): SizingRow[] {
  const min = smallestBound(a);
  const kellyBinds = a.binding === 'kelly';
  const zeroBinds = a.binding === 'zero';
  const mark = (b: QtyBound) =>
    a.binding === b || (kellyBinds && b === 'risk') || (zeroBinds && b === min.bound && min.qty <= 0);
  const row = (b: QtyBound, formula: string): SizingRow => ({
    id: b,
    label: BOUND_LABEL[b],
    qty: qtyOf(a, b),
    value: int(qtyOf(a, b)),
    formula,
    binding: mark(b),
    smallest: b === min.bound,
  });
  return [
    row('risk', 'f × equity at open ÷ (R per share + cost per share)'),
    {
      id: 'kelly',
      label: 'Kelly',
      qty: null,
      value: `${num(a.kelly_scale, 2)}×`,
      formula: 'f = min(risk per trade, Kelly fraction × f*); scale = f ÷ risk per trade',
      binding: kellyBinds,
      smallest: false,
    },
    row('cash', 'available ÷ (E × (1 + market buffer))'),
    row('position_cap', 'max position fraction × equity at open ÷ E'),
    row('liquidity', 'min(max ADV fraction × ADV20, participation × minute volume × fill minutes)'),
    row('bucket', '(envelope − used − reserved) ÷ E'),
  ];
}

export interface SizingNote {
  tone: 'muted' | 'warn';
  text: string;
}

/**
 * Plain sentences that explain the size, and warnings when the recorded allocation disagrees with its own bounds or
 * with the policy (these point at a sizing bug).
 */
export function sizingNotes(a: AllocationDecision, plan: TradePlan, policy: Policy | null | undefined): SizingNote[] {
  const out: SizingNote[] = [];
  const min = smallestBound(a);
  const E = entryPrice(plan);
  const perShare = plan.r_per_share + plan.est_cost_per_share;
  if (a.qty > 0) {
    const why =
      a.binding === 'kelly'
        ? `The Kelly term cut the risk fraction to ${num(a.kelly_scale, 2)}× of risk per trade, and the risk bound set ${int(a.qty)} shares.`
        : `The ${BOUND_LABEL[a.binding].toLowerCase()} bound set ${int(a.qty)} shares; every other bound allows more or the same.`;
    out.push({ tone: 'muted', text: why });
    if (a.qty !== Math.max(0, min.qty))
      out.push({
        tone: 'warn',
        text: `Quantity ${int(a.qty)} differs from the smallest bound (${BOUND_LABEL[min.bound].toLowerCase()}, ${int(min.qty)}).`,
      });
    if (a.binding !== 'kelly' && a.binding !== 'zero' && a.binding !== min.bound)
      out.push({
        tone: 'warn',
        text: `The marked binding bound is ${BOUND_LABEL[a.binding].toLowerCase()}, but the smallest is ${BOUND_LABEL[min.bound].toLowerCase()}.`,
      });
    if (policy && a.qty * E < policy.min_notional)
      out.push({
        tone: 'warn',
        text: `Notional ${money(a.qty * E)} is below the minimum notional ${money(policy.min_notional)}; sizing should have given 0.`,
      });
  } else {
    // The engine names the bound that reached zero (Kelly, Risk, Cash, PositionCap, Liquidity, Bucket, Slots,
    // MinNotional; Zero only for a non-positive loss per share), so the sentence comes from `binding`.
    out.push({ tone: 'muted', text: `Not funded: zero quantity, ${ZERO_BOUND_WORDS[a.binding]}.` });
  }
  const expectRisk = a.qty * perShare;
  if (Math.abs(expectRisk - a.risk) > Math.max(1, 0.01 * expectRisk))
    out.push({
      tone: 'warn',
      text: `Recorded risk ${money(a.risk)} differs from quantity × (R + cost per share) = ${money(expectRisk)}.`,
    });
  return out;
}

// ─────────────────────────── trail steps ───────────────────────────

/** Why a trail step has nothing yet, from the plan's status. */
export function missingStepText(
  step: 'allocation' | 'decision' | 'orders' | 'fills' | 'trade',
  status: PlanStatus,
): string {
  if (step === 'allocation' || step === 'decision')
    return status === 'proposed' ? 'Waiting for the next allocation pass.' : 'Not recorded for this plan.';
  if (step === 'orders') {
    if (status === 'rejected') return 'No orders: the risk gate rejected the plan.';
    if (status === 'proposed' || status === 'sized') return 'No orders until the plan is approved.';
    if (status === 'approved') return 'Orders are created at the next step.';
    return 'No orders recorded.';
  }
  if (step === 'fills') {
    if (status === 'expired') return 'No fills: the entry expired unfilled.';
    if (status === 'cancelled') return 'No fills: the plan was cancelled.';
    if (status === 'rejected') return 'No fills: the plan was rejected.';
    if (status === 'working') return 'The entry is working; no fill yet.';
    return 'No fills yet.';
  }
  if (status === 'open') return 'The position is still open.';
  if (TERMINAL.has(status) && status !== 'closed') return 'No trade: the plan never opened a position.';
  return 'No trade yet.';
}

/** The plan's orders ordered entry first, then by id. */
export function trailOrders(t: Pick<PlanTrailResponse, 'orders'>) {
  const rank = { entry: 0, stop_loss: 1, take_profit: 2, exit: 3 } as const;
  return [...t.orders].sort((a, b) => rank[a.intent.role] - rank[b.intent.role] || a.id - b.id);
}

// ─────────────────────────── abstentions ───────────────────────────

/** What each abstention code means (docs/08 §1, §3). */
export const ABSTAIN_MEANING: Record<AbstainCode, string> = {
  not_warm: 'Inference was not warmed up for the symbol yet (too little history).',
  stale_data: 'The quote or features were too old to act on.',
  low_confidence: 'The setup formed, but better plans by conservative edge took the per-scan slots.',
  halted: 'The symbol was halted.',
  no_setup: 'A setup was forming, but its stop distance or reward to risk failed the common rules.',
  negative_edge: 'Expected net R (conservative) was below the minimum edge, even before costs.',
  outside_bucket: "The setup formed outside the playbook's time bucket.",
  regime_blocked: 'The market regime was hostile: P(stress) at or above the block level.',
  costs_exceed_edge: 'The gross edge was enough, but estimated costs pulled the net edge below the minimum.',
  burn_in: 'Made during a burn-in session: kept as a shadow plan to seed calibration, never traded.',
};

export const ABSTAIN_CODES = Object.keys(ABSTAIN_MEANING) as AbstainCode[];

export function parseAbstainCode(s: string | null | undefined): AbstainCode | null {
  return s && (ABSTAIN_CODES as string[]).includes(s) ? (s as AbstainCode) : null;
}

/** A stable key for an abstention (they carry no id). */
export const abstentionKey = (a: Abstention): string => `${a.as_of}|${a.symbol}|${a.strategy.id}|${a.code}`;

export interface AbstainCount {
  code: AbstainCode;
  count: number;
  strategies: string[];
}

/** Abstentions per code, most frequent first (ties by code). */
export function abstentionSummary(list: readonly Abstention[]): AbstainCount[] {
  const m = new Map<AbstainCode, { count: number; strategies: Set<string> }>();
  for (const a of list) {
    const e = m.get(a.code) ?? { count: 0, strategies: new Set<string>() };
    e.count++;
    e.strategies.add(a.strategy.id);
    m.set(a.code, e);
  }
  return [...m.entries()]
    .map(([code, e]) => ({ code, count: e.count, strategies: [...e.strategies].sort() }))
    .sort((a, b) => b.count - a.count || a.code.localeCompare(b.code));
}

/** One sentence answering "why was nothing proposed" for the day's scope. */
/** `limit`: the page size the list was asked with; a full page means the server had more. */
export function abstentionHeadline(
  plans: number,
  list: readonly Abstention[],
  limit = Number.POSITIVE_INFINITY,
): string {
  if (list.length === 0)
    return plans === 0
      ? 'No plans and no abstentions: no playbook found a forming setup (setups that never form are skipped, not recorded).'
      : 'No abstentions: every forming setup became a plan.';
  const top = abstentionSummary(list)[0]!;
  const head = `${int(list.length)} abstention${list.length === 1 ? '' : 's'} against ${int(plans)} plan${plans === 1 ? '' : 's'}; most often ${codeText(top.code)} (${int(top.count)}).`;
  return list.length >= limit
    ? `The first ${head} The server sends at most ${int(limit)} per request; choose one day to see the rest.`
    : head;
}

/** The detail evidence in one line: `outcome.exp_r_net_lo −0.04 · rvol 2.10`. */
export function evidenceLine(detail: readonly Evidence[]): string {
  if (detail.length === 0) return '—';
  return detail
    .map((e) => `${e.key} ${e.missing || e.value === null ? '—' : num(e.value, Math.abs(e.value) >= 100 ? 0 : 2)}`)
    .join(' · ');
}

/** A link inside the console that keeps the viewed run: `hrefWithRun('/orders', { plan: '7' }, search)`. */
export function hrefWithRun(path: string, query: Record<string, string>, search: string): string {
  const q = new URLSearchParams(query);
  const run = new URLSearchParams(search).get('run');
  if (run) q.set('run', run);
  const s = q.toString();
  return s ? `${path}?${s}` : path;
}
