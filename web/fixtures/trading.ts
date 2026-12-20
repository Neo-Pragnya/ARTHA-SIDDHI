/**
 * The fixture's paper account: scripted plans moving through their statuses with allocations, risk decisions,
 * orders, fills, a cash ledger, positions and closed trades — all consistent with the fixture market's prices.
 * Deterministic: what happens to a plan depends only on its id and the market path.
 */
import { toTs } from '../src/lib/time.ts';
import type {
  AbstainCode,
  Abstention,
  AllocationDecision,
  BucketId,
  BucketState,
  CashState,
  FillItem,
  KillState,
  LedgerEntry,
  LedgerKind,
  OrderItem,
  OrderKind,
  OrderRole,
  PlanItem,
  PlanResolution,
  PlanStatus,
  PortfolioSnapshot,
  PositionItem,
  RiskDecision,
  SettlementDue,
  Trade,
  TradeItem,
} from '../src/lib/types.ts';
import { BUCKETS, evidence, PLAYBOOKS, POLICY_DEFAULTS, prob, riskChecks } from './builders.ts';
import { type Market, nextWeekday } from './market.ts';

const cents = (x: number) => Math.round(x * 100) / 100;

export interface Changes {
  plans: Set<number>;
  orders: Set<number>;
  decisions: Set<number>;
  trades: Set<number>;
  fills: boolean;
}
export const noChanges = (): Changes => ({
  plans: new Set(),
  orders: new Set(),
  decisions: new Set(),
  trades: new Set(),
  fills: false,
});

export class Account {
  plans: PlanItem[] = [];
  allocations = new Map<number, AllocationDecision>();
  decisions: RiskDecision[] = [];
  orders: OrderItem[] = [];
  fills: FillItem[] = [];
  trades: TradeItem[] = [];
  ledger: LedgerEntry[] = [];
  abstentions: Abstention[] = [];
  /** Shadow resolutions by plan id (the fixture resolves shadow plans 30 minutes after they are made). */
  resolutions = new Map<number, PlanResolution>();
  positions = new Map<number, PositionItem>();
  cash: CashState = { settled: 0, unsettled: 0, reserved: 0 };
  kill: KillState = { type: 'armed' };
  equityAtOpen = 100_000;
  peak = 100_000;
  realizedDay = 0;
  changes: Changes = noChanges();
  private planBorn = new Map<number, number>();
  /** Notional bought per bucket this session: never decreases until the next session (docs/09 §3). */
  private usedDay = new Map<BucketId, number>();
  // Shadow plans number from 901 so the real plans keep the ids the scenarios refer to (the engine uses one sequence).
  private ids = { plan: 0, shadow: 900, decision: 0, intent: 0, order: 0, fill: 0, trade: 0, oco: 0 };

  constructor(
    private readonly m: Market,
    readonly runId: string,
  ) {
    this.post('deposit', null, { settled: 100_000 });
  }

  private post(
    kind: LedgerKind,
    symbol: number | null,
    d: Partial<Record<'settled' | 'unsettled' | 'reserved', number>>,
    refs: { fill?: number; order?: number; settles?: string } = {},
  ): void {
    const ds = cents(d.settled ?? 0);
    const du = cents(d.unsettled ?? 0);
    const dr = cents(d.reserved ?? 0);
    this.cash = {
      settled: cents(this.cash.settled + ds),
      unsettled: cents(this.cash.unsettled + du),
      reserved: cents(this.cash.reserved + dr),
    };
    this.ledger.push({
      seq: this.ledger.length + 1,
      ts: toTs(this.m.now),
      kind,
      symbol,
      fill: refs.fill ?? null,
      order: refs.order ?? null,
      d_settled: ds,
      d_unsettled: du,
      d_reserved: dr,
      after: { ...this.cash },
      settles_on: refs.settles ?? null,
    });
  }

  /** The ticker of a symbol id (every item the API lists carries it). */
  ticker(symbol: number): string {
    return this.m.bySymbolId(symbol)?.spec.info.ticker ?? `#${symbol}`;
  }

  private last(symbol: number): number {
    return this.m.bySymbolId(symbol)?.last ?? 0;
  }

  private setStatus(p: PlanItem, s: PlanStatus): void {
    p.status = s;
    this.changes.plans.add(p.id);
  }

  // ─────────────────────────── scan → plans ───────────────────────────

  /** Called on each scan: proposes plans for the top eligible candidates and records one abstention. */
  onScan(
    snapshot: { candidates: { symbol: number; eligible: boolean; score: number }[] },
    bucket: BucketId | null,
  ): void {
    if (!bucket || this.kill.type === 'engaged') return;
    const win = BUCKETS.find((b) => b.id === bucket);
    const playbooks = PLAYBOOKS[bucket];
    if (!win?.enabled || !win.entries || playbooks.length === 0) return;
    const active = this.plans.filter((p) => ['proposed', 'sized', 'approved', 'working', 'open'].includes(p.status));
    const busy = new Set(active.map((p) => p.symbol));
    const picks = snapshot.candidates.filter((c) => c.eligible && !busy.has(c.symbol)).slice(0, 3);
    picks.forEach((c, i) => {
      const strategy = { id: playbooks[(c.symbol + i) % playbooks.length]!, version: 1 };
      if (i === 2 || active.length + i >= 6) {
        const code = c.symbol % 2 ? 'no_setup' : 'negative_edge';
        // Like the engine, a well-formed setup that failed the edge rule is kept as a shadow plan, linked here.
        const plan = code === 'negative_edge' ? this.propose(c.symbol, bucket, strategy, 'negative_edge') : null;
        this.abstentions.push({
          symbol: c.symbol,
          as_of: toTs(this.m.now),
          strategy,
          code,
          detail: [evidence('outcome.exp_r_net_lo', -0.04, 0.2, 1)],
          plan,
        });
        return;
      }
      this.propose(c.symbol, bucket, strategy);
    });
  }

  private propose(
    symbol: number,
    bucket: BucketId,
    strategy: { id: string; version: number },
    shadowReason: AbstainCode | null = null,
  ): number | null {
    const s = this.m.bySymbolId(symbol);
    const f = this.m.features(symbol);
    if (!s || !f) return null;
    const id = shadowReason ? ++this.ids.shadow : ++this.ids.plan;
    const ref = s.last;
    const tick = s.spec.info.tick;
    const atr = f.intraday.atr_5m ?? ref * 0.004;
    const entryPx = cents(ref + tick);
    const stop = cents(entryPx - Math.max(3 * tick, 1.2 * atr));
    const r = cents(entryPx - stop);
    const target = cents(entryPx + 2 * r);
    const status = (['uncalibrated', 'shrunk', 'calibrated'] as const)[id % 3]!;
    const pT = 0.38 + (id % 5) * 0.04;
    const plan: PlanItem = {
      id,
      symbol,
      ticker: s.spec.info.ticker,
      qty: null,
      binding: null,
      shadow_reason: shadowReason,
      created: toTs(this.m.now),
      strategy,
      bucket,
      side: 'long',
      thesis:
        strategy.id === 'plunge_reclaim_long'
          ? 'plunge_recover'
          : strategy.id.startsWith('range')
            ? 'range'
            : 'trend_up',
      entry:
        strategy.id === 'orb_long'
          ? { type: 'stop_limit', trigger: entryPx, limit: cents(entryPx + 0.1 * atr) }
          : { type: 'limit', px: entryPx },
      ref_px: ref,
      stop_px: stop,
      targets: [{ px: target, frac: 1 }],
      expiry: toTs(this.m.now + 20 * 60_000),
      time_stop: toTs(this.m.now + 120 * 60_000),
      r_per_share: r,
      est_cost_per_share: cents(ref * (s.spec.spread_bps / 1e4)),
      outcome: {
        horizon_min: 120,
        p_target: prob(pT, status, status === 'calibrated' ? 212 : status === 'shrunk' ? 64 : 9),
        p_stop: 1 - pT - 0.15,
        p_timeout: 0.15,
        exp_r_gross: pT * 2 - (1 - pT - 0.15),
        exp_r_net: pT * 2 - (1 - pT - 0.15) - 0.05,
        exp_r_net_lo: pT * 2 - (1 - pT - 0.15) - 0.15,
        r2_net_lo: 2 - 0.15,
        r_quantiles: [-1, -1, 0.2, 2, 2],
        mae_r_q50: 0.45,
        mae_r_q95: 1,
        method: 'monte_carlo',
        n_paths: 4096,
        drift_used: 0.1,
        sigma_used: this.m.sigmaDay(s),
        p_entry: null,
      },
      invalidation: ['close_below_vwap_2bars'],
      evidence: [
        evidence('intraday.rvol_tod', f.intraday.rvol_tod, Math.min(1, (f.intraday.rvol_tod ?? 0) / 4), 0.3),
        evidence(
          'intraday.vwap_dist_atr',
          f.intraday.vwap_dist_atr,
          f.intraday.vwap_dist_atr !== null ? Math.tanh(f.intraday.vwap_dist_atr) : null,
          0.2,
        ),
        evidence('daytype.p_trend_up', pT, pT, 0.4),
        evidence('intraday.adx_5m', null, null, 0.1, 'not computed in fixtures'),
      ],
      status: shadowReason ? 'shadow' : 'proposed',
    };
    this.plans.push(plan);
    this.planBorn.set(id, this.m.now);
    this.changes.plans.add(id);
    return id;
  }

  /** Resolves a shadow plan 30 minutes after it was made: target, stop, timeout or not entered, by its id. */
  private resolveShadow(p: PlanItem, age: number): void {
    if (p.status !== 'shadow' || this.resolutions.has(p.id) || age < 30) return;
    const outcome = (['target', 'stop', 'timeout', 'not_entered'] as const)[p.id % 4]!;
    const r = outcome === 'target' ? 2 : outcome === 'stop' ? -1 : outcome === 'timeout' ? 0.31 : 0;
    const born = this.planBorn.get(p.id) ?? this.m.now;
    this.resolutions.set(p.id, {
      plan: p.id,
      resolved: toTs(this.m.now),
      outcome,
      r,
      mae_r: outcome === 'stop' ? 1 : 0.35,
      mfe_r: outcome === 'target' ? 2.1 : 0.6,
      entered: outcome === 'not_entered' ? null : toTs(born + 2 * 60_000),
    });
    this.changes.plans.add(p.id);
  }

  // ─────────────────────────── minute processing ───────────────────────────

  /** Advances every live plan by one minute (call after the market step). */
  onMinute(): void {
    const minute = this.m.minuteOfSession;
    for (const p of this.plans) {
      const age = Math.round((this.m.now - (this.planBorn.get(p.id) ?? this.m.now)) / 60_000);
      if (p.status === 'shadow') this.resolveShadow(p, age);
      else if (p.status === 'proposed' && age >= 1) this.size(p);
      else if (p.status === 'approved') this.work(p);
      else if (p.status === 'working') this.maybeFill(p, age);
      else if (p.status === 'open') this.manage(p, age);
    }
    if (minute >= 380 || this.kill.type === 'engaged') {
      for (const p of this.plans)
        if (p.status === 'open') this.exit(p, minute >= 380 ? 'session_end' : 'kill', this.last(p.symbol));
      for (const p of this.plans) if (p.status === 'working') this.expire(p);
    }
    for (const pos of this.positions.values()) {
      const last = this.last(pos.symbol);
      pos.last_px = last;
      pos.unrealized = cents((last - pos.avg_px) * pos.qty);
      pos.mfe_px = Math.max(pos.mfe_px, last);
      pos.mae_px = Math.min(pos.mae_px, last);
    }
    const eq = this.equity();
    if (eq > this.peak) this.peak = eq;
  }

  private size(p: PlanItem): void {
    const eq = this.equity();
    const s = this.m.bySymbolId(p.symbol)!;
    const entry = p.entry.type === 'limit' ? p.entry.px : p.entry.type === 'stop_limit' ? p.entry.trigger : s.last;
    const perShare = p.r_per_share + p.est_cost_per_share;
    const byRisk = Math.floor((eq * POLICY_DEFAULTS.risk_per_trade) / perShare);
    const byCash = Math.floor((this.cash.settled - this.cash.reserved) / (entry * 1.005));
    const byCap = Math.floor((eq * POLICY_DEFAULTS.max_position_frac) / entry);
    const byLiq = Math.floor(s.spec.adv * POLICY_DEFAULTS.max_adv_frac);
    const bucket = BUCKETS.find((b) => b.id === p.bucket)!;
    const byBucket = Math.floor(
      (this.equityAtOpen * (bucket.weight_num / bucket.weight_den) - this.bucketUsed(p.bucket)) / entry,
    );
    const all: [AllocationDecision['binding'], number][] = [
      ['risk', byRisk],
      ['cash', byCash],
      ['position_cap', byCap],
      ['liquidity', byLiq],
      ['bucket', byBucket],
    ];
    const [binding, q] = all.reduce((a, b) => (b[1] < a[1] ? b : a));
    const qty = Math.max(0, q);
    const alloc: AllocationDecision = {
      plan: p.id,
      as_of: toTs(this.m.now),
      rank: 1,
      utility: p.outcome.exp_r_net_lo,
      qty,
      notional: cents(qty * entry),
      risk: cents(qty * perShare),
      binding: qty === 0 ? 'zero' : binding,
      qty_by_risk: byRisk,
      qty_by_cash: byCash,
      qty_by_position_cap: byCap,
      qty_by_liquidity: byLiq,
      qty_by_bucket: byBucket,
      kelly_scale: 0.25,
    };
    this.allocations.set(p.id, alloc);
    p.qty = alloc.qty;
    p.binding = alloc.binding;
    this.setStatus(p, 'sized');
    const envelope = cents((this.equityAtOpen * bucket.weight_num) / bucket.weight_den);
    const overEnvelope = cents(this.bucketUsed(p.bucket) + qty * entry) > envelope;
    const fail: Parameters<typeof riskChecks>[1] = [
      ...(qty === 0
        ? (['zero_quantity'] as const)
        : p.id % 5 === 3
          ? ([p.id % 2 ? 'spread_wide' : 'max_open_positions'] as const)
          : []),
      ...(overEnvelope ? (['bucket_envelope'] as const) : []),
    ];
    const decision: RiskDecision = {
      id: ++this.ids.decision,
      subject: { type: 'plan', plan: p.id },
      as_of: toTs(this.m.now),
      approved: fail.length === 0,
      checks: riskChecks(
        {
          daily_loss_limit: Math.max(0, -(eq - this.equityAtOpen) / this.equityAtOpen),
          drawdown_limit: (this.peak - eq) / this.peak,
          stale_data: 12,
          price_below_min: entry,
          pump_risk: 10,
          zero_quantity: qty,
          invalid_stop: p.r_per_share,
          insufficient_cash: cents(qty * entry * 1.005),
          bucket_envelope: cents(this.bucketUsed(p.bucket) + qty * entry),
          // Like the engine's gate: exposure and risk checks in dollars, the liquidity cap in shares.
          position_cap: cents(qty * entry),
          symbol_concentration: cents(qty * entry),
          sector_cap: cents(qty * entry),
          gross_exposure: cents(this.gross() + qty * entry),
          max_open_positions: qty > 0 && p.id % 5 === 3 && p.id % 2 === 0 ? 8 : this.positions.size,
          open_risk: cents(this.openRisk() + qty * perShare),
          liquidity_cap: qty,
          spread_wide: qty > 0 && p.id % 5 === 3 && p.id % 2 ? 31.5 : s.spec.spread_bps,
          order_rate: 1,
        },
        fail,
        {
          insufficient_cash: cents(this.cash.settled - this.cash.reserved),
          bucket_envelope: envelope,
          invalid_stop: 3 * s.spec.info.tick,
          position_cap: cents(0.1 * this.equityAtOpen),
          symbol_concentration: cents(0.1 * eq),
          sector_cap: cents(0.3 * eq),
          gross_exposure: cents(0.7 * eq),
          open_risk: cents(0.02 * eq),
          liquidity_cap: Math.floor(0.005 * s.spec.adv),
        },
      ).map((c) => (c.code === 'zero_quantity' && qty === 0 ? { ...c, binding } : c)),
      policy_version: 1,
      client_ref: null,
    };
    this.decisions.push(decision);
    this.changes.decisions.add(decision.id);
    this.setStatus(p, decision.approved ? 'approved' : 'rejected');
  }

  private newOrder(
    p: PlanItem | null,
    symbol: number,
    side: 'buy' | 'sell',
    qty: number,
    kind: OrderKind,
    role: OrderRole,
    parent: number | null,
    oco: number | null,
    clientRef: string | null = null,
  ): OrderItem {
    const id = ++this.ids.order;
    const intent = ++this.ids.intent;
    const o: OrderItem = {
      id,
      ticker: this.ticker(symbol),
      intent: {
        id: intent,
        key: `${this.runId}:${p ? p.id : 'm'}:${role}:1`,
        plan: p?.id ?? null,
        decision: this.ids.decision,
        symbol,
        side,
        qty,
        kind,
        tif: 'day',
        role,
        parent,
        oco,
        env: 'paper',
        created: toTs(this.m.now),
        client_ref: clientRef,
      },
      status: 'new',
      filled_qty: 0,
      avg_px: 0,
      created: toTs(this.m.now),
      updated: toTs(this.m.now),
      reason: null,
    };
    this.orders.push(o);
    this.changes.orders.add(id);
    return o;
  }

  private setOrder(o: OrderItem, status: OrderItem['status'], reason: string | null = null): void {
    o.status = status;
    o.updated = toTs(this.m.now);
    o.reason = reason;
    this.changes.orders.add(o.id);
  }

  private planOrders(p: PlanItem) {
    return this.orders.filter((o) => o.intent.plan === p.id);
  }

  private work(p: PlanItem): void {
    const a = this.allocations.get(p.id)!;
    const kind: OrderKind =
      p.entry.type === 'stop_limit'
        ? { type: 'stop_limit', stop: p.entry.trigger, limit: p.entry.limit }
        : p.entry.type === 'limit'
          ? { type: 'limit', px: p.entry.px }
          : { type: 'market' };
    const o = this.newOrder(p, p.symbol, 'buy', a.qty, kind, 'entry', null, null);
    this.post('reserve', p.symbol, { reserved: a.notional }, { order: o.id });
    this.setStatus(p, 'working');
  }

  private expire(p: PlanItem): void {
    const entry = this.planOrders(p).find((o) => o.intent.role === 'entry');
    if (entry && entry.status === 'new') {
      this.setOrder(entry, 'expired', 'entry not filled before expiry');
      this.post('release', p.symbol, { reserved: -(this.allocations.get(p.id)?.notional ?? 0) }, { order: entry.id });
    }
    this.setStatus(p, 'expired');
  }

  private maybeFill(p: PlanItem, age: number): void {
    if (p.id % 7 === 6) {
      if (age >= 12) this.expire(p);
      return;
    }
    if (age < 3 + (p.id % 3)) return;
    const entry = this.planOrders(p).find((o) => o.intent.role === 'entry')!;
    const s = this.m.bySymbolId(p.symbol)!;
    const a = this.allocations.get(p.id)!;
    const refPx = s.last;
    const px = cents(refPx * (1 + s.spec.spread_bps / 2e4));
    const fill = this.fill(entry, px, refPx);
    this.post('release', p.symbol, { reserved: -a.notional }, { order: entry.id });
    this.post('buy', p.symbol, { settled: -cents(px * entry.intent.qty) }, { fill: fill.id, order: entry.id });
    this.usedDay.set(p.bucket, cents((this.usedDay.get(p.bucket) ?? 0) + px * entry.intent.qty));
    this.positions.set(p.symbol, {
      symbol: p.symbol,
      ticker: p.ticker,
      qty: entry.intent.qty,
      avg_px: px,
      cost: cents(px * entry.intent.qty),
      opened: toTs(this.m.now),
      plan: p.id,
      bucket: p.bucket,
      stop_px: p.stop_px,
      last_px: s.last,
      unrealized: 0,
      realized: 0,
      mfe_px: px,
      mae_px: px,
    });
    const oco = ++this.ids.oco;
    this.newOrder(
      p,
      p.symbol,
      'sell',
      entry.intent.qty,
      { type: 'stop', px: p.stop_px },
      'stop_loss',
      entry.intent.id,
      oco,
    );
    this.newOrder(
      p,
      p.symbol,
      'sell',
      entry.intent.qty,
      { type: 'limit', px: p.targets[0]!.px },
      'take_profit',
      entry.intent.id,
      oco,
    );
    this.setStatus(p, 'open');
  }

  private fill(o: OrderItem, px: number, refPx: number): FillItem {
    const qty = o.intent.qty;
    const notional = px * qty;
    const fees = o.intent.side === 'sell' ? cents(notional * 27.8e-6 + Math.min(8.3, qty * 0.000166)) : 0;
    const f: FillItem = {
      id: ++this.ids.fill,
      order: o.id,
      symbol: o.intent.symbol,
      ticker: o.ticker,
      side: o.intent.side,
      qty,
      px,
      fees,
      ts: toTs(this.m.now),
      ref_px: refPx,
      slippage_bps: Math.round(((o.intent.side === 'buy' ? px - refPx : refPx - px) / refPx) * 1e5) / 10,
    };
    this.fills.push(f);
    this.changes.fills = true;
    o.filled_qty = qty;
    o.avg_px = px;
    this.setOrder(o, 'filled');
    return f;
  }

  private manage(p: PlanItem, age: number): void {
    const last = this.last(p.symbol);
    if (last <= p.stop_px) this.exit(p, 'stop', p.stop_px);
    else if (last >= p.targets[0]!.px) this.exit(p, 'target', p.targets[0]!.px);
    else if (age >= 45 + (p.id % 4) * 10) this.exit(p, 'time_stop', last);
  }

  exit(p: PlanItem, reason: Trade['exit_reason'], refPx: number): void {
    const pos = this.positions.get(p.symbol);
    if (!pos) return;
    const s = this.m.bySymbolId(p.symbol)!;
    const children = this.planOrders(p).filter((o) => o.status === 'new');
    const role: OrderRole = reason === 'stop' ? 'stop_loss' : reason === 'target' ? 'take_profit' : 'exit';
    let exitOrder = children.find((o) => o.intent.role === role);
    if (!exitOrder) exitOrder = this.newOrder(p, p.symbol, 'sell', pos.qty, { type: 'market' }, 'exit', null, null);
    for (const o of children) if (o !== exitOrder) this.setOrder(o, 'cancelled', 'one-cancels-other');
    const px = cents(refPx * (1 - (reason === 'stop' ? 5e-4 : s.spec.spread_bps / 2e4)));
    const f = this.fill(exitOrder, px, refPx);
    const proceeds = cents(px * pos.qty);
    this.post(
      'sell',
      p.symbol,
      { unsettled: proceeds },
      { fill: f.id, order: exitOrder.id, settles: nextWeekday(this.m.day) },
    );
    if (f.fees > 0) this.post('fee', p.symbol, { settled: -f.fees }, { fill: f.id });
    const gross = cents((px - pos.avg_px) * pos.qty);
    const net = cents(gross - f.fees);
    const risk = pos.qty * (p.r_per_share + p.est_cost_per_share);
    const entryFill = this.fills.find((x) => x.order === this.planOrders(p).find((o) => o.intent.role === 'entry')?.id);
    const trade: TradeItem = {
      id: ++this.ids.trade,
      plan: p.id,
      symbol: p.symbol,
      ticker: this.ticker(p.symbol),
      strategy: p.strategy,
      bucket: p.bucket,
      thesis: p.thesis,
      regime: this.m.regime().state,
      entry_ts: pos.opened,
      exit_ts: toTs(this.m.now),
      qty: pos.qty,
      entry_px: pos.avg_px,
      exit_px: px,
      gross,
      fees: f.fees,
      net,
      r: risk > 0 ? Math.round((net / risk) * 100) / 100 : 0,
      mae_r: risk > 0 ? Math.round((((pos.avg_px - pos.mae_px) * pos.qty) / risk) * 100) / 100 : 0,
      mfe_r: risk > 0 ? Math.round((((pos.mfe_px - pos.avg_px) * pos.qty) / risk) * 100) / 100 : 0,
      slip_entry_bps: entryFill?.slippage_bps ?? 0,
      slip_exit_bps: f.slippage_bps,
      exit_reason: reason,
      p_target: p.outcome.p_target.p,
      hit_target: reason === 'target',
      hold_min: Math.round((this.m.now - Date.parse(pos.opened)) / 60_000),
    };
    this.trades.push(trade);
    this.changes.trades.add(trade.id);
    this.realizedDay = cents(this.realizedDay + net);
    this.positions.delete(p.symbol);
    this.setStatus(p, 'closed');
  }

  /** Session roll: unsettled proceeds settle, daily figures reset. */
  onNewDay(): void {
    if (this.cash.unsettled !== 0)
      this.post('settle', null, { settled: this.cash.unsettled, unsettled: -this.cash.unsettled });
    this.equityAtOpen = this.equity();
    this.realizedDay = 0;
    this.usedDay.clear();
  }

  // ─────────────────────────── reads ───────────────────────────

  gross(): number {
    let g = 0;
    for (const p of this.positions.values()) g += p.qty * this.last(p.symbol);
    return cents(g);
  }
  openRisk(): number {
    let r = 0;
    for (const p of this.positions.values()) r += p.qty * Math.max(0, p.avg_px - (p.stop_px ?? p.avg_px));
    return cents(r);
  }
  equity(): number {
    return cents(this.cash.settled + this.cash.unsettled + this.gross());
  }
  /** Notional bought in the bucket this session; exits do not refill the envelope (docs/08 §2 rule 3). */
  bucketUsed(b: BucketId): number {
    return this.usedDay.get(b) ?? 0;
  }

  snapshot(): PortfolioSnapshot {
    const equity = this.equity();
    const buckets: BucketState[] = BUCKETS.map((b) => {
      const reserved = this.plans
        .filter((p) => p.bucket === b.id && p.status === 'working')
        .reduce((a, p) => a + (this.allocations.get(p.id)?.notional ?? 0), 0);
      let openRisk = 0;
      for (const pos of this.positions.values())
        if (pos.bucket === b.id) openRisk += pos.qty * Math.max(0, pos.avg_px - (pos.stop_px ?? pos.avg_px));
      return {
        id: b.id,
        enabled: b.enabled,
        weight: b.weight_num / b.weight_den,
        envelope: cents(b.enabled ? (this.equityAtOpen * b.weight_num) / b.weight_den : 0),
        used: this.bucketUsed(b.id),
        reserved: cents(reserved),
        open_risk: cents(openRisk),
        realized_day: cents(this.trades.filter((t) => t.bucket === b.id).reduce((a, t) => a + t.net, 0)),
      };
    });
    let unreal = 0;
    for (const p of this.positions.values()) unreal += p.unrealized;
    return {
      as_of: toTs(this.m.now),
      cash: { ...this.cash },
      equity,
      gross_exposure: this.gross(),
      day_pnl: cents(equity - this.equityAtOpen),
      realized_day: this.realizedDay,
      unrealized: cents(unreal),
      peak_equity: this.peak,
      drawdown: this.peak > 0 ? Math.max(0, (this.peak - equity) / this.peak) : 0,
      open_positions: this.positions.size,
      open_risk: this.openRisk(),
      buckets,
      kill: this.kill,
      pending_settlements: this.pendingSettlements(),
    };
  }

  /** Sale proceeds not yet settled, summed by settlement day, ascending (from the ledger since the last settle). */
  pendingSettlements(): SettlementDue[] {
    let from = 0;
    this.ledger.forEach((e, i) => {
      if (e.kind === 'settle') from = i + 1;
    });
    const by = new Map<string, number>();
    for (const e of this.ledger.slice(from))
      if (e.kind === 'sell' && e.settles_on) by.set(e.settles_on, cents((by.get(e.settles_on) ?? 0) + e.d_unsettled));
    return [...by.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([settle_day, amount]) => ({ settle_day, amount }));
  }

  setKill(engage: boolean, reason: string): void {
    this.kill = engage ? { type: 'engaged', reason, at: toTs(this.m.now) } : { type: 'armed' };
  }

  drainChanges(): Changes {
    const c = this.changes;
    this.changes = noChanges();
    return c;
  }
}
