//! Turns a latent path into bars, quotes and halts (docs/05 §7), and measures the day for truth
//! labels and warm-up data.
//!
//! - **Bars.** Open, high, low and close are the four sub-step prices rounded to the tick; `vwap` is
//!   the mean of the rounded sub-step prices (equal sub-step volumes), clamped to `[l, h]`. Volume is
//!   rounded to whole shares (at least 1 on a traded minute); `n = max(1, round(V/180))`.
//! - **No-trade and halted minutes** give a flat bar at the last traded price with `n = 0`, `v = 0`.
//!   The latent price keeps moving.
//! - **Quotes**, one per minute close except while halted:
//!   `half = max(tick/2, P·spread_bps/2e4·(1 + 1.5·exp(−τ/0.03))·(1 + 0.5·max(0, g − 1)))`,
//!   `bid = floor_to_tick(P − half)`, `ask = ceil_to_tick(P + half)`, sizes lognormal around
//!   `0.2·ADV/390`.
//! - **Halts.** In the regular session, when the latent close moves more than the band (10% at or
//!   above $3, 20% below) against any of the previous five latent closes, the symbol halts at that
//!   minute's close for five minutes: flat bars, then a reopening bar at the latent price. A halt may
//!   start no earlier than regular minute 5 and must end (with its reopening bar) before the last five
//!   minutes.

use crate::path::MinuteLatent;
use crate::seasonal::DayShape;
use crate::universe::SymbolParams;
use artha_core::ids::SymbolId;
use artha_core::market::{Bar, Halt, HaltCode, Quote};
use artha_core::time::{MINUTE_MS, Session, Ts};

/// Halt length, minutes.
pub const HALT_MINUTES: usize = 5;
/// Average shares per trade.
pub const SHARES_PER_TRADE: f64 = 180.0;

/// Price rounding to a tick, exact in decimal (`round(x·k)/k` with `k = 1/tick`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickGrid {
    tick: f64,
    per_dollar: f64,
}

impl TickGrid {
    /// The grid of a tick size.
    pub fn new(tick: f64) -> Self {
        Self {
            tick,
            per_dollar: (1.0 / tick).round(),
        }
    }

    /// Nearest tick, at least one tick.
    #[inline]
    pub fn round(&self, x: f64) -> f64 {
        (x * self.per_dollar).round().max(1.0) / self.per_dollar
    }

    /// Tick at or below `x`, at least one tick.
    #[inline]
    pub fn floor(&self, x: f64) -> f64 {
        (x * self.per_dollar + 1e-9).floor().max(1.0) / self.per_dollar
    }

    /// Tick at or above `x`, at least one tick.
    #[inline]
    pub fn ceil(&self, x: f64) -> f64 {
        (x * self.per_dollar - 1e-9).ceil().max(1.0) / self.per_dollar
    }

    /// The tick size.
    pub fn tick(&self) -> f64 {
        self.tick
    }
}

/// Inputs of a render.
#[derive(Debug, Clone, Copy)]
pub struct RenderInputs<'a> {
    /// Symbol.
    pub symbol: SymbolId,
    /// Symbol parameters.
    pub params: &'a SymbolParams,
    /// The day's intraday shapes.
    pub shape: &'a DayShape,
    /// Open time of the first generated minute.
    pub first_ts: Ts,
    /// Latent log price before the first minute (gap applied).
    pub logp: f64,
    /// Last traded price before the day.
    pub last_close: f64,
    /// Generate halts.
    pub halts: bool,
    /// A scripted halt (WP-46): `(regular minute whose close starts it, minutes)`. It applies
    /// whatever the band says, when the halt and its reopening bar fit before the close.
    pub forced_halt: Option<(usize, usize)>,
}

/// What a render measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderStats {
    /// Latent log price after the last minute.
    pub logp: f64,
    /// Close of the last bar.
    pub last_close: f64,
    /// Daily bar of the regular session.
    pub daily: Bar,
    /// Realised variance of regular-session one-minute log returns of bar closes.
    pub rv: f64,
    /// Regular minute of the day's high (first occurrence).
    pub hod_min: u16,
    /// Regular minute of the day's low (first occurrence).
    pub lod_min: u16,
    /// Halts started.
    pub halts: u8,
}

/// Appends a halt's start and end events (a scripted halt carries `NewsPending`, a band halt `Volatility`).
fn push_halt(halts: &mut Vec<Halt>, symbol: SymbolId, start: Ts, end: Ts, code: HaltCode) {
    for end in [None, Some(end)] {
        halts.push(Halt {
            symbol,
            start,
            end,
            code,
        });
    }
}

fn flat(ts: Ts, px: f64, session: Session) -> Bar {
    Bar {
        ts,
        o: px,
        h: px,
        l: px,
        c: px,
        v: 0.0,
        vwap: px,
        n: 0,
        session,
    }
}

/// Renders `lat` into `bars` and `quotes` (one slot per minute) and appends halt events to `halts`.
pub fn render(
    inp: &RenderInputs<'_>,
    lat: &[MinuteLatent],
    bars: &mut [Bar],
    quotes: &mut [Option<Quote>],
    halts: &mut Vec<Halt>,
) -> RenderStats {
    let p = inp.params;
    let shape = inp.shape;
    let grid = TickGrid::new(p.tick);
    let n_pre = shape.n_pre;
    let n_reg = shape.n_reg;
    let half_base = p.spread_bps / 2e4;
    let size_base = 0.2 * p.adv / 390.0;
    let mut logp = inp.logp;
    let mut last = inp.last_close;
    // Ring of the last five latent regular closes (since the open or the last reopening).
    let mut ring = [0.0f64; HALT_MINUTES];
    let mut ring_n = 0usize;
    let mut halted_until: Option<usize> = None; // first minute after the flat halt bars
    let mut n_halts = 0u8;
    let (mut hi, mut lo) = (f64::NEG_INFINITY, f64::INFINITY);
    let (mut hod, mut lod) = (0u16, 0u16);
    let (mut d_open, mut d_close, mut d_v, mut d_pv, mut d_n) = (0.0, 0.0, 0.0, 0.0, 0u32);
    let mut rv = 0.0;
    let mut prev_c = 0.0;

    for (t, l) in lat.iter().enumerate() {
        let ts = inp.first_ts.plus_ms(t as i64 * MINUTE_MS);
        let regular = t >= n_pre;
        let session = if regular { Session::Regular } else { Session::Pre };
        let mut px = [0.0; 4];
        for (k, s) in l.sub.iter().enumerate() {
            logp += s;
            px[k] = logp.exp();
        }
        let p_close = px[3];
        let in_halt = halted_until.is_some_and(|end| t < end);
        let reopening = halted_until == Some(t);
        if reopening {
            halted_until = None;
        }
        let bar = if in_halt || (l.no_trade && !reopening) {
            flat(ts, last, session)
        } else {
            let r = px.map(|x| grid.round(x));
            let h = r.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let lw = r.iter().copied().fold(f64::INFINITY, f64::min);
            let vwap = (0.25 * (r[0] + r[1] + r[2] + r[3])).clamp(lw, h);
            let v = l.volume.round().max(1.0);
            let n = (v / SHARES_PER_TRADE).round().max(1.0) as u32;
            Bar {
                ts,
                o: r[0],
                h,
                l: lw,
                c: r[3],
                v,
                vwap,
                n,
                session,
            }
        };
        last = bar.c;
        bars[t] = bar;
        quotes[t] = (!in_halt).then(|| {
            let half = (grid.tick() / 2.0)
                .max(p_close * half_base * shape.quote_widen[t] * (1.0 + 0.5 * (l.g - 1.0).max(0.0)));
            let bid = grid.floor(p_close - half);
            let ask = grid.ceil(p_close + half).max(grid.round(bid + grid.tick()));
            let size = |z: f64| (size_base * (0.5 * z - 0.125).exp()).round().max(1.0);
            Quote {
                ts: ts.plus_ms(MINUTE_MS),
                bid,
                ask,
                bid_sz: size(l.qz[0]),
                ask_sz: size(l.qz[1]),
            }
        });

        if regular {
            let r = t - n_pre;
            if r == 0 {
                d_open = bar.o;
                prev_c = bar.o;
            }
            if bar.h > hi {
                hi = bar.h;
                hod = r as u16;
            }
            if bar.l < lo {
                lo = bar.l;
                lod = r as u16;
            }
            d_close = bar.c;
            d_v += bar.v;
            d_pv += bar.v * bar.vwap;
            d_n += bar.n;
            let lr = (bar.c / prev_c).ln();
            rv += lr * lr;
            prev_c = bar.c;

            // A scripted halt starts at its minute's close whatever the band says.
            if let Some((at, len)) = inp.forced_halt
                && r == at
                && !in_halt
                && r + len + 1 < n_reg
            {
                let start = ts.plus_ms(MINUTE_MS);
                let end = start.plus_ms(len as i64 * MINUTE_MS);
                push_halt(halts, inp.symbol, start, end, HaltCode::NewsPending);
                n_halts = n_halts.saturating_add(1);
                halted_until = Some(t + 1 + len);
                ring_n = 0;
                continue;
            }
            // Halt detection on the latent close.
            if inp.halts && !in_halt && !reopening {
                let band = if p_close >= 3.0 { 0.10 } else { 0.20 };
                let eligible = r >= HALT_MINUTES && r + HALT_MINUTES + 1 + HALT_MINUTES < n_reg;
                let window = &ring[..ring_n.min(HALT_MINUTES)];
                if eligible && window.iter().any(|q| (p_close / q - 1.0).abs() > band) {
                    let start = ts.plus_ms(MINUTE_MS);
                    let end = start.plus_ms(HALT_MINUTES as i64 * MINUTE_MS);
                    push_halt(halts, inp.symbol, start, end, HaltCode::Volatility);
                    n_halts = n_halts.saturating_add(1);
                    halted_until = Some(t + 1 + HALT_MINUTES);
                    ring_n = 0;
                    continue;
                }
            }
            if !in_halt {
                ring[ring_n % HALT_MINUTES] = p_close;
                ring_n += 1;
            }
        }
    }
    let first_reg = inp.first_ts.plus_ms(n_pre as i64 * MINUTE_MS);
    let vwap = if d_v > 0.0 {
        (d_pv / d_v).clamp(lo, hi)
    } else {
        d_close
    };
    let daily = Bar {
        ts: first_reg,
        o: d_open,
        h: hi,
        l: lo,
        c: d_close,
        v: d_v,
        vwap,
        n: d_n,
        session: Session::Regular,
    };
    RenderStats {
        logp,
        last_close: last,
        daily,
        rv,
        hod_min: hod,
        lod_min: lod,
        halts: n_halts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe;

    fn lat(n: usize, step: f64) -> Vec<MinuteLatent> {
        (0..n)
            .map(|_| MinuteLatent {
                sub: [step / 4.0; 4],
                g: 1.0,
                volume: 1234.4,
                no_trade: false,
                qz: [0.0, 0.0],
            })
            .collect()
    }

    #[test]
    fn bars_are_valid_and_tick_aligned() {
        let (_, params) = universe::build(1, 50);
        let p = params[3];
        let shape = DayShape::new(390, true);
        let mut l = lat(540, 0.0004);
        l[200].no_trade = true;
        let mut bars = vec![flat(Ts(0), 1.0, Session::Pre); 540];
        let mut quotes = vec![None; 540];
        let mut halts = Vec::new();
        let inp = RenderInputs {
            symbol: SymbolId(3),
            params: &p,
            shape: &shape,
            first_ts: Ts(1_000 * MINUTE_MS),
            logp: p.price0.ln(),
            last_close: p.price0,
            halts: true,
            forced_halt: None,
        };
        let st = render(&inp, &l, &mut bars, &mut quotes, &mut halts);
        assert_eq!(halts, []);
        let g = TickGrid::new(p.tick);
        for (b, q) in bars.iter().zip(&quotes) {
            assert!(b.is_valid(), "{b:?}");
            for x in [b.o, b.h, b.l, b.c] {
                assert!((g.round(x) - x).abs() < 1e-12);
            }
            let q = q.unwrap();
            assert!(q.ask - q.bid >= p.tick - 1e-12 && q.bid > 0.0);
        }
        assert_eq!(bars[200].n, 0);
        assert_eq!(bars[200].c, bars[199].c);
        assert_eq!(bars[150].session, Session::Regular);
        assert!(st.daily.is_valid());
        assert_eq!(st.hod_min, 389);
        assert_eq!(st.lod_min, 0);
    }

    #[test]
    fn a_large_move_halts_for_five_minutes() {
        let (_, params) = universe::build(1, 50);
        let p = params[3];
        let shape = DayShape::new(390, false);
        let mut l = lat(390, 0.0);
        l[100].sub[2] = 0.3; // +35% within one minute
        let mut bars = vec![flat(Ts(0), 1.0, Session::Pre); 390];
        let mut quotes = vec![None; 390];
        let mut halts = Vec::new();
        let first = Ts(1_000 * MINUTE_MS);
        let inp = RenderInputs {
            symbol: SymbolId(3),
            params: &p,
            shape: &shape,
            first_ts: first,
            logp: p.price0.ln(),
            last_close: p.price0,
            halts: true,
            forced_halt: None,
        };
        let st = render(&inp, &l, &mut bars, &mut quotes, &mut halts);
        assert_eq!(st.halts, 1);
        assert_eq!(halts.len(), 2);
        assert_eq!(halts[0].start, first.plus_minutes(101));
        assert_eq!(halts[1].end, Some(first.plus_minutes(106)));
        for t in 101..106 {
            assert_eq!(bars[t].n, 0);
            assert!(quotes[t].is_none());
        }
        assert!(bars[106].n > 0 && quotes[106].is_some());
        // The reopening bar trades at the latent price.
        assert!((bars[106].c / bars[100].c - 1.0).abs() < 0.01);
        assert!(bars.iter().all(Bar::is_valid));
        // No halt in the first or last minutes even with a large move.
        for minute in [0, 2, 384] {
            let mut edge = lat(390, 0.0);
            edge[minute].sub[0] = 0.3;
            let mut h2 = Vec::new();
            render(&inp, &edge, &mut bars, &mut quotes, &mut h2);
            if minute == 2 {
                // Minute 5 still sees the pre-jump closes of minutes 0–1 within five minutes.
                assert_eq!(h2[0].start, first.plus_minutes(6));
            } else {
                assert_eq!(h2, [], "minute {minute}");
            }
        }
    }
}
