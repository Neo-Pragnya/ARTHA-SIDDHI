//! Multi-day episode scores and probabilities (docs/07 §5).

use crate::ramp::{Component, ramp, weighted};
use artha_core::features::{DailyFeatures, IntradayFeatures};
use artha_core::inference::{DayTypePosterior, PatternHypothesis, PatternKind, Prob};
use artha_core::screener::Evidence;

/// Neutral's fixed score.
pub const NEUTRAL_SCORE: f64 = 0.35;
/// Softmax sharpness applied to the scores.
pub const SOFTMAX_GAIN: f64 = 4.0;
/// Sessions per year used to turn `hv20_cc` into a daily volatility.
const SESSIONS_PER_YEAR: f64 = 252.0;

/// The six episode hypotheses in `PatternKind::MULTIDAY` order (Rally, Selloff, BlowOff, Bottom,
/// Consolidation, Neutral) with `p = softmax(4·score)`, status `Uncalibrated`.
///
/// `daily` holds features as of the previous close; `intraday` and `day_type` today's evidence (only
/// `gap_pct` and the day-type probabilities are read; pass `None` before the first posterior).
/// `sigma_day` is today's session-open forecast (a fraction). Missing components drop out with the
/// weights renormalised and are marked in the evidence; an episode with every component missing scores 0.
/// Evidence lists each component (raw value, ramp value, renormalised weight), then `episode.score`.
pub fn episode_scores(
    daily: &DailyFeatures,
    intraday: &IntradayFeatures,
    day_type: Option<&DayTypePosterior>,
    sigma_day: f64,
) -> Vec<PatternHypothesis> {
    let d = daily;
    let hv = d
        .hv20_cc
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v / SESSIONS_PER_YEAR.sqrt());
    let z5 = ratio(d.ret_5d, hv.map(|h| h * 5f64.sqrt()));
    let z20 = ratio(d.ret_20d, hv.map(|h| h * 20f64.sqrt()));
    let above = match (d.close, d.sma20) {
        (Some(c), Some(s)) if c.is_finite() && s.is_finite() => Some(c > s),
        _ => None,
    };
    let below = match (d.close, d.sma20) {
        (Some(c), Some(s)) if c.is_finite() && s.is_finite() => Some(c < s),
        _ => None,
    };
    let sig = (sigma_day.is_finite() && sigma_day > 0.0).then_some(sigma_day);
    let gap_sigma = ratio(intraday.gap_pct, sig);
    let p = |k: usize| day_type.map(|post| post.probs[k].p);
    // PatternKind::INTRADAY order: SpikeFade, TrendUp, PlungeRecover, TrendDown, Range.
    let p_spike = p(0);
    let p_bottom_today = match (p(2), p(1)) {
        (Some(a), Some(b)) => Some((a + b).min(1.0)),
        _ => None,
    };
    let neg = |x: Option<f64>| x.map(|v| -v);
    let flag = |b: Option<bool>| b.map(|v| if v { 1.0 } else { 0.0 });
    let bbw_inv = d.bb_width_pctile.map(|v| 1.0 - v);
    let range_tightness = match (d.range10_pct, d.atr_pct) {
        (Some(r), Some(a)) if a > 0.0 => Some(1.5 - r / (a * 10f64.sqrt())),
        _ => None,
    };
    let adx_low = d.adx14.map(|a| 25.0 - a);

    let rally = [
        Component::new("daily.ret_5d_z", z5, ramp(z5, 0.5, 2.5), 0.35),
        Component::new("daily.up_streak", d.up_streak, ramp(d.up_streak, 1.0, 4.0), 0.15),
        Component::new(
            "daily.sma20_slope",
            d.sma20_slope,
            ramp(d.sma20_slope, 0.0, 1.5),
            0.20,
        ),
        Component::new("daily.close_above_sma20", flag(above), flag(above), 0.15),
        Component::new("daily.adx14", d.adx14, ramp(d.adx14, 18.0, 35.0), 0.15),
    ];
    let selloff = [
        Component::new("daily.ret_5d_z", z5, ramp(neg(z5), 0.5, 2.5), 0.35),
        Component::new(
            "daily.down_streak",
            d.down_streak,
            ramp(d.down_streak, 1.0, 4.0),
            0.15,
        ),
        Component::new(
            "daily.sma20_slope",
            d.sma20_slope,
            ramp(neg(d.sma20_slope), 0.0, 1.5),
            0.20,
        ),
        Component::new("daily.close_below_sma20", flag(below), flag(below), 0.15),
        Component::new("daily.adx14", d.adx14, ramp(d.adx14, 18.0, 35.0), 0.15),
    ];
    let blow_off = [
        Component::new("daily.ret_20d_z", z20, ramp(z20, 1.5, 4.0), 0.30),
        Component::new("daily.up_streak", d.up_streak, ramp(d.up_streak, 3.0, 6.0), 0.15),
        Component::new(
            "daily.dist_high20",
            d.dist_high20,
            ramp(d.dist_high20, -0.03, 0.0),
            0.10,
        ),
        Component::new("intraday.gap_sigma", gap_sigma, ramp(gap_sigma, 0.5, 2.0), 0.15),
        Component::new("day_type.p_spike_fade", p_spike, p_spike, 0.30),
    ];
    let bottom = [
        Component::new("daily.ret_20d_z", z20, ramp(neg(z20), 1.0, 3.0), 0.30),
        Component::new(
            "daily.ret_5d_z",
            z5,
            ramp(neg(z5), -0.5, 0.5).map(|v| 1.0 - v),
            0.20,
        ),
        Component::new("daily.bb_pctb", d.bb_pctb, ramp(d.bb_pctb, 0.1, 0.5), 0.20),
        Component::new(
            "day_type.p_plunge_recover_plus_trend_up",
            p_bottom_today,
            p_bottom_today,
            0.30,
        ),
    ];
    let consolidation = [
        Component::new(
            "daily.bb_width_pctile",
            d.bb_width_pctile,
            ramp(bbw_inv, 0.5, 0.9),
            0.35,
        ),
        Component::new("daily.squeeze_on", flag(d.squeeze_on), flag(d.squeeze_on), 0.20),
        Component::new(
            "daily.range10_tightness",
            range_tightness,
            ramp(range_tightness, 0.0, 1.0),
            0.25,
        ),
        Component::new("daily.adx14", d.adx14, ramp(adx_low, 0.0, 12.0), 0.20),
    ];

    let mut scored: Vec<(PatternKind, f64, Vec<Evidence>)> = [
        (PatternKind::Rally, &rally[..]),
        (PatternKind::Selloff, &selloff[..]),
        (PatternKind::BlowOff, &blow_off[..]),
        (PatternKind::Bottom, &bottom[..]),
        (PatternKind::Consolidation, &consolidation[..]),
    ]
    .into_iter()
    .map(|(kind, cs)| {
        let (score, mut ev) = weighted(cs);
        let s = score.unwrap_or(0.0);
        let mut e = Evidence::info("episode.score", Some(s));
        if score.is_none() {
            e = e.with_note("every component missing");
        }
        ev.push(e);
        (kind, s, ev)
    })
    .collect();
    scored.push((
        PatternKind::Neutral,
        NEUTRAL_SCORE,
        vec![Evidence::info("episode.score", Some(NEUTRAL_SCORE)).with_note("fixed")],
    ));

    let max = scored
        .iter()
        .map(|s| SOFTMAX_GAIN * s.1)
        .fold(f64::NEG_INFINITY, f64::max);
    let exps: Vec<f64> = scored.iter().map(|s| (SOFTMAX_GAIN * s.1 - max).exp()).collect();
    let z: f64 = exps.iter().sum();
    scored
        .into_iter()
        .zip(exps)
        .map(|((kind, _, evidence), e)| PatternHypothesis {
            kind,
            prob: Prob::uncalibrated(e / z),
            evidence,
        })
        .collect()
}

fn ratio(num: Option<f64>, den: Option<f64>) -> Option<f64> {
    match (num, den) {
        (Some(n), Some(d)) if n.is_finite() && d.is_finite() && d != 0.0 => Some(n / d),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rally_daily() -> DailyFeatures {
        DailyFeatures {
            close: Some(110.0),
            sma20: Some(100.0),
            ret_5d: Some(0.12),
            ret_20d: Some(0.10),
            hv20_cc: Some(0.30),
            up_streak: Some(4.0),
            down_streak: Some(0.0),
            sma20_slope: Some(1.5),
            adx14: Some(35.0),
            ..DailyFeatures::default()
        }
    }

    #[test]
    fn rally_features_favour_rally() {
        let hs = episode_scores(&rally_daily(), &IntradayFeatures::default(), None, 0.02);
        assert_eq!(hs.len(), 6);
        let kinds: Vec<PatternKind> = hs.iter().map(|h| h.kind).collect();
        assert_eq!(kinds, PatternKind::MULTIDAY.to_vec());
        let sum: f64 = hs.iter().map(|h| h.prob.p).sum();
        assert!((sum - 1.0).abs() < 1e-12);
        let best = hs.iter().max_by(|a, b| a.prob.p.total_cmp(&b.prob.p)).unwrap();
        assert_eq!(best.kind, PatternKind::Rally);
        // ret_5d z = 0.12 / (0.3/√252·√5) ≈ 2.84 → ramp 1; every Rally component saturates.
        let score = hs[0]
            .evidence
            .iter()
            .find(|e| e.key == "episode.score")
            .unwrap()
            .value
            .unwrap();
        assert!((score - 1.0).abs() < 1e-12);
    }

    #[test]
    fn empty_features_give_neutral_and_mark_missing() {
        let hs = episode_scores(
            &DailyFeatures::default(),
            &IntradayFeatures::default(),
            None,
            f64::NAN,
        );
        let best = hs.iter().max_by(|a, b| a.prob.p.total_cmp(&b.prob.p)).unwrap();
        assert_eq!(best.kind, PatternKind::Neutral);
        assert!(
            hs[0]
                .evidence
                .iter()
                .filter(|e| e.key != "episode.score")
                .all(|e| e.missing)
        );
    }

    #[test]
    fn mirror_and_day_type_components() {
        let mut d = rally_daily();
        d.close = Some(90.0);
        d.ret_5d = Some(-0.12);
        d.down_streak = Some(4.0);
        d.up_streak = Some(0.0);
        d.sma20_slope = Some(-1.5);
        let hs = episode_scores(&d, &IntradayFeatures::default(), None, 0.02);
        let best = hs.iter().max_by(|a, b| a.prob.p.total_cmp(&b.prob.p)).unwrap();
        assert_eq!(best.kind, PatternKind::Selloff);

        let f = crate::filter::DayTypeFilter::replay(0.85, 0.02, 10.0, &[(5, 10.4), (10, 10.3)]);
        let post = f.posterior(&[0.2; 5], 1.5, artha_core::time::Ts(0));
        let hs = episode_scores(
            &DailyFeatures::default(),
            &IntradayFeatures::default(),
            Some(&post),
            0.02,
        );
        let e = hs[2]
            .evidence
            .iter()
            .find(|e| e.key == "day_type.p_spike_fade")
            .unwrap();
        assert_eq!(e.norm, Some(post.probs[0].p));
        assert!(
            (e.weight - 1.0).abs() < 1e-12,
            "only present component carries all the weight"
        );
    }
}
