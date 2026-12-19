/**
 * Decisions behind the evidence components: order of risk checks, the plan trail's steps, and how an evidence item
 * is drawn. Pure and tested.
 */
import { codeText, int, money, num, pct, price, rMultiple, statusText } from '../../lib/format.ts';
import type { Evidence, PlanTrailResponse, RiskCheck, RiskCode } from '../../lib/types.ts';

/** Failed checks first, otherwise the fixed order the gate ran them in. */
export function orderChecks(checks: readonly RiskCheck[]): RiskCheck[] {
  return checks
    .map((c, i) => ({ c, i }))
    .sort((a, b) => Number(a.c.passed) - Number(b.c.passed) || a.i - b.i)
    .map((x) => x.c);
}

/** Codes whose value and limit are fractions of equity (shown as percentages). */
const FRACTION_CODES = new Set<RiskCode>([
  'daily_loss_limit',
  'drawdown_limit',
  'position_cap',
  'symbol_concentration',
  'sector_cap',
  'gross_exposure',
  'open_risk',
  'liquidity_cap',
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
  if (c.code === 'insufficient_cash' || c.code === 'bucket_envelope')
    return { value: money(c.value), limit: money(c.limit) };
  if (c.code === 'pump_risk') return { value: num(c.value, 0), limit: num(c.limit, 0) };
  return { value: num(c.value, c.value % 1 === 0 ? 0 : 2), limit: num(c.limit, c.limit % 1 === 0 ? 0 : 2) };
}

export const checkLabel = (code: RiskCode) => codeText(code).replace(/^\w/, (c) => c.toUpperCase());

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
