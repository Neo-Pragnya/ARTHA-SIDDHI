//! Symbol-day scripts of the case library (docs/05 §9, WP-46): `path`, `halt`, `spread`, `volume`
//! and `stale`. Each fixes one condition of one symbol on one session and leaves every other symbol,
//! the benchmark, the regime and every random draw untouched.
//!
//! Readings fixed here:
//!
//! - **`path`.** Minute 0 is 09:30. The latent log price at the end of sub-step `k` of regular minute
//!   `r` is `ln L(r + (k+1)/4) + w`, where `L` is the piecewise-linear line through the waypoints
//!   (flat before the first and after the last) and `w` is the running sum of `noise ×` the symbol's
//!   own simulated sub-step increments (factor moves and jumps included). So at `noise = 0` the close
//!   of regular minute `r` is `L(r + 1)` rounded to the tick, the open of minute 0 is `L(0.25)`, and
//!   high and low stay on the segment. Pre-market minutes keep `noise ×` their simulated increments
//!   from the first waypoint price, so the pre-market opens at the gap. No minute of a scripted
//!   regular session is a no-trade minute (a flat bar would leave the line). Volume follows the usual
//!   rule, times the `volume_mult` line when given. Halts follow the usual band rule on the line.
//! - **`halt`.** Starts at the close of regular minute `minute` whatever the band says, if the halt
//!   and its reopening bar fit before the close; otherwise it is not applied (the session is too short).
//! - **`stale`.** Removes the symbol's bar and quote from the delivered minutes; the latent path, and
//!   the bar after the gap, are unchanged.

use crate::path::MinuteLatent;
use crate::seasonal::DayShape;
use artha_core::CoreError;
use artha_core::config::Script;
use artha_core::market::Universe;

/// A checked `path` script.
#[derive(Debug, Clone, PartialEq)]
pub struct PathSpec {
    /// `(minute, price)`, minutes strictly increasing.
    pub waypoints: Vec<(f64, f64)>,
    /// Share of the simulated wiggle kept (0–1).
    pub noise: f64,
    /// `(minute, multiplier)` volume line (empty: 1 throughout).
    pub volume_mult: Vec<(f64, f64)>,
    /// Absolute prices (true) or prices scaled to start at the previous close (false).
    pub open_gap: bool,
}

/// Render-time changes of one symbol-day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderMods {
    /// Replacement base spread, basis points.
    pub spread_bps: Option<f64>,
    /// Volume multiplier (1 = none).
    pub volume_mult: f64,
    /// Forced halt: `(regular minute whose close starts it, minutes)`.
    pub halt: Option<(usize, usize)>,
}

impl Default for RenderMods {
    fn default() -> Self {
        Self {
            spread_bps: None,
            volume_mult: 1.0,
            halt: None,
        }
    }
}

/// One `stale` window: `(symbol, first regular minute, minutes)`.
pub type StaleWindow = (u32, u16, u16);

/// The symbol-day scripts of a configuration, keyed by `(symbol, offset)`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DayScripts {
    paths: Vec<(u32, i64, PathSpec)>,
    spreads: Vec<(u32, i64, f64)>,
    volumes: Vec<(u32, i64, f64)>,
    halts: Vec<(u32, i64, u16, u16)>,
    stales: Vec<(u32, i64, u16, u16)>,
}

fn bad<T>(m: String) -> Result<T, CoreError> {
    Err(CoreError::InvalidConfig(m))
}

fn check_symbol(kind: &str, symbol: u32, universe: &Universe) -> Result<(), CoreError> {
    match universe.symbols.get(symbol as usize) {
        None => bad(format!("{kind}: symbol {symbol} outside the universe")),
        Some(s) if s.is_benchmark => bad(format!("{kind}: symbol {symbol} is the benchmark")),
        Some(_) => Ok(()),
    }
}

fn check_line(kind: &str, pts: &[(u16, f64)], what: &str) -> Result<Vec<(f64, f64)>, CoreError> {
    for w in pts.windows(2) {
        if w[1].0 <= w[0].0 {
            return bad(format!("{kind}: {what} minutes must increase strictly"));
        }
    }
    for &(m, v) in pts {
        if m > 390 {
            return bad(format!("{kind}: {what} minute {m} is after 390"));
        }
        if !(v.is_finite() && v > 0.0) {
            return bad(format!("{kind}: {what} value {v} is not positive"));
        }
    }
    Ok(pts.iter().map(|&(m, v)| (f64::from(m), v)).collect())
}

impl DayScripts {
    /// Collects and checks one script; returns false for scripts this module does not handle.
    pub fn add(&mut self, s: &Script, universe: &Universe) -> Result<bool, CoreError> {
        match s {
            Script::Path {
                symbol,
                day_offset,
                waypoints,
                noise,
                volume_mult,
                open_gap,
            } => {
                check_symbol("path", symbol.0, universe)?;
                if waypoints.is_empty() {
                    return bad("path: at least one waypoint is needed".into());
                }
                if !(0.0..=1.0).contains(noise) {
                    return bad(format!("path: noise {noise} outside [0, 1]"));
                }
                let off = i64::from(*day_offset);
                if self.path(symbol.0, off).is_some() {
                    return bad(format!(
                        "path: two scripts for symbol {} on day offset {day_offset}",
                        symbol.0
                    ));
                }
                let spec = PathSpec {
                    waypoints: check_line("path", waypoints, "waypoint")?,
                    noise: *noise,
                    volume_mult: check_line("path", volume_mult, "volume_mult")?,
                    open_gap: *open_gap,
                };
                self.paths.push((symbol.0, off, spec));
            }
            Script::Halt {
                symbol,
                day_offset,
                minute,
                minutes,
            } => {
                check_symbol("halt", symbol.0, universe)?;
                if *minutes == 0 || usize::from(*minute) + usize::from(*minutes) + 1 >= 390 {
                    return bad(format!(
                        "halt: {minutes} minutes from minute {minute} do not fit in the session"
                    ));
                }
                self.halts
                    .push((symbol.0, i64::from(*day_offset), *minute, *minutes));
            }
            Script::Spread {
                symbol,
                day_offset,
                bps,
            } => {
                check_symbol("spread", symbol.0, universe)?;
                if !(bps.is_finite() && *bps > 0.0) {
                    return bad(format!("spread: bps {bps} is not positive"));
                }
                self.spreads.push((symbol.0, i64::from(*day_offset), *bps));
            }
            Script::Volume {
                symbol,
                day_offset,
                mult,
            } => {
                check_symbol("volume", symbol.0, universe)?;
                if !(mult.is_finite() && *mult > 0.0) {
                    return bad(format!("volume: mult {mult} is not positive"));
                }
                self.volumes.push((symbol.0, i64::from(*day_offset), *mult));
            }
            Script::Stale {
                symbol,
                day_offset,
                from_minute,
                minutes,
            } => {
                check_symbol("stale", symbol.0, universe)?;
                if *minutes == 0 || *from_minute >= 390 {
                    return bad(format!(
                        "stale: {minutes} minutes from minute {from_minute} is empty or after the close"
                    ));
                }
                self.stales
                    .push((symbol.0, i64::from(*day_offset), *from_minute, *minutes));
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The `path` script of a symbol-day.
    pub fn path(&self, sym: u32, offset: i64) -> Option<&PathSpec> {
        self.paths
            .iter()
            .find(|(s, o, _)| *s == sym && *o == offset)
            .map(|(_, _, p)| p)
    }

    /// Render changes of a symbol-day (several `volume` scripts multiply; the last `spread` wins).
    pub fn render_mods(&self, sym: u32, offset: i64) -> RenderMods {
        let mut m = RenderMods::default();
        for (s, o, bps) in &self.spreads {
            if *s == sym && *o == offset {
                m.spread_bps = Some(*bps);
            }
        }
        for (s, o, mult) in &self.volumes {
            if *s == sym && *o == offset {
                m.volume_mult *= mult;
            }
        }
        for (s, o, minute, minutes) in &self.halts {
            if *s == sym && *o == offset {
                m.halt = Some((usize::from(*minute), usize::from(*minutes)));
            }
        }
        m
    }

    /// The `stale` windows of a session offset.
    pub fn stale(&self, offset: i64) -> Vec<StaleWindow> {
        self.stales
            .iter()
            .filter(|(_, o, _, _)| *o == offset)
            .map(|&(s, _, from, n)| (s, from, n))
            .collect()
    }
}

/// The piecewise-linear value of `pts` at `x` (flat outside the points; 1 when empty).
pub fn line_at(pts: &[(f64, f64)], x: f64) -> f64 {
    let Some(&(x0, y0)) = pts.first() else {
        return 1.0;
    };
    if x <= x0 {
        return y0;
    }
    for w in pts.windows(2) {
        let ((xa, ya), (xb, yb)) = (w[0], w[1]);
        if x <= xb {
            return ya + (yb - ya) * (x - xa) / (xb - xa);
        }
    }
    pts.last().map_or(y0, |p| p.1)
}

/// Lays `spec` over a simulated symbol-day in place and returns the latent log price before the
/// first generated minute (the gap is the first waypoint against `prev_close`).
pub fn apply_path(spec: &PathSpec, shape: &DayShape, lat: &mut [MinuteLatent], prev_close: f64) -> f64 {
    let scale = if spec.open_gap {
        1.0
    } else {
        prev_close / spec.waypoints[0].1
    };
    let line = |x: f64| (scale * line_at(&spec.waypoints, x)).ln();
    let start = line(0.0);
    let mut cur = start;
    for l in lat.iter_mut().take(shape.n_pre) {
        for s in &mut l.sub {
            *s *= spec.noise;
            cur += *s;
        }
    }
    let mut w = 0.0;
    for (r, l) in lat.iter_mut().skip(shape.n_pre).enumerate() {
        for (k, s) in l.sub.iter_mut().enumerate() {
            w += spec.noise * *s;
            let target = line(r as f64 + (k as f64 + 1.0) / 4.0) + w;
            *s = target - cur;
            cur = target;
        }
        l.no_trade = false;
        l.volume *= line_at(&spec.volume_mult, r as f64);
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_interpolates_and_holds_its_ends() {
        let pts = [(0.0, 10.0), (10.0, 20.0), (20.0, 10.0)];
        assert_eq!(line_at(&pts, -1.0), 10.0);
        assert_eq!(line_at(&pts, 5.0), 15.0);
        assert_eq!(line_at(&pts, 15.0), 15.0);
        assert_eq!(line_at(&pts, 99.0), 10.0);
        assert_eq!(line_at(&[], 3.0), 1.0);
    }

    #[test]
    fn noiseless_path_ends_each_minute_on_the_line() {
        let shape = DayShape::new(390, true);
        let mut lat = vec![
            MinuteLatent {
                sub: [0.001, -0.002, 0.003, 0.0005],
                g: 1.0,
                volume: 100.0,
                no_trade: true,
                qz: [0.0; 2]
            };
            shape.len()
        ];
        let spec = PathSpec {
            waypoints: vec![(0.0, 50.0), (60.0, 51.0), (390.0, 49.0)],
            noise: 0.0,
            volume_mult: vec![(0.0, 2.0)],
            open_gap: true,
        };
        let start = apply_path(&spec, &shape, &mut lat, 40.0);
        assert!((start - 50f64.ln()).abs() < 1e-12);
        let mut logp = start;
        for (t, l) in lat.iter().enumerate() {
            logp += l.sub.iter().sum::<f64>();
            if t >= shape.n_pre {
                let r = (t - shape.n_pre) as f64;
                assert!((logp.exp() - line_at(&spec.waypoints, r + 1.0)).abs() < 1e-9);
                assert!(!l.no_trade);
                assert_eq!(l.volume, 200.0);
            } else {
                assert!((logp - start).abs() < 1e-12, "pre-market is flat at noise 0");
            }
        }
        // Relative prices start at the previous close.
        let rel = PathSpec {
            open_gap: false,
            ..spec
        };
        let s2 = apply_path(&rel, &shape, &mut lat, 40.0);
        assert!((s2 - 40f64.ln()).abs() < 1e-12);
    }
}
