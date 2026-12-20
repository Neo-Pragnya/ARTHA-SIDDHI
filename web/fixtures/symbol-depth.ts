/**
 * Fixture data for the Symbol and Desk screens (WP-20) that the base fixtures do not produce: an RSI series for the
 * indicators endpoint and an intraday inference history (one snapshot per completed five-minute bar) for the
 * probability pane and the Truth tab. Deterministic: derived from the session's bars only.
 */
import { toTs } from '../src/lib/time.ts';
import type { Bar, InferenceResult, IntradayPatternKind, PatternHypothesis } from '../src/lib/types.ts';
import { evidence, prob } from './builders.ts';
import type { FixtureSession } from './session.ts';

/** Wilder RSI over closes; `null` until `n` changes have been seen. */
export function rsiSeries(bars: readonly Bar[], n = 14): (number | null)[] {
  const out: (number | null)[] = [];
  let gain = 0;
  let loss = 0;
  for (let i = 0; i < bars.length; i++) {
    if (i === 0) {
      out.push(null);
      continue;
    }
    const d = bars[i]!.c - bars[i - 1]!.c;
    const g = Math.max(0, d);
    const l = Math.max(0, -d);
    if (i <= n) {
      gain += g / n;
      loss += l / n;
    } else {
      gain = (gain * (n - 1) + g) / n;
      loss = (loss * (n - 1) + l) / n;
    }
    if (i < n) out.push(null);
    else out.push(loss === 0 ? 100 : 100 - 100 / (1 + gain / loss));
  }
  return out;
}

const KINDS: IntradayPatternKind[] = ['spike_fade', 'trend_up', 'plunge_recover', 'trend_down', 'range'];

/**
 * One inference snapshot per completed regular five-minute bar of the current day, ending with the current
 * inference. The day-type scores follow the same simple formula as `Market.inference`, evaluated on the path so far.
 */
export function inferenceHistory(s: FixtureSession, id: number): InferenceResult[] {
  const now = s.market.inference(id);
  const sym = s.market.bySymbolId(id);
  if (!now || !sym) return [];
  const sd = s.market.sigmaDay(sym);
  const bars = s.market.bars(id, '5m', 200).filter((b) => b.session === 'regular' && b.ts.startsWith(s.market.day));
  const first = bars[0];
  if (!first) return [now];
  const gap = (first.o / sym.prevClose - 1) / sd;
  const p0 = now.intraday[0]?.prob;
  const status = p0?.status ?? 'uncalibrated';
  const n = p0?.n ?? 0;
  const out: InferenceResult[] = [];
  let hi = -Infinity;
  let lo = Infinity;
  bars.forEach((b, j) => {
    hi = Math.max(hi, b.h);
    lo = Math.min(lo, b.l);
    const closeMs = Date.parse(b.ts) + 5 * 60_000;
    if (closeMs > s.market.now) return;
    const z = Math.log(b.c / first.o) / sd;
    const rp = hi > lo ? (b.c - lo) / (hi - lo) : 0.5;
    const win = bars.slice(Math.max(0, j - 5), j + 1);
    const path = win.reduce((a, x, i) => (i === 0 ? 0 : a + Math.abs(x.c - win[i - 1]!.c)), 0);
    const eff = path > 0 ? Math.abs(b.c - win[0]!.c) / path : 0.3;
    const scores = [
      Math.max(0, gap) * (1 - rp) * 1.5,
      1.4 * z + 1.5 * eff,
      Math.max(0, -gap) * rp * 1.5,
      -1.4 * z + 1.5 * eff,
      1.2 - Math.abs(z) - eff,
    ];
    const ex = scores.map((v) => Math.exp(v));
    const sum = ex.reduce((a, v) => a + v, 0);
    const intraday: PatternHypothesis[] = KINDS.map((kind, i) => ({
      kind,
      prob: prob(ex[i]! / sum, status, n, status === 'calibrated' ? 0.06 : 0.12),
      evidence: [evidence('intraday.ret_open_sigma', z, Math.tanh(z / 2), 0)],
    }));
    out.push({ ...now, as_of: toTs(closeMs), intraday });
  });
  out.push(now);
  return out;
}
