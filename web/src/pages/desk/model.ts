/**
 * Pure logic of the Desk (docs/12 §6.1): screener tabs, tag and text filters, the default selection, the regime
 * bar, hypotheses in probability order, which plan's levels the chart draws, which evidence the inspector shows,
 * and the manual order form (validation and the gate decision that answers it).
 */
import { codeText } from '../../lib/format.ts';
import { parseTs } from '../../lib/time.ts';
import {
  type Evidence,
  type InferenceResult,
  type ManualOrderBody,
  type MarketRegime,
  type OrderKind,
  type OrderSide,
  type PatternHypothesis,
  REGIME_STATES,
  type RegimeState,
  type RiskDecision,
  type ScreenerRow,
  type Tag,
  type TradePlan,
  type Ts,
} from '../../lib/types.ts';

// ─────────────────────────── screener ───────────────────────────

export type ScreenerTab = 'candidates' | 'rejected' | 'held';
export const SCREENER_TABS: readonly { id: ScreenerTab; label: string }[] = [
  { id: 'candidates', label: 'Candidates' },
  { id: 'rejected', label: 'Rejected' },
  { id: 'held', label: 'Held' },
];

export const TAGS: readonly Tag[] = [
  'gap_up',
  'gap_down',
  'high_rvol',
  'squeeze',
  'trend_day',
  'near_high',
  'catalyst',
  'illiquid',
  'pump_risk',
];

/** Tag words as the console writes them ("pump-pattern risk", never an accusation). */
export const tagText = (t: Tag): string => (t === 'pump_risk' ? 'pump-pattern risk' : codeText(t));

/** Rows of one tab: eligible candidates, rejected symbols, or symbols with a position. */
export function tabRows(rows: readonly ScreenerRow[], tab: ScreenerTab): ScreenerRow[] {
  if (tab === 'rejected') return rows.filter((r) => !r.eligible);
  if (tab === 'held') return rows.filter((r) => r.has_position);
  return rows.filter((r) => r.eligible);
}

export function tabCounts(rows: readonly ScreenerRow[]): Record<ScreenerTab, number> {
  return {
    candidates: rows.filter((r) => r.eligible).length,
    rejected: rows.filter((r) => !r.eligible).length,
    held: rows.filter((r) => r.has_position).length,
  };
}

/** Text (ticker, tags, rejection codes; every term must match) and tag filter. */
export function filterScreener(rows: readonly ScreenerRow[], q: string, tag: Tag | null): ScreenerRow[] {
  const terms = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter((r) => {
    if (tag && !r.tags.includes(tag)) return false;
    if (terms.length === 0) return true;
    const hay = [r.ticker, ...r.tags.map(tagText), ...r.rejections.map(codeText), r.top_pattern ?? '']
      .join(' ')
      .toLowerCase();
    return terms.every((t) => hay.includes(t));
  });
}

/** Tag counts over the rows of the current tab (only tags that occur), in the fixed tag order. */
export function tagCounts(rows: readonly ScreenerRow[]): { tag: Tag; n: number }[] {
  return TAGS.map((tag) => ({ tag, n: rows.filter((r) => r.tags.includes(tag)).length })).filter((x) => x.n > 0);
}

export const parseTag = (s: string | null): Tag | null =>
  (TAGS as readonly string[]).includes(s ?? '') ? (s as Tag) : null;

export function parseScreenerTab(s: string | null): ScreenerTab {
  return s === 'rejected' || s === 'held' ? s : 'candidates';
}

/** The ticker to show when the URL names none (or one that left the scan): the top-ranked candidate. */
export function effectiveSelection(rows: readonly ScreenerRow[], sel: string | null): string | null {
  if (sel) return sel;
  const top = rows.filter((r) => r.eligible).sort((a, b) => (a.rank ?? 1e9) - (b.rank ?? 1e9))[0];
  return top?.ticker ?? rows[0]?.ticker ?? null;
}

/** Score as a 0–1 bar fraction (scores are 0–100). */
export const scoreFrac = (score: number): number => Math.min(1, Math.max(0, score / 100));

// ─────────────────────────── inspector ───────────────────────────

export const REGIME_LABEL: Record<RegimeState, string> = { bull: 'Bull', chop: 'Chop', bear: 'Bear', stress: 'Stress' };

export interface RegimeSlice {
  state: RegimeState;
  label: string;
  p: number;
  /** Left edge, 0–1. */
  from: number;
}

/** The four-state probability bar: slices in the fixed state order, each with its share and left edge. */
export function regimeSlices(r: MarketRegime | null | undefined): RegimeSlice[] {
  if (!r) return [];
  const total = r.probs.reduce((a, b) => a + (Number.isFinite(b) ? b : 0), 0) || 1;
  let from = 0;
  return REGIME_STATES.map((state, i) => {
    const p = (r.probs[i] ?? 0) / total;
    const s = { state, label: REGIME_LABEL[state], p, from };
    from += p;
    return s;
  });
}

/** Hypotheses with the most probable first (ties keep the wire order). */
export function byProbability(hs: readonly PatternHypothesis[] | undefined): PatternHypothesis[] {
  return [...(hs ?? [])]
    .map((h, i) => ({ h, i }))
    .sort((a, b) => b.h.prob.p - a.h.prob.p || a.i - b.i)
    .map((x) => x.h);
}

/** The plan whose levels the chart draws: the hovered one, else the selected one. */
export function levelsPlan(
  plans: readonly TradePlan[],
  hovered: number | null,
  selected: string | null,
): TradePlan | null {
  if (hovered !== null) {
    const h = plans.find((p) => p.id === hovered);
    if (h) return h;
  }
  return plans.find((p) => String(p.id) === selected) ?? null;
}

/** Plans still in play first (by status order), then the rest; newest first within. */
const STATUS_ORDER = ['open', 'working', 'approved', 'sized', 'proposed', 'rejected', 'closed', 'expired', 'cancelled'];
export function inspectorPlans(plans: readonly TradePlan[]): TradePlan[] {
  return [...plans].sort(
    (a, b) =>
      STATUS_ORDER.indexOf(a.status) - STATUS_ORDER.indexOf(b.status) ||
      b.created.localeCompare(a.created) ||
      b.id - a.id,
  );
}

export interface EvidenceChoice {
  /** The `?ev=` value. */
  id: string;
  title: string;
  items: Evidence[];
}

/**
 * The evidence the inspector lists: `plan:17`, `intraday:trend_up`, `multiday:rally`, or `score` (the screener
 * components). Defaults to the selected plan, else the top intraday hypothesis, else the score.
 */
export function evidenceChoice(
  ev: string | null,
  ctx: {
    plans: readonly TradePlan[];
    inference: InferenceResult | null | undefined;
    row: ScreenerRow | undefined;
    plan: string | null;
  },
): EvidenceChoice | null {
  const fromId = (id: string): EvidenceChoice | null => {
    const [kind, key] = id.split(':');
    if (kind === 'plan') {
      const p = ctx.plans.find((x) => String(x.id) === key);
      return p ? { id, title: `Plan #${p.id} (${p.strategy.id})`, items: p.evidence } : null;
    }
    if (kind === 'intraday' || kind === 'multiday') {
      const h = (kind === 'intraday' ? ctx.inference?.intraday : ctx.inference?.multiday)?.find((x) => x.kind === key);
      return h
        ? { id, title: `${codeText(h.kind)} (${kind === 'intraday' ? 'day type' : 'episode'})`, items: h.evidence }
        : null;
    }
    if (kind === 'score' && ctx.row)
      return { id, title: `Screener score ${ctx.row.score.toFixed(1)}`, items: ctx.row.components };
    if (kind === 'pump' && ctx.row?.pump_risk)
      return {
        id,
        title: `Pump-pattern risk ${ctx.row.pump_risk.score.toFixed(0)}`,
        items: ctx.row.pump_risk.evidence,
      };
    return null;
  };
  if (ev) {
    const c = fromId(ev);
    if (c) return c;
  }
  if (ctx.plan) {
    const c = fromId(`plan:${ctx.plan}`);
    if (c) return c;
  }
  const top = byProbability(ctx.inference?.intraday)[0];
  if (top) return fromId(`intraday:${top.kind}`);
  return fromId('score');
}

// ─────────────────────────── manual order ───────────────────────────

export type OrderType = OrderKind['type'];
export const ORDER_TYPES: readonly OrderType[] = ['market', 'limit', 'stop', 'stop_limit'];

export interface OrderForm {
  side: OrderSide;
  qty: string;
  type: OrderType;
  /** Limit price (limit, stop-limit). */
  px: string;
  /** Trigger price (stop, stop-limit). */
  trigger: string;
  /** Protective stop sent as `stop_px`. */
  stopPx: string;
}

export const EMPTY_ORDER: OrderForm = { side: 'buy', qty: '', type: 'limit', px: '', trigger: '', stopPx: '' };

export type OrderErrors = Partial<Record<'qty' | 'px' | 'trigger' | 'stopPx', string>>;

const positive = (s: string): number | null => {
  const t = s.trim();
  if (!t) return null;
  const v = Number(t);
  return Number.isFinite(v) && v > 0 ? v : Number.NaN;
};

/** Validates the form and builds the request body (`body` is null while any error remains). */
export function buildOrder(
  ticker: string,
  f: OrderForm,
  last: number | null,
): { body: ManualOrderBody | null; errors: OrderErrors } {
  const errors: OrderErrors = {};
  const qty = Number(f.qty.trim());
  if (!f.qty.trim() || !Number.isInteger(qty) || qty <= 0) errors.qty = 'Whole number of shares above zero.';
  const px = positive(f.px);
  const trigger = positive(f.trigger);
  const stopPx = positive(f.stopPx);
  const needPx = f.type === 'limit' || f.type === 'stop_limit';
  const needTrigger = f.type === 'stop' || f.type === 'stop_limit';
  if (needPx && (px === null || Number.isNaN(px))) errors.px = 'A limit price above zero.';
  if (needTrigger && (trigger === null || Number.isNaN(trigger))) errors.trigger = 'A trigger price above zero.';
  if (stopPx !== null && Number.isNaN(stopPx)) errors.stopPx = 'A price above zero, or leave empty.';
  const ref = (needPx ? px : needTrigger ? trigger : last) ?? null;
  if (stopPx !== null && !Number.isNaN(stopPx) && ref !== null && !Number.isNaN(ref)) {
    if (f.side === 'buy' && stopPx >= ref) errors.stopPx = 'For a buy the stop must be below the entry.';
    if (f.side === 'sell' && stopPx <= ref) errors.stopPx = 'For a sell the stop must be above the entry.';
  }
  if (Object.keys(errors).length > 0) return { body: null, errors };
  let kind: OrderKind;
  if (f.type === 'market') kind = { type: 'market' };
  else if (f.type === 'limit') kind = { type: 'limit', px: px! };
  else if (f.type === 'stop') kind = { type: 'stop', px: trigger! };
  else kind = { type: 'stop_limit', stop: trigger!, limit: px! };
  return { body: { ticker, side: f.side, qty, kind, stop_px: stopPx ?? null }, errors };
}

/**
 * The gate's decision on a manual order: the newest decision about this symbol with subject `manual` at or after
 * the time the command was accepted for, ignoring decisions that existed before the order was sent (`seen`).
 */
export function matchDecision(
  decisions: readonly RiskDecision[] | undefined,
  symbol: number | null | undefined,
  after: Ts | null,
  seen: ReadonlySet<number> = new Set(),
): RiskDecision | null {
  if (!decisions || symbol === null || symbol === undefined) return null;
  const t = after ? (parseTs(after) ?? 0) : 0;
  const xs = decisions.filter(
    (d) =>
      d.subject.type === 'manual' && d.subject.symbol === symbol && !seen.has(d.id) && (parseTs(d.as_of) ?? 0) >= t,
  );
  return xs.sort((a, b) => b.as_of.localeCompare(a.as_of) || b.id - a.id)[0] ?? null;
}
