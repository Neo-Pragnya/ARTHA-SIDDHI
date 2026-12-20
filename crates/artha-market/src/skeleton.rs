//! The skeleton of one symbol-day (docs/05 §3–5, §8), from the `Skeleton` stream keyed by
//! `(symbol, day)`: episode transition, catalyst, day type and profile, daily volatility, gap and
//! volume shock.
//!
//! ```text
//! h_i,d  = 0.92·h_i,{d−1} + 0.15·(0.5·ξ_d + √0.75·ξ_i,d)
//! σ_i,d  = σ_i · V_episode · V_catalyst · exp(h_i,d − 0.5·Var[h_i])
//! gap_i,d = β_i·c_M·gap_M,d + 0.45·σ_i,d·z + catalyst gap (+ BlowOff or breakout gap up)
//! ```

use crate::profile::{self, Profile};
use crate::regime::MarketDay;
use crate::rng::{Draw, Stream};
use crate::scripts::{EpisodeForce, SymbolOverride};
use crate::tables::episode::{self, Duration};
use crate::tables::{catalyst, day_type, regime};
use crate::universe::SymbolParams;
use artha_core::inference::PatternKind;
use artha_core::market::CatalystKind;

/// Persistence of a symbol's log-volatility state.
pub const H_PHI: f64 = 0.92;
/// Innovation scale of a symbol's log-volatility state.
pub const H_SIGMA: f64 = 0.15;
/// Stationary variance of a symbol's log-volatility state.
pub const H_VAR: f64 = H_SIGMA * H_SIGMA / (1.0 - H_PHI * H_PHI);
/// Idiosyncratic gap scale in units of `σ_i,d`.
pub const GAP_SCALE: f64 = 0.45;
/// Standard deviation of the day-level volume shock `d_i,d`.
pub const VOLUME_SHOCK_SD: f64 = 0.25;

/// The running episode of a symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpisodeState {
    /// Episode kind.
    pub kind: PatternKind,
    /// Index of the next day within the episode.
    pub day: u16,
    /// Episode length in sessions.
    pub len: u16,
    /// The previous episode (for the Consolidation → Rally breakout).
    pub prev: PatternKind,
}

/// State of a symbol carried from one day to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymbolState {
    /// Latent log price at the last close.
    pub logp: f64,
    /// Log-volatility state `h_i,{d−1}`.
    pub h: f64,
    /// Running episode.
    pub episode: EpisodeState,
    /// Last traded (rounded) price.
    pub last_close: f64,
}

impl SymbolState {
    /// The state before a symbol's first day: an ended Neutral episode, so day one draws the next.
    pub fn initial(p: &SymbolParams) -> Self {
        let tick = p.tick;
        Self {
            logp: p.price0.ln(),
            h: 0.0,
            episode: EpisodeState {
                kind: PatternKind::Neutral,
                day: 0,
                len: 0,
                prev: PatternKind::Neutral,
            },
            last_close: ((p.price0 / tick).round() * tick).max(tick),
        }
    }
}

/// A catalyst drawn for a symbol-day (the item is built by the provider).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalystDraw {
    /// Kind.
    pub kind: CatalystKind,
    /// Credibility 0..1.
    pub credibility: f64,
    /// Sentiment −1..1.
    pub sentiment: f64,
    /// Published the previous evening (else that morning).
    pub evening: bool,
    /// Publication time, minutes after midnight ET.
    pub minute_et: u32,
    /// Headline template index (0 or 1).
    pub headline: usize,
}

/// Everything fixed for a symbol-day before its minutes are simulated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skeleton {
    /// Episode of the day.
    pub episode: PatternKind,
    /// Day index within the episode (from 0).
    pub episode_day: u16,
    /// Episode length.
    pub episode_len: u16,
    /// Day type.
    pub day_type: PatternKind,
    /// Drift profile in units of `σ_i,d`.
    pub profile: Profile,
    /// Noise scale `ν`.
    pub nu: f64,
    /// Daily idiosyncratic σ `σ_i,d` (fraction).
    pub sigma_day: f64,
    /// Extra drift over the regular session (log return), from the episode.
    pub drift_day: f64,
    /// Overnight gap (log return).
    pub gap: f64,
    /// Volume multiplier of the day (episode × catalyst × breakout × `exp(d_i,d)`).
    pub volume_mult: f64,
    /// Catalyst, if any.
    pub catalyst: Option<CatalystDraw>,
    /// Forced jump `(regular minute, log size)`.
    pub forced_jump: Option<(u16, f64)>,
    /// State to carry to the next day (episode advanced, new `h`).
    pub carry_episode: EpisodeState,
    /// New log-volatility state `h_i,d`.
    pub h: f64,
}

fn draw_len(d: &mut Draw, kind: PatternKind) -> u16 {
    match episode::row(kind).duration {
        Duration::Geometric(mean) => d.geometric_mean(mean).min(u32::from(u16::MAX)) as u16,
        Duration::Uniform(lo, hi) => d.int_inclusive(lo, hi) as u16,
    }
}

fn next_episode(d: &mut Draw, cur: PatternKind, m: &MarketDay) -> PatternKind {
    let rp = regime::params(m.regime);
    let row = episode::row(cur);
    let mut w = [0.0; 6];
    for (i, (k, p)) in row.next.iter().enumerate() {
        w[i] = match (cur, k) {
            (PatternKind::Neutral, PatternKind::Rally) => p * rp.up_tilt,
            (PatternKind::Neutral, PatternKind::Selloff) => p * rp.down_tilt,
            _ => *p,
        };
    }
    row.next[d.pick(&w[..row.next.len()])].0
}

/// Skeleton of the benchmark: Neutral, the factor's day type, no idiosyncratic part.
pub fn benchmark(seed: u64, sym: u32, day_key: u64, m: &MarketDay) -> Skeleton {
    let mut d = Draw::new(seed, Stream::Skeleton, u64::from(sym), day_key);
    let shock = VOLUME_SHOCK_SD * d.normal();
    let ep = EpisodeState {
        kind: PatternKind::Neutral,
        day: 0,
        len: 1,
        prev: PatternKind::Neutral,
    };
    Skeleton {
        episode: PatternKind::Neutral,
        episode_day: 0,
        episode_len: 1,
        day_type: m.day_type,
        profile: m.profile,
        nu: 0.0,
        sigma_day: 0.0,
        drift_day: 0.0,
        gap: m.gap,
        volume_mult: shock.exp(),
        catalyst: None,
        forced_jump: None,
        carry_episode: ep,
        h: 0.0,
    }
}

/// Draws the skeleton of a non-benchmark symbol-day.
#[allow(clippy::too_many_arguments)] // the stream address plus the five inputs of the model
pub fn draw(
    seed: u64,
    sym: u32,
    day_key: u64,
    p: &SymbolParams,
    st: &SymbolState,
    m: &MarketDay,
    ov: &SymbolOverride,
    catalyst_rate: f64,
) -> Skeleton {
    let mut d = Draw::new(seed, Stream::Skeleton, u64::from(sym), day_key);
    let rp = regime::params(m.regime);

    // 1. Episode.
    let mut ep = st.episode;
    if ep.day >= ep.len {
        let kind = next_episode(&mut d, ep.kind, m);
        ep = EpisodeState {
            kind,
            day: 0,
            len: draw_len(&mut d, kind),
            prev: ep.kind,
        };
    }
    match ov.episode {
        Some(EpisodeForce::Exact(kind, day, len)) => {
            let prev = if kind == ep.kind { ep.prev } else { ep.kind };
            ep = EpisodeState { kind, day, len, prev };
        }
        Some(EpisodeForce::Start(kind)) if kind != ep.kind => {
            ep = EpisodeState {
                kind,
                day: 0,
                len: draw_len(&mut d, kind),
                prev: ep.kind,
            };
        }
        _ => {}
    }
    let row = episode::row(ep.kind);

    // 2. Catalyst.
    let has_cat = d.bernoulli(catalyst_rate) || ov.promotion;
    let catalyst = has_cat.then(|| {
        let kind = if ov.promotion {
            CatalystKind::Promotion
        } else {
            let w = catalyst::KINDS.map(|(_, w)| w);
            catalyst::KINDS[d.pick(&w)].0
        };
        let (c0, c1) = catalyst::credibility(kind);
        let (s0, s1) = catalyst::sentiment(kind);
        let credibility = d.uniform(c0, c1);
        let sentiment = d.uniform(s0, s1);
        let evening = d.bernoulli(catalyst::EVENING_P);
        let (w0, w1) = if evening {
            catalyst::EVENING_WINDOW
        } else {
            catalyst::MORNING_WINDOW
        };
        let minute_et = d.int_inclusive(w0, w1);
        let headline = usize::from(d.bernoulli(0.5));
        CatalystDraw {
            kind,
            credibility,
            sentiment,
            evening,
            minute_et,
            headline,
        }
    });

    // 3. Day type, with the breakout rule on the first Rally day after a Consolidation.
    let breakout = ep.kind == PatternKind::Rally && ep.day == 0 && ep.prev == PatternKind::Consolidation;
    let mut breakout_gap = false;
    let mut day_type = if let Some(c) = &catalyst {
        let w = if c.credibility < day_type::LOW_CREDIBILITY {
            day_type::CATALYST_PROMOTION
        } else if c.sentiment >= 0.0 {
            day_type::CATALYST_POSITIVE
        } else {
            day_type::CATALYST_NEGATIVE
        };
        day_type::COLUMNS[d.pick(&w)]
    } else {
        let w = day_type::tilt(
            day_type::episode_weights(ep.kind),
            rp.up_tilt,
            rp.down_tilt,
            rp.range_tilt,
        );
        day_type::COLUMNS[d.pick(&w)]
    };
    if breakout && d.bernoulli(episode::BREAKOUT_FORCE_P) {
        if d.bernoulli(0.5) {
            breakout_gap = true;
        } else {
            day_type = PatternKind::TrendUp;
        }
    }
    if let Some(t) = ov.day_type {
        day_type = t;
    }
    // The drift scale multiplies values only: every draw is made as on the standard market, so the
    // volatility, volume and timing of a null-market day are those of the standard day (ADR 017).
    let ds = m.drift_scale;
    let profile = profile::draw(day_type, &mut d, ov.upper_third).scaled(ds);

    // 4. Daily volatility.
    let xi_i = d.normal();
    let h = H_PHI * st.h + H_SIGMA * (0.5 * m.xi + 0.75f64.sqrt() * xi_i);
    let v_cat = if catalyst.is_some() {
        catalyst::VOL_MULT
    } else {
        1.0
    };
    let sigma_day =
        p.sigma * episode::vol_multiplier(ep.kind, ep.day, ep.len) * v_cat * (h - 0.5 * H_VAR).exp();

    // 5. Gap.
    let z = d.normal();
    let mut gap = p.beta * m.loading * m.gap + GAP_SCALE * sigma_day * z;
    if let Some(c) = &catalyst {
        let k = d.uniform(catalyst::GAP_SIGMAS.0, catalyst::GAP_SIGMAS.1);
        gap += c.sentiment.signum() * k * p.sigma * ds;
    }
    let up = d.uniform(episode::BLOWOFF_GAP.0, episode::BLOWOFF_GAP.1);
    if ep.kind == PatternKind::BlowOff || breakout_gap {
        gap += up * sigma_day * ds;
    }

    // 6. Volume.
    let shock = VOLUME_SHOCK_SD * d.normal();
    let base = ov.volume_mult.unwrap_or_else(|| {
        let v_cat = if catalyst.is_some() {
            catalyst::VOLUME_MULT
        } else {
            1.0
        };
        let v_brk = if breakout { episode::BREAKOUT_VOLUME } else { 1.0 };
        row.volume * v_cat * v_brk
    });

    let drift_day = match ov.planned_move {
        Some(mv) => mv - sigma_day * profile.end(),
        None => row.drift * sigma_day * ds,
    };
    let carry = EpisodeState {
        day: ep.day.saturating_add(1),
        ..ep
    };
    Skeleton {
        episode: ep.kind,
        episode_day: ep.day,
        episode_len: ep.len,
        day_type,
        profile,
        nu: day_type::noise_scale(day_type),
        sigma_day,
        drift_day,
        gap,
        volume_mult: base * shock.exp(),
        catalyst,
        forced_jump: ov.forced_jump,
        carry_episode: carry,
        h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regime::{Chain, MarketOverride, MarketState, draw_day};
    use crate::universe;

    #[test]
    fn episodes_follow_the_table() {
        let (_, params) = universe::build(3, 50);
        let chain = Chain::new(1.0, Some(artha_core::inference::RegimeState::Chop));
        let p = params[7];
        let mut st = SymbolState::initial(&p);
        let mut mst = MarketState { regime: None, h: 0.0 };
        let mut seen = std::collections::BTreeSet::new();
        let mut cats = 0;
        for day in 0..3000u64 {
            let m = draw_day(3, day, &chain, mst, MarketOverride::default());
            mst = MarketState {
                regime: Some(m.regime),
                h: m.h,
            };
            let sk = draw(3, 7, day, &p, &st, &m, &SymbolOverride::default(), 0.015);
            assert!(sk.episode_day < sk.episode_len);
            assert!(sk.sigma_day > 0.0 && sk.sigma_day.is_finite());
            if sk.episode == PatternKind::BlowOff {
                assert_eq!(sk.episode_len, 1);
            }
            if let Some(c) = sk.catalyst {
                cats += 1;
                assert!((-1.0..=1.0).contains(&c.sentiment));
            }
            if st.episode.day >= st.episode.len && st.episode.len > 0 {
                assert_eq!(sk.episode_day, 0);
            }
            seen.insert(sk.episode);
            st = SymbolState {
                h: sk.h,
                episode: sk.carry_episode,
                ..st
            };
        }
        assert_eq!(seen.len(), 6, "{seen:?}");
        assert!((20..=75).contains(&cats), "catalysts {cats}");
    }
}
