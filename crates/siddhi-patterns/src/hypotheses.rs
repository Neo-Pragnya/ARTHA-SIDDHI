//! Day-type prior and the five intraday `PatternHypothesis` built from a posterior (docs/07 §4.3).

use artha_core::features::IntradayFeatures;
use artha_core::inference::{DayTypePosterior, PatternHypothesis, PatternKind};
use artha_core::screener::Evidence;

/// Pseudo-count added to each class when estimating the prior (docs/07 §4.3).
pub const PRIOR_PSEUDO_COUNT: f64 = 5.0;

/// Day-type prior from retrospective label counts (in `PatternKind::INTRADAY` order) over the last
/// `day_prior_sessions` sessions across the universe, with [`PRIOR_PSEUDO_COUNT`] per class; sums to 1.
pub fn day_type_prior(label_counts: &[u32; 5]) -> [f64; 5] {
    let raw = label_counts.map(|c| f64::from(c) + PRIOR_PSEUDO_COUNT);
    let s: f64 = raw.iter().sum();
    raw.map(|r| r / s)
}

/// The five intraday hypotheses in `PatternKind::INTRADAY` order: probability from the posterior, then
/// evidence — the best template's parameters and log likelihood ratio, then the supporting features
/// (all informational, weight 0). `sigma_day` is the session-open forecast (a fraction) used to express
/// `ret_open` in units of `sigma_day`.
pub fn day_type_hypotheses(
    post: &DayTypePosterior,
    intraday: &IntradayFeatures,
    sigma_day: f64,
) -> Vec<PatternHypothesis> {
    PatternKind::INTRADAY
        .iter()
        .enumerate()
        .map(|(k, kind)| {
            let mut evidence = Vec::new();
            if let Some(fit) = post.best.iter().find(|f| f.kind == *kind) {
                if *kind != PatternKind::Range {
                    evidence.push(Evidence::info("template.amplitude", Some(fit.amplitude)));
                }
                if let Some(v) = fit.peak_tau {
                    evidence.push(Evidence::info("template.peak_tau", Some(v)));
                }
                if let Some(v) = fit.width {
                    evidence.push(Evidence::info("template.width", Some(v)));
                }
                if let Some(v) = fit.retrace {
                    evidence.push(Evidence::info("template.retrace", Some(v)));
                }
                evidence.push(Evidence::info("template.llr", Some(fit.llr)));
            }
            evidence.extend(supporting(*kind, intraday, sigma_day));
            PatternHypothesis {
                kind: *kind,
                prob: post.probs[k],
                evidence,
            }
        })
        .collect()
}

fn supporting(kind: PatternKind, f: &IntradayFeatures, sigma_day: f64) -> Vec<Evidence> {
    let ret_sigma = if sigma_day.is_finite() && sigma_day > 0.0 {
        f.ret_open.map(|r| r / sigma_day)
    } else {
        None
    };
    let mut ev = vec![
        Evidence::info("intraday.ret_open_sigma", ret_sigma),
        Evidence::info("intraday.range_pos", f.range_pos),
    ];
    match kind {
        PatternKind::SpikeFade | PatternKind::TrendUp => {
            ev.push(Evidence::info("intraday.hod_age_min", f.hod_age_min));
        }
        PatternKind::PlungeRecover | PatternKind::TrendDown => {
            ev.push(Evidence::info("intraday.lod_age_min", f.lod_age_min));
        }
        _ => {
            ev.push(Evidence::info("intraday.hod_age_min", f.hod_age_min));
            ev.push(Evidence::info("intraday.lod_age_min", f.lod_age_min));
        }
    }
    ev.extend([
        Evidence::info("intraday.vwap_dist_atr", f.vwap_dist_atr),
        Evidence::info("intraday.above_vwap_frac", f.above_vwap_frac),
        Evidence::info("intraday.efficiency_30m", f.efficiency_30m),
        Evidence::info("intraday.rvol_tod", f.rvol_tod),
    ]);
    ev
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::DayTypeFilter;
    use artha_core::time::Ts;

    #[test]
    fn prior_uses_pseudo_counts() {
        let p = day_type_prior(&[0, 0, 0, 0, 0]);
        assert!(p.iter().all(|x| (x - 0.2).abs() < 1e-12));
        let p = day_type_prior(&[5, 15, 5, 15, 60]);
        assert!((p[4] - 65.0 / 125.0).abs() < 1e-12);
        assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn hypotheses_carry_template_and_feature_evidence() {
        let f = DayTypeFilter::replay(0.85, 0.02, 10.0, &[(5, 10.05), (10, 10.1)]);
        let post = f.posterior(&[0.2; 5], 1.5, Ts(0));
        let feats = IntradayFeatures {
            ret_open: Some(0.01),
            ..IntradayFeatures::default()
        };
        let hs = day_type_hypotheses(&post, &feats, 0.02);
        assert_eq!(hs.len(), 5);
        assert_eq!(hs[0].kind, PatternKind::SpikeFade);
        let keys: Vec<&str> = hs[0].evidence.iter().map(|e| e.key.as_str()).collect();
        assert!(keys.starts_with(&["template.amplitude", "template.peak_tau", "template.width"]));
        let r = hs[0]
            .evidence
            .iter()
            .find(|e| e.key == "intraday.ret_open_sigma")
            .unwrap();
        assert_eq!(r.value, Some(0.5));
        assert!(hs.iter().all(|h| h.evidence.iter().all(|e| e.weight == 0.0)));
        assert!(hs[4].evidence.iter().all(|e| e.key != "template.amplitude"));
    }
}
