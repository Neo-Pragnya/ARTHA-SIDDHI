/**
 * Decisions behind the evidence components: order of risk checks, the plan trail's steps, and how an evidence item
 * is drawn. Pure and tested.
 */
import { codeText, int, money, num, pct, price, rMultiple, statusText } from '../../lib/format.ts';
import type { Evidence, PlanTrailResponse, RiskCheck, RiskCode, SizingBound } from '../../lib/types.ts';

/** Failed checks first, otherwise the fixed order the gate ran them in. */
export function orderChecks(checks: readonly RiskCheck[]): RiskCheck[] {
  return checks
    .map((c, i) => ({ c, i }))
    .sort((a, b) => Number(a.c.passed) - Number(b.c.passed) || a.i - b.i)
    .map((x) => x.c);
}

/** Codes whose value and limit are fractions of equity (shown as percentages). */
const FRACTION_CODES = new Set<RiskCode>(['daily_loss_limit', 'drawdown_limit']);
/** Codes whose value and limit are dollars (the gate compares exposure and open risk with their caps in dollars). */
const DOLLAR_CODES = new Set<RiskCode>([
  'insufficient_cash',
  'bucket_envelope',
  'position_cap',
  'symbol_concentration',
  'sector_cap',
  'gross_exposure',
  'open_risk',
]);
/** Codes that are pass/fail only (value and limit carry no meaning to show). */
const BOOLEAN_CODES = new Set<RiskCode>([
  'environment_refused',
  'kill_switch',
  'halted',
  'outside_session',
  'bucket_closed',
  'side_not_allowed',
  'event_restricted',
  'duplicate_intent',
  'overnight_not_allowed',
]);

/** How a check's value and limit read: `0.8% ≤ 1.5%`, `12.0 bps ≤ 25.0 bps`, or nothing for yes/no checks. */
export function checkText(c: RiskCheck): { value: string; limit: string } | null {
  if (BOOLEAN_CODES.has(c.code)) return null;
  if (FRACTION_CODES.has(c.code)) return { value: pct(c.value), limit: pct(c.limit) };
  if (c.code === 'spread_wide') return { value: `${num(c.value, 1)} bps`, limit: `${num(c.limit, 1)} bps` };
  if (c.code === 'stale_data') return { value: `${int(c.value)} s`, limit: `${int(c.limit)} s` };
  if (c.code === 'price_below_min' || c.code === 'invalid_stop')
    return { value: price(c.value), limit: price(c.limit) };
  if (DOLLAR_CODES.has(c.code)) return { value: money(c.value), limit: money(c.limit) };
  if (c.code === 'liquidity_cap' || c.code === 'zero_quantity')
    return { value: `${int(c.value)} sh`, limit: `${int(c.limit)} sh` };
  if (c.code === 'pump_risk') return { value: num(c.value, 0), limit: num(c.limit, 0) };
  return { value: num(c.value, c.value % 1 === 0 ? 0 : 2), limit: num(c.limit, c.limit % 1 === 0 ? 0 : 2) };
}

export const checkLabel = (code: RiskCode) => codeText(code).replace(/^\w/, (c) => c.toUpperCase());

/** Plain-language meaning of every risk code (docs/09 §5): what must hold for the check to pass. */
export const RISK_CODE_MEANING: Record<RiskCode, string> = {
  environment_refused: 'Orders are allowed only in a backtest or paper run; anything else is refused.',
  kill_switch: 'The kill switch must be armed, not engaged; while engaged no new entries are made.',
  daily_loss_limit:
    "Today's loss as a share of equity at the open (negative on an up day) must not exceed the daily loss limit.",
  drawdown_limit: 'The fall from peak equity, as a share of the peak, must not exceed the maximum drawdown.',
  stale_data: 'The latest quote and features must be no older than the maximum data age.',
  halted: 'The symbol must not be halted.',
  outside_session: 'Now must be inside the regular session (or pre-market when it is enabled).',
  bucket_closed: "The plan's bucket must be the current bucket, enabled, and before its entry cut-off.",
  side_not_allowed: 'Only long entries are allowed unless shorting is enabled.',
  price_below_min: 'The entry price must be at or above the minimum price.',
  pump_risk: 'The pump-pattern risk score must be below the blocking level.',
  event_restricted: 'No restricted catalyst (offering, promotion) for the symbol in the last session.',
  zero_quantity: 'Sizing must give more than zero shares.',
  invalid_stop: 'A stop must exist below the entry and at least the minimum number of ticks away.',
  insufficient_cash: 'Cost with the market buffer and fees must fit in available cash (settled minus reserved).',
  bucket_envelope: "Used plus reserved plus this order must fit in the bucket's envelope for the day.",
  position_cap: "The order's notional must not exceed the position cap as a share of equity at the open.",
  symbol_concentration: 'Existing plus new exposure in the symbol must stay within its share of equity.',
  sector_cap: 'Exposure to the sector after the order must stay within the sector share of equity.',
  gross_exposure: 'Total exposure after the order must stay within the gross share of equity.',
  max_open_positions: 'Positions plus working entries must be fewer than the maximum.',
  open_risk: 'Risk to the stops across all positions, after the order, must stay within its share of equity.',
  liquidity_cap: 'The quantity must not exceed the allowed fraction of 20-day average daily volume.',
  spread_wide: 'The quoted spread must not be wider than the maximum.',
  order_rate: 'Orders created in the last 60 seconds must be fewer than the per-minute maximum.',
  duplicate_intent: "The order's idempotency key must not have been seen before.",
  overnight_not_allowed: 'The order must not leave a position open past flat-by unless overnight holding is allowed.',
};

/**
 * Why a quantity is zero, in words, from the bound that reached zero (the `binding` of the `zero_quantity` check and
 * of an unfunded allocation): "zero quantity: bucket envelope used up".
 */
export const ZERO_BOUND_WORDS: Record<SizingBound, string> = {
  risk: 'the risk budget allows no whole share',
  cash: 'no settled cash available',
  position_cap: 'the position cap is used up',
  liquidity: 'the liquidity cap allows no whole share',
  bucket: 'bucket envelope used up',
  kelly: 'Kelly sizing found no edge (f* ≤ 0)',
  slots: 'no open-position slot left',
  min_notional: 'the order would be below the minimum notional',
  zero: 'the loss per share is zero or negative',
};

/** The check's label, with the bound that reached zero in words for a zero-quantity check that carries one. */
export function checkHeadline(c: RiskCheck): string {
  if (c.code === 'zero_quantity' && c.binding) return `Zero quantity: ${ZERO_BOUND_WORDS[c.binding]}`;
  return checkLabel(c.code);
}

export type Comparator = '<' | '≤' | '≥' | '>';

/**
 * How a check's value is compared with its limit when it passes (docs/09 §5). Yes/no checks are absent. The loss
 * and drawdown checks record the loss as a positive fraction against a positive limit and pass at the limit.
 */
export const CHECK_COMPARATOR: Partial<Record<RiskCode, Comparator>> = {
  daily_loss_limit: '≤',
  drawdown_limit: '≤',
  stale_data: '≤',
  price_below_min: '≥',
  pump_risk: '<',
  zero_quantity: '>',
  invalid_stop: '≥',
  insufficient_cash: '≤',
  bucket_envelope: '≤',
  position_cap: '≤',
  symbol_concentration: '≤',
  sector_cap: '≤',
  gross_exposure: '≤',
  max_open_positions: '<',
  open_risk: '≤',
  liquidity_cap: '≤',
  spread_wide: '≤',
  order_rate: '<',
};

/**
 * Whether the recorded result agrees with value against limit: true or false, or null for yes/no checks. A false
 * here points at a gate (or recording) bug, so the console shows it.
 */
export function checkConsistent(c: RiskCheck): boolean | null {
  const op = CHECK_COMPARATOR[c.code];
  if (!op || !Number.isFinite(c.value) || !Number.isFinite(c.limit)) return null;
  const eps = 1e-9 * Math.max(1, Math.abs(c.limit));
  const holds =
    op === '<'
      ? c.value < c.limit - eps
      : op === '≤'
        ? c.value <= c.limit + eps
        : op === '≥'
          ? c.value >= c.limit - eps
          : c.value > c.limit + eps;
  return holds === c.passed;
}

/** The comparator as shown for a check's result: the pass comparator, or its negation when the check failed. */
export function shownComparator(c: RiskCheck): string | null {
  const op = CHECK_COMPARATOR[c.code];
  if (!op) return null;
  if (c.passed) return op;
  return ({ '<': '≥', '≤': '>', '≥': '<', '>': '≤' } as const)[op];
}

// ─────────────────────────── evidence ───────────────────────────

export interface EvidenceView {
  key: string;
  value: string;
  /** Bar from the centre for signed values, from the left otherwise; fractions 0..1 of the half or whole width. */
  bar: { from: number; to: number } | null;
  signed: boolean;
  weight: string;
  missing: boolean;
  note: string | null;
}

export function evidenceView(e: Evidence): EvidenceView {
  const signed = e.norm !== null && e.norm < 0;
  let bar: EvidenceView['bar'] = null;
  if (e.norm !== null && Number.isFinite(e.norm)) {
    const n = Math.max(-1, Math.min(1, e.norm));
    bar = signed ? { from: 0.5 + n / 2, to: 0.5 } : { from: 0, to: n };
  }
  return {
    key: e.key,
    value:
      e.missing || e.value === null ? '—' : num(e.value, Math.abs(e.value) >= 100 ? 0 : Math.abs(e.value) >= 1 ? 2 : 3),
    bar,
    signed,
    weight: e.weight === 0 ? 'info' : num(e.weight, 2),
    missing: e.missing || e.value === null,
    note: e.note,
  };
}

/** Evidence ordered by contribution: weight × norm, missing last. */
export function orderEvidence(items: readonly Evidence[]): Evidence[] {
  const score = (e: Evidence) =>
    e.missing || e.norm === null ? Number.NEGATIVE_INFINITY : e.weight * Math.abs(e.norm);
  return items
    .map((e, i) => ({ e, i }))
    .sort((a, b) => score(b.e) - score(a.e) || a.i - b.i)
    .map((x) => x.e);
}

// ─────────────────────────── plan trail ───────────────────────────

export type TrailStepId = 'plan' | 'allocation' | 'decision' | 'orders' | 'fills' | 'trade';

export interface TrailStep {
  id: TrailStepId;
  label: string;
  reached: boolean;
  /** A status code for StateBadge, when there is one. */
  state: string | null;
  summary: string;
}

/** plan → allocation → decision → orders → fills → trade; each step present or "not reached". */
export function trailSteps(t: Partial<PlanTrailResponse> | null | undefined): TrailStep[] {
  const plan = t?.plan;
  const a = t?.allocation ?? null;
  const d = t?.decision ?? null;
  const orders = t?.orders ?? [];
  const fills = t?.fills ?? [];
  const trade = t?.trade ?? null;
  const failed = d ? d.checks.filter((c) => !c.passed).length : 0;
  return [
    {
      id: 'plan',
      label: 'Plan',
      reached: !!plan,
      state: plan?.status ?? null,
      summary: plan
        ? `${codeText(plan.thesis)} · stop ${price(plan.stop_px)} · ${plan.targets.length} target(s)`
        : 'Not reached',
    },
    {
      id: 'allocation',
      label: 'Allocation',
      reached: !!a,
      state: a ? (a.qty > 0 ? 'sized' : 'rejected') : null,
      summary: a ? `${int(a.qty)} shares · binding ${codeText(a.binding)} · risk ${money(a.risk)}` : 'Not reached',
    },
    {
      id: 'decision',
      label: 'Risk decision',
      reached: !!d,
      state: d ? (d.approved ? 'approved' : 'rejected') : null,
      summary: d
        ? d.approved
          ? `All ${d.checks.length} checks passed`
          : `${failed} of ${d.checks.length} checks failed`
        : 'Not reached',
    },
    {
      id: 'orders',
      label: 'Orders',
      reached: orders.length > 0,
      state: orders.length > 0 ? (orders[0]?.status ?? null) : null,
      summary:
        orders.length > 0
          ? orders.map((o) => `${codeText(o.intent.role)} ${statusText(o.status)}`).join(' · ')
          : 'Not reached',
    },
    {
      id: 'fills',
      label: 'Fills',
      reached: fills.length > 0,
      state: fills.length > 0 ? 'filled' : null,
      summary:
        fills.length > 0
          ? `${fills.length} fill(s) · ${int(fills.reduce((s, f) => s + f.qty, 0))} shares`
          : 'Not reached',
    },
    {
      id: 'trade',
      label: 'Trade',
      reached: !!trade,
      state: trade ? 'closed' : null,
      summary: trade
        ? `${rMultiple(trade.r)} · ${codeText(trade.exit_reason)} · net ${money(trade.net, 2)}`
        : 'Not reached',
    },
  ];
}
