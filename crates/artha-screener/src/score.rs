//! Score components (docs/06 §6.2) and tags (docs/06 §6.3).

use crate::config::ScreenerConfig;
use artha_core::prelude::*;

/// Trading days per year, for turning the annualised `ewma_vol` into a daily sigma.
const TRADING_DAYS: f64 = 252.0;

/// Clamped linear ramp: 0 at `lo`, 1 at `hi`, linear between, clamped outside. `hi < lo` gives a
/// falling ramp; `hi == lo` is a step at `hi`. Unitless.
pub fn ramp(x: f64, lo: f64, hi: f64) -> f64 {
    if (hi - lo).abs() < f64::EPSILON {
        return if x >= hi { 1.0 } else { 0.0 };
    }
    ((x - lo) / (hi - lo)).clamp(0.0, 1.0)
}

/// The daily sigma used by the score and tags, as a fraction (log-return standard deviation), with
/// the source: the volatility forecast's `sigma_day`, else the daily `ewma_vol / √252`.
pub fn sigma_day(fs: &FeatureSet, vol: Option<&VolForecast>) -> Option<(f64, &'static str)> {
    if let Some(s) = vol.map(|v| v.sigma_day).filter(|s| s.is_finite() && *s > 0.0) {
        return Some((s, "vol.sigma_day"));
    }
    fs.daily
        .ewma_vol
        .map(|v| v / TRADING_DAYS.sqrt())
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| (s, "daily.ewma_vol"))
}

/// True before `early_session_min` minutes of session, and outside the regular session.
pub fn is_early_session(cfg: &ScreenerConfig, fs: &FeatureSet) -> bool {
    fs.intraday
        .minute_of_session
        .is_none_or(|m| m < cfg.early_session_min)
}

/// The score 0..100 and its seven components as evidence, in the order of docs/06 §6.2.
///
/// Missing components drop out and the weights of the present ones are renormalised. Before
/// `early_session_min`, Movement uses `|gap_pct|` in place of `|ret_open|` and Structure drops out
/// (it has no pre-market equivalent), so the first scan does not rank on minutes of noise.
pub fn score(
    cfg: &ScreenerConfig,
    fs: &FeatureSet,
    vol: Option<&VolForecast>,
    recent_catalyst: bool,
) -> (f64, Vec<Evidence>) {
    let w = &cfg.weights;
    let id = &fs.intraday;
    let sigma = sigma_day(fs, vol);
    let per_sigma = |x: Option<f64>| match (x, sigma) {
        (Some(x), Some((s, _))) => Some(x.abs() / s),
        _ => None,
    };
    let early = is_early_session(cfg, fs);
    let sigma_note = sigma.map_or("no sigma_day", |(_, src)| src);

    let mut parts: Vec<(Evidence, Option<f64>)> = Vec::with_capacity(7);
    let mut push = |key: &str, value: Option<f64>, norm: Option<f64>, weight: f64, note: Option<&str>| {
        let mut e = Evidence::new(key, value, norm, weight);
        if let Some(n) = note {
            e = e.with_note(n);
        }
        let present = if e.missing { None } else { e.norm };
        parts.push((e, present));
    };

    let rvol = id.rvol_tod;
    push(
        "activity.rvol_tod",
        rvol,
        rvol.map(|x| ramp(x, 1.0, 4.0)),
        w.activity,
        None,
    );

    let (mv_key, mv) = if early {
        ("movement.gap_sigma", per_sigma(id.gap_pct))
    } else {
        ("movement.ret_open_sigma", per_sigma(id.ret_open))
    };
    let mv_note = if early {
        format!("early session; {sigma_note}")
    } else {
        sigma_note.to_string()
    };
    push(
        mv_key,
        mv,
        mv.map(|x| ramp(x, 0.5, 2.5)),
        w.movement,
        Some(&mv_note),
    );

    let atr = fs.daily.atr_pct;
    push(
        "range.atr_pct",
        atr,
        atr.map(|x| ramp(x, 0.015, 0.06)),
        w.range,
        None,
    );

    let liq = fs.daily.dollar_adv20.filter(|v| *v > 0.0).map(f64::log10);
    push(
        "liquidity.log10_dollar_adv20",
        liq,
        liq.map(|x| ramp(x, 6.7, 8.5)),
        w.liquidity,
        None,
    );

    let gap = per_sigma(id.gap_pct);
    push(
        "gap.gap_sigma",
        gap,
        gap.map(|x| ramp(x, 0.5, 3.0)),
        w.gap,
        Some(sigma_note),
    );

    if early {
        push(
            "structure.efficiency_30m",
            None,
            None,
            w.structure,
            Some("early session: not used"),
        );
    } else {
        let eff = id.efficiency_30m;
        push(
            "structure.efficiency_30m",
            eff,
            eff.map(|x| ramp(x, 0.2, 0.7)),
            w.structure,
            None,
        );
    }

    let cat = if recent_catalyst { 1.0 } else { 0.0 };
    push("catalyst.recent", Some(cat), Some(cat), w.catalyst, None);

    let (mut num, mut den) = (0.0, 0.0);
    for (e, norm) in &parts {
        if let Some(n) = norm {
            num += e.weight * n;
            den += e.weight;
        }
    }
    let score = if den > 0.0 {
        (100.0 * num / den).clamp(0.0, 100.0)
    } else {
        0.0
    };
    (score, parts.into_iter().map(|(e, _)| e).collect())
}

/// The tags of docs/06 §6.3, sorted in `Tag` order.
pub fn tags(
    cfg: &ScreenerConfig,
    fs: &FeatureSet,
    vol: Option<&VolForecast>,
    recent_catalyst: bool,
    pump: Option<&PumpRisk>,
) -> Vec<Tag> {
    let id = &fs.intraday;
    let sigma = sigma_day(fs, vol).map(|(s, _)| s);
    let mut out = Vec::new();
    if let (Some(g), Some(s)) = (id.gap_pct, sigma)
        && g.abs() >= cfg.gap_tag_sigma * s
    {
        out.push(if g > 0.0 { Tag::GapUp } else { Tag::GapDown });
    }
    if id.rvol_tod.is_some_and(|r| r >= cfg.high_rvol) {
        out.push(Tag::HighRvol);
    }
    if fs.daily.squeeze_on == Some(true) {
        out.push(Tag::Squeeze);
    }
    if let (Some(eff), Some(r), Some(s)) = (id.efficiency_30m, id.ret_open, sigma)
        && eff >= cfg.trend_day_efficiency
        && r.abs() >= cfg.trend_day_sigma * s
    {
        out.push(Tag::TrendDay);
    }
    if fs.daily.dist_high20.is_some_and(|d| d >= cfg.near_high_dist) {
        out.push(Tag::NearHigh);
    }
    if recent_catalyst {
        out.push(Tag::Catalyst);
    }
    if id.spread_bps.is_some_and(|s| s > cfg.max_spread_bps / 2.0) {
        out.push(Tag::Illiquid);
    }
    if pump.is_some_and(|p| p.score >= cfg.pump_tag) {
        out.push(Tag::PumpRisk);
    }
    out.sort_unstable();
    out
}
