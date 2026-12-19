/**
 * A small deterministic market for fixtures: a seeded random walk of minute bars for every symbol (with a market
 * factor, per-symbol day drift and a U-shaped volume profile), and the derived features, screener rows, regime and
 * inference that the console reads. Not the real market model (docs/05) — just internally consistent data.
 */
import { etInstant, etParts, toTs } from '../src/lib/time.ts';
import type {
  Bar,
  DailyFeatures,
  FeatureSet,
  InferenceResult,
  IntradayFeatures,
  IntradayPatternKind,
  MarketRegime,
  MultidayPatternKind,
  PatternHypothesis,
  RejectCode,
  ScreenerRow,
  ScreenerSnapshot,
  Tag,
  Timeframe,
  TradingDay,
} from '../src/lib/types.ts';
import { evidence, prob } from './builders.ts';
import { Rng } from './rng.ts';
import { buildUniverse, type SymbolSpec } from './universe.ts';

const MIN = 60_000;
const DAY_MINUTES = 390;

export interface SymState {
  spec: SymbolSpec;
  /** Today's minute bars from 08:00 ET, oldest first. */
  bars: Bar[];
  daily: Bar[];
  last: number;
  prevClose: number;
  drift: number;
  rvolFactor: number;
}

/** Weekdays after `day` (no holiday table in fixtures). */
export function nextWeekday(day: TradingDay): TradingDay {
  const d = new Date(`${day}T12:00:00Z`);
  do d.setUTCDate(d.getUTCDate() + 1);
  while (d.getUTCDay() === 0 || d.getUTCDay() === 6);
  return d.toISOString().slice(0, 10);
}
function prevWeekday(day: TradingDay): TradingDay {
  const d = new Date(`${day}T12:00:00Z`);
  do d.setUTCDate(d.getUTCDate() - 1);
  while (d.getUTCDay() === 0 || d.getUTCDay() === 6);
  return d.toISOString().slice(0, 10);
}

const roundTick = (px: number, tick: number) => Math.max(tick, Math.round(px / tick) * tick);
const volumeShape = (m: number) => 0.6 + 1.8 * Math.exp(-m / 25) + 0.9 * Math.exp(-(DAY_MINUTES - m) / 30);

export class Market {
  readonly syms: SymState[];
  day: TradingDay;
  /** Close time of the last completed minute (epoch ms). */
  now: number;
  private rng: Rng;
  private factorDrift = 0;
  regimeProbs: [number, number, number, number] = [0.55, 0.3, 0.1, 0.05];

  constructor(
    readonly seed: number,
    startDay: TradingDay,
  ) {
    this.rng = new Rng(seed).fork(7);
    this.day = startDay;
    const specs = buildUniverse(seed);
    this.syms = specs.map((spec) => this.history(spec));
    this.now = etInstant(startDay, 8, 0);
    this.openDay();
  }

  private history(spec: SymbolSpec): SymState {
    const r = this.rng.fork(spec.info.id + 100);
    const days: TradingDay[] = [];
    let d = this.day;
    for (let i = 0; i < 80; i++) {
      d = prevWeekday(d);
      days.unshift(d);
    }
    const sd = spec.vol / Math.sqrt(252);
    let px = spec.price0 * Math.exp(-sd * 2 * r.normal());
    const daily: Bar[] = days.map((day) => {
      const o = px * Math.exp(0.2 * sd * r.normal());
      const c = o * Math.exp(sd * r.normal());
      const h = Math.max(o, c) * (1 + Math.abs(sd * 0.6 * r.normal()));
      const l = Math.min(o, c) * (1 - Math.abs(sd * 0.6 * r.normal()));
      const t = spec.info.tick;
      px = c;
      const bar: Bar = {
        ts: toTs(etInstant(day, 9, 30)),
        o: roundTick(o, t),
        h: roundTick(h, t),
        l: roundTick(l, t),
        c: roundTick(c, t),
        v: Math.round(spec.adv * Math.exp(0.35 * r.normal())),
        vwap: roundTick((o + h + l + c) / 4, t),
        n: 1000,
        session: 'regular',
      };
      bar.h = Math.max(bar.h, bar.o, bar.c);
      bar.l = Math.min(bar.l, bar.o, bar.c);
      bar.vwap = Math.min(bar.h, Math.max(bar.l, bar.vwap));
      return bar;
    });
    const prevClose = daily[daily.length - 1]!.c;
    return { spec, bars: [], daily, last: prevClose, prevClose, drift: 0, rvolFactor: 1 };
  }

  /** Resets per-day state at 08:00 ET of `this.day`. */
  private openDay(): void {
    const r = this.rng.fork(Number(this.day.replace(/-/g, '')));
    this.factorDrift = 0.004 * r.normal();
    for (const s of this.syms) {
      const inPlay = !s.spec.info.is_benchmark && r.next() < 0.2;
      s.drift = (inPlay ? 2.5 : 0.6) * (s.spec.vol / Math.sqrt(252)) * r.normal();
      s.rvolFactor = inPlay ? r.range(2, 5) : r.range(0.6, 1.4);
      const gap = (inPlay ? 0.03 : 0.004) * r.normal();
      s.last = roundTick(s.prevClose * Math.exp(gap * 0.4), s.spec.info.tick);
      s.bars = [];
    }
  }

  get openMs(): number {
    return etInstant(this.day, 9, 30);
  }
  get closeMs(): number {
    return etInstant(this.day, 16, 0);
  }
  /** Minutes since the regular open (may be negative), at the clock. */
  get minuteOfSession(): number {
    return Math.round((this.now - this.openMs) / MIN);
  }

  /** Completes the minute that started at `now` for every symbol and advances the clock. */
  step(): void {
    const open = this.now;
    const m = Math.round((open - this.openMs) / MIN);
    const regular = m >= 0 && m < DAY_MINUTES;
    const pre = m < 0;
    if (m === 0) for (const s of this.syms) this.gapAtOpen(s);
    const mkt =
      (this.factorDrift / DAY_MINUTES) * (regular ? 1 : 0) + (0.16 / Math.sqrt(252 * DAY_MINUTES)) * this.rng.normal();
    for (const s of this.syms) {
      const sp = s.spec;
      const sdMin = sp.vol / Math.sqrt(252 * DAY_MINUTES);
      const scale = pre ? 0.35 : regular ? 1 : 0.3;
      const ret = sp.info.is_benchmark
        ? mkt
        : sp.beta * mkt + (s.drift / DAY_MINUTES) * (regular ? 1 : 0) + sdMin * scale * this.rng.normal();
      const o = s.last;
      const c = roundTick(o * Math.exp(ret), sp.info.tick);
      const wig = Math.abs(sdMin * scale * this.rng.normal()) * o;
      const h = roundTick(Math.max(o, c) + wig, sp.info.tick);
      const l = roundTick(Math.max(sp.info.tick, Math.min(o, c) - wig * this.rng.next()), sp.info.tick);
      const base = (sp.adv / DAY_MINUTES) * (regular ? volumeShape(m) : 0.06) * s.rvolFactor;
      const v = Math.max(0, Math.round(base * Math.exp(0.4 * this.rng.normal())));
      s.bars.push({
        ts: toTs(open),
        o,
        h: Math.max(h, o, c),
        l: Math.min(l, o, c),
        c,
        v,
        vwap: Math.min(Math.max(h, o, c), Math.max(Math.min(l, o, c), roundTick((o + c + h + l) / 4, sp.info.tick))),
        n: v > 0 ? Math.max(1, Math.round(v / 120)) : 0,
        session: pre ? 'pre' : regular ? 'regular' : 'post',
      });
      s.last = c;
    }
    this.now = open + MIN;
    if (m % 5 === 0) this.updateRegime();
  }

  private gapAtOpen(s: SymState): void {
    if (s.spec.info.is_benchmark) return;
    const r = this.rng.fork(s.spec.info.id * 31 + Number(this.day.slice(-2)));
    const g = s.rvolFactor > 2 ? 0.04 * r.normal() : 0.005 * r.normal();
    s.last = roundTick(s.last * Math.exp(g), s.spec.info.tick);
  }

  private updateRegime(): void {
    const ret = this.retOpen(0) ?? 0;
    const target: [number, number, number, number] =
      ret > 0.003 ? [0.7, 0.2, 0.07, 0.03] : ret < -0.006 ? [0.15, 0.25, 0.45, 0.15] : [0.35, 0.45, 0.15, 0.05];
    this.regimeProbs = this.regimeProbs.map((p, i) => 0.8 * p + 0.2 * target[i]!) as typeof target;
    const sum = this.regimeProbs.reduce((a, b) => a + b, 0);
    this.regimeProbs = this.regimeProbs.map((p) => p / sum) as typeof target;
  }

  /** Rolls to the next weekday's 08:00 ET, folding today's regular bars into a daily bar. */
  nextDay(): void {
    for (const s of this.syms) {
      const reg = s.bars.filter((b) => b.session === 'regular');
      if (reg.length > 0) {
        const vol = reg.reduce((a, b) => a + b.v, 0);
        s.daily.push({
          ts: toTs(this.openMs),
          o: reg[0]!.o,
          h: Math.max(...reg.map((b) => b.h)),
          l: Math.min(...reg.map((b) => b.l)),
          c: reg[reg.length - 1]!.c,
          v: vol,
          vwap: vol > 0 ? reg.reduce((a, b) => a + b.vwap * b.v, 0) / vol : reg[0]!.o,
          n: reg.reduce((a, b) => a + b.n, 0),
          session: 'regular',
        });
        s.prevClose = reg[reg.length - 1]!.c;
      }
    }
    this.day = nextWeekday(this.day);
    this.now = etInstant(this.day, 8, 0);
    this.openDay();
  }

  // ─────────────────────────── reads ───────────────────────────

  bySymbolId(id: number): SymState | undefined {
    return this.syms[id];
  }
  byTicker(t: string): SymState | undefined {
    return this.syms.find((s) => s.spec.info.ticker === t);
  }

  /** Bars of a timeframe, oldest first, never beyond the clock. */
  bars(id: number, tf: Timeframe, limit = 500): Bar[] {
    const s = this.syms[id];
    if (!s) return [];
    if (tf === '1d') return s.daily.slice(-limit);
    const k = tf === '1m' ? 1 : tf === '5m' ? 5 : 15;
    if (k === 1) return s.bars.slice(-limit);
    const out: Bar[] = [];
    for (let i = 0; i + k <= s.bars.length; i += k) {
      const g = s.bars.slice(i, i + k);
      const v = g.reduce((a, b) => a + b.v, 0);
      out.push({
        ts: g[0]!.ts,
        o: g[0]!.o,
        h: Math.max(...g.map((b) => b.h)),
        l: Math.min(...g.map((b) => b.l)),
        c: g[g.length - 1]!.c,
        v,
        vwap: v > 0 ? g.reduce((a, b) => a + b.vwap * b.v, 0) / v : g[0]!.o,
        n: g.reduce((a, b) => a + b.n, 0),
        session: g[0]!.session,
      });
    }
    return out.slice(-limit);
  }

  private regular(s: SymState): Bar[] {
    return s.bars.filter((b) => b.session === 'regular');
  }
  private retOpen(id: number): number | null {
    const s = this.syms[id];
    const reg = s ? this.regular(s) : [];
    return reg.length ? Math.log(reg[reg.length - 1]!.c / reg[0]!.o) : null;
  }

  sigmaDay(s: SymState): number {
    return s.spec.vol / Math.sqrt(252);
  }

  features(id: number): FeatureSet | null {
    const s = this.syms[id];
    if (!s) return null;
    const reg = this.regular(s);
    const pre = s.bars.filter((b) => b.session === 'pre');
    const lastBar = s.bars[s.bars.length - 1];
    const last = lastBar?.c ?? s.last;
    const open = reg[0]?.o ?? null;
    const m = this.minuteOfSession;
    const hi = reg.length ? Math.max(...reg.map((b) => b.h)) : null;
    const lo = reg.length ? Math.min(...reg.map((b) => b.l)) : null;
    const cumV = reg.reduce((a, b) => a + b.v, 0);
    const vwap = cumV > 0 ? reg.reduce((a, b) => a + b.vwap * b.v, 0) / cumV : null;
    const b5 = this.bars(id, '5m').filter((b) => b.session === 'regular');
    const tr = b5.slice(-14).map((b) => b.h - b.l);
    const atr5 = tr.length >= 3 ? tr.reduce((a, b) => a + b, 0) / tr.length : null;
    const ema = (n: number) => {
      if (b5.length < n) return null;
      const k = 2 / (n + 1);
      return b5.reduce((e, b, i) => (i === 0 ? b.c : e + k * (b.c - e)), 0);
    };
    const e9 = ema(9);
    const e20 = ema(20);
    const orReady = reg.length >= 15;
    const orH = orReady ? Math.max(...reg.slice(0, 15).map((b) => b.h)) : null;
    const orL = orReady ? Math.min(...reg.slice(0, 15).map((b) => b.l)) : null;
    const last30 = reg.slice(-30);
    const h30 = last30.length >= 30 ? Math.max(...last30.map((b) => b.h)) : null;
    const l30 = last30.length >= 30 ? Math.min(...last30.map((b) => b.l)) : null;
    const path = last30.reduce((a, b, i) => (i === 0 ? 0 : a + Math.abs(b.c - last30[i - 1]!.c)), 0);
    const eff = last30.length >= 30 && path > 0 ? Math.abs(last30[last30.length - 1]!.c - last30[0]!.c) / path : null;
    const rets = reg.slice(1).map((b, i) => Math.log(b.c / reg[i]!.c));
    const rv =
      rets.length >= 10 ? Math.sqrt((rets.reduce((a, r) => a + r * r, 0) / rets.length) * 252 * DAY_MINUTES) : null;
    const expected = (s.spec.adv / DAY_MINUTES) * reg.reduce((a, _, i) => a + volumeShape(i), 0);
    const rvol = reg.length >= 5 && expected > 0 ? cumV / expected : null;
    const retN = (n: number) => (reg.length > n ? Math.log(last / reg[reg.length - 1 - n]!.c) : null);
    const gains = b5.slice(-15).map((b, i, a) => (i === 0 ? 0 : b.c - a[i - 1]!.c));
    const up = gains.filter((g) => g > 0).reduce((a, b) => a + b, 0);
    const dn = -gains.filter((g) => g < 0).reduce((a, b) => a + b, 0);
    const rsi = b5.length >= 15 ? (dn === 0 ? 100 : 100 - 100 / (1 + up / dn)) : null;
    const above = vwap !== null && reg.length ? reg.filter((b) => b.c > vwap).length / reg.length : null;
    const intraday: IntradayFeatures = {
      last,
      session_open: open,
      prev_close: s.prevClose,
      gap_pct: open !== null ? open / s.prevClose - 1 : null,
      ret_open: open !== null ? Math.log(last / open) : null,
      ret_5m: retN(5),
      ret_15m: retN(15),
      ret_30m: retN(30),
      day_high: hi,
      day_low: lo,
      range_pos: hi !== null && lo !== null && hi > lo ? (last - lo) / (hi - lo) : null,
      hod_age_min: hi !== null ? reg.length - 1 - reg.findLastIndex((b) => b.h === hi) : null,
      lod_age_min: lo !== null ? reg.length - 1 - reg.findLastIndex((b) => b.l === lo) : null,
      premkt_high: pre.length ? Math.max(...pre.map((b) => b.h)) : null,
      premkt_low: pre.length ? Math.min(...pre.map((b) => b.l)) : null,
      premkt_volume: pre.length ? pre.reduce((a, b) => a + b.v, 0) : null,
      or_high: orH,
      or_low: orL,
      or_break: orH !== null && orL !== null ? (last > orH ? 1 : last < orL ? -1 : 0) : null,
      vwap,
      vwap_dist_atr: vwap !== null && atr5 ? (last - vwap) / atr5 : null,
      vwap_slope: null,
      above_vwap_frac: above,
      vwap_cross_count: null,
      atr_5m: atr5,
      rv_intraday: rv,
      rv_pace: null,
      rvol_tod: rvol,
      dollar_volume: reg.length ? reg.reduce((a, b) => a + b.vwap * b.v, 0) : null,
      ema9_5m: e9,
      ema20_5m: e20,
      ema_trend: e9 !== null && e20 !== null && atr5 ? (e9 - e20) / atr5 : null,
      rsi_5m: rsi,
      adx_5m: null,
      macd_hist_5m: null,
      efficiency_30m: eff,
      higher_lows: null,
      lower_highs: null,
      last_pivot_high: null,
      last_pivot_low: null,
      pullback_depth: null,
      high_30m: h30,
      low_30m: l30,
      range_30m_atr: h30 !== null && l30 !== null && atr5 ? (h30 - l30) / atr5 : null,
      spread_bps: s.spec.spread_bps,
      minute_of_session: m >= 0 && m <= DAY_MINUTES ? m : null,
      frac_session: m >= 0 && m <= DAY_MINUTES ? m / DAY_MINUTES : null,
    };
    return {
      symbol: id,
      as_of: toTs(this.now),
      schema: 1,
      intraday,
      daily: this.daily(s),
      quality: {
        stale: false,
        bars_missing_today: 0,
        warm: true,
        halted: false,
        last_bar: lastBar?.ts ?? toTs(this.now),
      },
    };
  }

  private daily(s: SymState): DailyFeatures {
    const d = s.daily;
    const c = d.map((b) => b.c);
    const n = c.length;
    const lr = (k: number) => (n > k ? Math.log(c[n - 1]! / c[n - 1 - k]!) : null);
    const tr = d.slice(-14).map((b, i, a) => Math.max(b.h - b.l, i > 0 ? Math.abs(b.h - a[i - 1]!.c) : 0));
    const atr = tr.reduce((a, b) => a + b, 0) / Math.max(1, tr.length);
    const rets = c
      .slice(-21)
      .map((x, i, a) => (i === 0 ? 0 : Math.log(x / a[i - 1]!)))
      .slice(1);
    const hv = Math.sqrt((rets.reduce((a, r) => a + r * r, 0) / Math.max(1, rets.length)) * 252);
    const sma = (k: number) => (n >= k ? c.slice(-k).reduce((a, b) => a + b, 0) / k : null);
    const hi20 = Math.max(...d.slice(-20).map((b) => b.h));
    const lo20 = Math.min(...d.slice(-20).map((b) => b.l));
    const adv20 = d.slice(-20).reduce((a, b) => a + b.v, 0) / 20;
    let upS = 0;
    let dnS = 0;
    for (let i = n - 1; i > 0 && c[i]! > c[i - 1]!; i--) upS++;
    for (let i = n - 1; i > 0 && c[i]! < c[i - 1]!; i--) dnS++;
    return {
      close: c[n - 1] ?? null,
      prev_close: c[n - 2] ?? null,
      ret_1d: lr(1),
      ret_5d: lr(5),
      ret_20d: lr(20),
      atr14: atr,
      atr_pct: c[n - 1] ? atr / c[n - 1]! : null,
      hv20_cc: hv,
      hv20_yz: null,
      ewma_vol: hv * 0.97,
      rv_d1: rets.length ? rets[rets.length - 1]! ** 2 : null,
      rv_w: null,
      rv_m: null,
      sma20: sma(20),
      sma50: sma(50),
      ema20: sma(20),
      sma20_slope: null,
      adx14: null,
      rsi14: null,
      bb_pctb: null,
      bb_width: null,
      bb_width_pctile: null,
      squeeze_on: s.spec.info.id % 9 === 4,
      squeeze_days: s.spec.info.id % 9 === 4 ? 3 : 0,
      donchian_high20: hi20,
      donchian_low20: lo20,
      dist_high20: c[n - 1] ? c[n - 1]! / hi20 - 1 : null,
      nr7: s.spec.info.id % 11 === 5,
      range10_pct: null,
      up_streak: upS,
      down_streak: dnS,
      adv20,
      dollar_adv20: adv20 * (c[n - 1] ?? 0),
      rs20: null,
      beta60: s.spec.beta,
      ret_z: null,
      float_rotation_5d: d.slice(-5).reduce((a, b) => a + b.v, 0) / Math.max(1, s.spec.info.float_shares) || null,
      sessions: n,
    };
  }

  regime(): MarketRegime {
    const states = ['bull', 'chop', 'bear', 'stress'] as const;
    const i = this.regimeProbs.indexOf(Math.max(...this.regimeProbs));
    return { as_of: toTs(this.now), probs: this.regimeProbs, state: states[i]!, model_version: 1, warm: true };
  }

  inference(id: number): InferenceResult | null {
    const f = this.features(id);
    const s = this.syms[id];
    if (!f || !s) return null;
    const sd = this.sigmaDay(s);
    const z = (f.intraday.ret_open ?? 0) / sd;
    const rp = f.intraday.range_pos ?? 0.5;
    const eff = f.intraday.efficiency_30m ?? 0.3;
    const gap = (f.intraday.gap_pct ?? 0) / sd;
    const intradayScores: [IntradayPatternKind, number][] = [
      ['spike_fade', Math.max(0, gap) * (1 - rp) * 1.5],
      ['trend_up', 1.4 * z + 1.5 * eff],
      ['plunge_recover', Math.max(0, -gap) * rp * 1.5],
      ['trend_down', -1.4 * z + 1.5 * eff],
      ['range', 1.2 - Math.abs(z) - eff],
    ];
    const status = (['uncalibrated', 'shrunk', 'calibrated'] as const)[id % 3]!;
    const n = status === 'calibrated' ? 212 : status === 'shrunk' ? 64 : 8;
    const hyps = (scores: [IntradayPatternKind | MultidayPatternKind, number][]): PatternHypothesis[] => {
      const ex = scores.map(([, v]) => Math.exp(v));
      const sum = ex.reduce((a, b) => a + b, 0);
      return scores.map(([kind, v], i) => ({
        kind,
        prob: prob(ex[i]! / sum, status, n, status === 'calibrated' ? 0.06 : 0.12),
        evidence: [
          evidence('intraday.ret_open', f.intraday.ret_open, Math.tanh(z / 2), 0.4),
          evidence('intraday.efficiency_30m', f.intraday.efficiency_30m, eff, 0.3),
          evidence('intraday.range_pos', f.intraday.range_pos, rp, 0.2),
          evidence('template.llr', null, null, 0.1, `score ${v.toFixed(2)}`),
        ],
      }));
    };
    const r20 = (f.daily.ret_20d ?? 0) / (sd * Math.sqrt(20));
    const multi: [MultidayPatternKind, number][] = [
      ['rally', r20],
      ['selloff', -r20],
      ['blow_off', s.rvolFactor > 3 ? 1 : -1],
      ['bottom', -0.5],
      ['consolidation', 0.5 - Math.abs(r20)],
      ['neutral', 0.3],
    ];
    return {
      symbol: id,
      as_of: toTs(this.now),
      regime: this.regime(),
      intraday: hyps(intradayScores),
      multiday: hyps(multi),
      vol: {
        sigma_day: sd,
        sigma_rem: sd * Math.sqrt(Math.max(0, 1 - (f.intraday.frac_session ?? 0))),
        sigma_min: sd / Math.sqrt(DAY_MINUTES),
        ewma: s.spec.vol * 0.98,
        har: s.spec.vol * 1.02,
        method: 'blend',
      },
      abstain: null,
      model_version: 1,
    };
  }

  /** The latest scan, eligible candidates ranked first then rejected ones; `holding` adds plan/position marks. */
  screener(holding: { plans: Set<number>; positions: Set<number> }): ScreenerSnapshot {
    const rows: ScreenerRow[] = [];
    for (const s of this.syms) {
      const id = s.spec.info.id;
      const f = this.features(id);
      const inf = this.inference(id);
      if (!f || !inf) continue;
      const it = f.intraday;
      const dl = f.daily;
      const sd = this.sigmaDay(s);
      const rej: RejectCode[] = [];
      if (s.spec.info.is_benchmark) rej.push('benchmark');
      if ((it.last ?? 0) < 5) rej.push('price_below_min');
      if ((dl.dollar_adv20 ?? 0) < 5e6) rej.push('dollar_volume_low');
      if ((dl.atr_pct ?? 0) < 0.012) rej.push('atr_pct_low');
      if ((dl.atr_pct ?? 0) > 0.15) rej.push('atr_pct_high');
      if ((it.spread_bps ?? 0) > 25) rej.push('spread_wide');
      const ramp = (x: number | null, lo: number, hi: number) =>
        x === null ? null : Math.min(1, Math.max(0, (x - lo) / (hi - lo)));
      const move = it.ret_open !== null ? Math.abs(it.ret_open) / sd : null;
      const comps = [
        evidence('intraday.rvol_tod', it.rvol_tod, ramp(it.rvol_tod, 1, 4), 0.25),
        evidence('movement.ret_open_sigma', move, ramp(move, 0.5, 2.5), 0.2),
        evidence('daily.atr_pct', dl.atr_pct, ramp(dl.atr_pct, 0.015, 0.06), 0.15),
        evidence(
          'daily.log10_dollar_adv20',
          dl.dollar_adv20 ? Math.log10(dl.dollar_adv20) : null,
          ramp(dl.dollar_adv20 ? Math.log10(dl.dollar_adv20) : null, 6.7, 8.5),
          0.15,
        ),
        evidence(
          'gap.sigma',
          it.gap_pct !== null ? Math.abs(it.gap_pct) / sd : null,
          ramp(it.gap_pct !== null ? Math.abs(it.gap_pct) / sd : null, 0.5, 3),
          0.1,
        ),
        evidence('intraday.efficiency_30m', it.efficiency_30m, ramp(it.efficiency_30m, 0.2, 0.7), 0.1),
        evidence('catalyst', id % 13 === 3 ? 1 : 0, id % 13 === 3 ? 1 : 0, 0.05),
      ];
      const present = comps.filter((c) => !c.missing);
      const wsum = present.reduce((a, c) => a + c.weight, 0);
      const score = wsum > 0 ? (100 * present.reduce((a, c) => a + c.weight * (c.norm ?? 0), 0)) / wsum : 0;
      const tags: Tag[] = [];
      if (it.gap_pct !== null && it.gap_pct >= 1.5 * sd) tags.push('gap_up');
      if (it.gap_pct !== null && it.gap_pct <= -1.5 * sd) tags.push('gap_down');
      if ((it.rvol_tod ?? 0) >= 2) tags.push('high_rvol');
      if (dl.squeeze_on) tags.push('squeeze');
      if ((it.efficiency_30m ?? 0) >= 0.5 && Math.abs(it.ret_open ?? 0) >= sd) tags.push('trend_day');
      if ((dl.dist_high20 ?? -1) >= -0.02) tags.push('near_high');
      if (id % 13 === 3) tags.push('catalyst');
      if ((it.spread_bps ?? 0) > 12.5) tags.push('illiquid');
      const pump = s.spec.info.archetype === 'nano_cap' ? 48 + (id % 5) * 6 : null;
      if (pump !== null && pump >= 40) tags.push('pump_risk');
      if (pump !== null && pump >= 60) rej.push('pump_risk');
      const top = [...inf.intraday].sort((a, b) => b.prob.p - a.prob.p)[0];
      const closes = s.bars
        .filter((b) => b.session === 'regular')
        .slice(-40)
        .map((b) => b.c);
      rows.push({
        symbol: id,
        as_of: toTs(this.now),
        eligible: rej.length === 0,
        rejections: rej,
        score: Math.round(score * 10) / 10,
        rank: null,
        tags,
        components: comps,
        pump_risk:
          pump === null
            ? null
            : {
                score: pump,
                confidence: 0.6,
                evidence: [evidence('daily.float_rotation_5d', dl.float_rotation_5d, 0.7, 0.4)],
              },
        ticker: s.spec.info.ticker,
        last: it.last,
        change_pct: it.last !== null ? it.last / s.prevClose - 1 : null,
        gap_pct: it.gap_pct,
        rvol: it.rvol_tod,
        atr_pct: dl.atr_pct,
        dollar_volume: it.dollar_volume,
        spread_bps: it.spread_bps,
        top_pattern: top?.kind ?? null,
        top_pattern_p: top?.prob.p ?? null,
        has_plan: holding.plans.has(id),
        has_position: holding.positions.has(id),
        spark: closes,
      });
    }
    const eligible = rows.filter((r) => r.eligible).sort((a, b) => b.score - a.score || a.symbol - b.symbol);
    eligible.forEach((r, i) => {
      r.rank = i + 1;
    });
    const rejected = rows.filter((r) => !r.eligible);
    return { as_of: toTs(this.now), candidates: [...eligible, ...rejected] };
  }

  /** New York wall minute of the clock (for buckets). */
  wallMinute(): number {
    const p = etParts(this.now);
    return p.hour * 60 + p.minute;
  }
}
