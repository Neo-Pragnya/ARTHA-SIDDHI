//! Scripted overlays (docs/05 §9): fixed choices laid over the stochastic model.
//!
//! Day offsets count trading sessions from the first trading session (offset 0); warm-up sessions
//! have negative offsets. Timelines fixed here (the specification leaves them open):
//!
//! - `regime_tour`: offset `o` takes Bull for `o mod 40 < 15`, Chop `< 25`, Bear `< 35`, else Stress
//!   (negative offsets wrap the same way).
//! - `day_type_gallery`: symbols 1–5 take SpikeFade, TrendUp, PlungeRecover, TrendDown, Range on every
//!   session, warm-up included, with amplitudes from the upper third of their range.
//! - `pump_classic`: offsets 0–5 Consolidation; 6–8 Rally with TrendUp days, a promotion catalyst
//!   each (whose positive gap gives the gaps) and volume × U(8, 25); 9 BlowOff with a forced halt
//!   (a jump of +35% in minutes 20–59); 10–14 Selloff with TrendDown days whose expected moves add up
//!   to a fall of U(55%, 80%).
//! - `stress_gap`: the day's regime is Stress and the market gap is −4 σ_M,d.
//! - `path`, `halt`, `spread`, `volume`, `stale` (WP-46): see [`crate::scripted`].

use crate::rng::{Draw, Stream};
use artha_core::CoreError;
use artha_core::config::Script;
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::market::{Archetype, Universe};

use crate::regime::MarketOverride;
use crate::scripted::DayScripts;

/// How a script fixes the episode of a symbol-day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpisodeForce {
    /// Start this episode today with a drawn duration, unless it is already running.
    Start(PatternKind),
    /// Exactly this episode, day index and length.
    Exact(PatternKind, u16, u16),
}

/// Script overrides for one symbol-day.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SymbolOverride {
    /// Forced episode.
    pub episode: Option<EpisodeForce>,
    /// Forced day type.
    pub day_type: Option<PatternKind>,
    /// Draw profile amplitudes from the upper third of their range.
    pub upper_third: bool,
    /// Replace the volume multiplier of episode and catalyst.
    pub volume_mult: Option<f64>,
    /// Force a promotion catalyst today.
    pub promotion: bool,
    /// Expected open-to-close log move of the session (the episode drift is set to reach it).
    pub planned_move: Option<f64>,
    /// Jump `(regular minute, log size)` forced today.
    pub forced_jump: Option<(u16, f64)>,
}

/// First offset of each pump phase.
const PUMP_RALLY: i64 = 6;
const PUMP_BLOWOFF: i64 = 9;
const PUMP_SELLOFF: i64 = 10;
const PUMP_END: i64 = 15;

/// The scripts of a configuration, checked against the universe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScriptPlan {
    regime_tour: bool,
    gallery: bool,
    forces: Vec<(u32, i64, Option<PatternKind>, Option<PatternKind>)>,
    pump: Option<u32>,
    faults: Option<f64>,
    stress: Vec<i64>,
    /// The symbol-day scripts of the case library (`path`, `halt`, `spread`, `volume`, `stale`).
    pub day: DayScripts,
}

impl ScriptPlan {
    /// Checks and collects `scripts`.
    pub fn new(scripts: &[Script], universe: &Universe) -> Result<Self, CoreError> {
        let mut p = Self::default();
        let n = universe.len() as u32;
        let bad = |m: String| Err(CoreError::InvalidConfig(m));
        for s in scripts {
            match s {
                Script::RegimeTour => p.regime_tour = true,
                Script::DayTypeGallery => {
                    if n < 6 {
                        return bad("day_type_gallery needs at least 6 symbols".into());
                    }
                    p.gallery = true;
                }
                Script::Force {
                    symbol,
                    day_offset,
                    episode,
                    day_type,
                } => {
                    if symbol.0 >= n {
                        return bad(format!("force: symbol {} outside the universe", symbol.0));
                    }
                    if let Some(e) = episode
                        && !PatternKind::MULTIDAY.contains(e)
                    {
                        return bad(format!("force: {e:?} is not an episode"));
                    }
                    if let Some(t) = day_type
                        && !PatternKind::INTRADAY.contains(t)
                    {
                        return bad(format!("force: {t:?} is not a day type"));
                    }
                    p.forces
                        .push((symbol.0, i64::from(*day_offset), *episode, *day_type));
                }
                Script::PumpClassic { symbol } => match universe.get(*symbol) {
                    Some(info) if info.archetype == Archetype::NanoCap => p.pump = Some(symbol.0),
                    _ => return bad(format!("pump_classic: symbol {} is not a nano cap", symbol.0)),
                },
                Script::DataFaults { rate } => {
                    if !(0.0..=1.0).contains(rate) {
                        return bad(format!("data_faults: rate {rate} outside [0, 1]"));
                    }
                    p.faults = Some(*rate);
                }
                Script::StressGap { day_offset } => p.stress.push(i64::from(*day_offset)),
                other => {
                    p.day.add(other, universe)?;
                }
            }
        }
        Ok(p)
    }

    /// Fault rate of the `data_faults` script, if present.
    pub fn fault_rate(&self) -> Option<f64> {
        self.faults
    }

    /// Market-level overrides at session offset `offset`.
    pub fn market(&self, offset: i64) -> MarketOverride {
        let mut ov = MarketOverride::default();
        if self.regime_tour {
            let k = offset.rem_euclid(40);
            ov.regime = Some(match k {
                0..15 => RegimeState::Bull,
                15..25 => RegimeState::Chop,
                25..35 => RegimeState::Bear,
                _ => RegimeState::Stress,
            });
        }
        if self.stress.contains(&offset) {
            ov.regime = Some(RegimeState::Stress);
            ov.gap_sigmas = Some(-4.0);
        }
        ov
    }

    /// Overrides for symbol `sym` at session offset `offset`.
    pub fn symbol(&self, seed: u64, sym: u32, offset: i64) -> SymbolOverride {
        let mut ov = SymbolOverride::default();
        if self.gallery && (1..=5).contains(&sym) {
            ov.day_type = Some(PatternKind::INTRADAY[sym as usize - 1]);
            ov.upper_third = true;
        }
        if self.pump == Some(sym) && (0..PUMP_END).contains(&offset) {
            pump_day(seed, sym, offset, &mut ov);
        }
        for (s, o, ep, dt) in &self.forces {
            if *s == sym && *o == offset {
                if let Some(e) = ep {
                    ov.episode = Some(EpisodeForce::Start(*e));
                }
                if dt.is_some() {
                    ov.day_type = *dt;
                }
            }
        }
        ov
    }
}

/// The pump timeline's draws come from one stream per symbol so the phases agree with each other.
fn pump_day(seed: u64, sym: u32, offset: i64, ov: &mut SymbolOverride) {
    let mut d = Draw::new(seed, Stream::Universe, 1, u64::from(sym));
    let fall = d.uniform(0.55, 0.80);
    let vols = [d.uniform(8.0, 25.0), d.uniform(8.0, 25.0), d.uniform(8.0, 25.0)];
    let halt_min = d.int_inclusive(20, 59) as u16;
    let o = offset as u16;
    match offset {
        0..PUMP_RALLY => ov.episode = Some(EpisodeForce::Exact(PatternKind::Consolidation, o, 6)),
        PUMP_RALLY..PUMP_BLOWOFF => {
            let k = (offset - PUMP_RALLY) as usize;
            ov.episode = Some(EpisodeForce::Exact(PatternKind::Rally, k as u16, 3));
            ov.day_type = Some(PatternKind::TrendUp);
            ov.promotion = true;
            ov.volume_mult = Some(vols[k]);
        }
        PUMP_BLOWOFF => {
            ov.episode = Some(EpisodeForce::Exact(PatternKind::BlowOff, 0, 1));
            ov.forced_jump = Some((halt_min, 0.35f64.ln_1p()));
        }
        _ => {
            let k = (offset - PUMP_SELLOFF) as u16;
            let days = (PUMP_END - PUMP_SELLOFF) as u16;
            ov.episode = Some(EpisodeForce::Exact(PatternKind::Selloff, k, days));
            ov.day_type = Some(PatternKind::TrendDown);
            ov.planned_move = Some((1.0 - fall).ln() / f64::from(days));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe;
    use artha_core::ids::SymbolId;

    #[test]
    fn checks_and_overrides() {
        let (u, _) = universe::build(1, 200);
        let nano = u
            .symbols
            .iter()
            .find(|s| s.archetype == Archetype::NanoCap)
            .unwrap()
            .id;
        let large = u
            .symbols
            .iter()
            .find(|s| s.archetype == Archetype::LargeCap)
            .unwrap()
            .id;
        assert!(ScriptPlan::new(&[Script::PumpClassic { symbol: large }], &u).is_err());
        assert!(ScriptPlan::new(&[Script::DataFaults { rate: 2.0 }], &u).is_err());
        let bad_force = Script::Force {
            symbol: SymbolId(3),
            day_offset: 0,
            episode: Some(PatternKind::TrendUp),
            day_type: None,
        };
        assert!(ScriptPlan::new(&[bad_force], &u).is_err());
        let p = ScriptPlan::new(
            &[
                Script::RegimeTour,
                Script::DayTypeGallery,
                Script::PumpClassic { symbol: nano },
                Script::StressGap { day_offset: 3 },
            ],
            &u,
        )
        .unwrap();
        assert_eq!(p.market(0).regime, Some(RegimeState::Bull));
        assert_eq!(p.market(15).regime, Some(RegimeState::Chop));
        assert_eq!(p.market(-1).regime, Some(RegimeState::Stress));
        assert_eq!(p.market(3).regime, Some(RegimeState::Stress));
        assert_eq!(p.market(3).gap_sigmas, Some(-4.0));
        assert_eq!(p.symbol(1, 2, 0).day_type, Some(PatternKind::TrendUp));
        let pump7 = p.symbol(1, nano.0, 7);
        assert!(pump7.promotion && pump7.volume_mult.unwrap() >= 8.0);
        assert_eq!(
            p.symbol(1, nano.0, 9).episode,
            Some(EpisodeForce::Exact(PatternKind::BlowOff, 0, 1))
        );
        assert!(p.symbol(1, nano.0, 9).forced_jump.is_some());
        let total: f64 = (10..15)
            .map(|o| p.symbol(1, nano.0, o).planned_move.unwrap())
            .sum();
        assert!(total.exp() > 0.2 - 1e-9 && total.exp() < 0.45 + 1e-9);
        assert_eq!(p.symbol(1, nano.0, 15), SymbolOverride::default());
    }
}
