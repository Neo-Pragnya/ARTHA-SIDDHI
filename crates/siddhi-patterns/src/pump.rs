//! Pump-pattern risk, Phase 1 subset (docs/06 §6.4). A risk score from price and volume only — never
//! an assertion that anyone is manipulating a market.

use crate::ramp::{Component, ramp, weighted};
use artha_core::features::FeatureSet;
use artha_core::market::SymbolInfo;
use artha_core::screener::{Evidence, PumpRisk};

/// Confidence of the Phase 1 score (the promotion and catalyst-gap groups are absent).
pub const PHASE1_CONFIDENCE: f64 = 0.5;

/// Pump-pattern risk 0..100 for one symbol: `100 × S × A^0.5`, with susceptibility `S` the mean of
/// ramps on price (last, else the daily close; $10 → $1), log10 float (8.0 → 6.7) and log10 20-session
/// dollar volume (7.5 → 5.5), and anomaly `A` the mean of ramps on `rvol_tod` (3 → 12), `ret_z`
/// (2.5 → 6), `ret_5d` (0.3 → 1.2), `vwap_dist_atr` (2 → 5) and `float_rotation_5d` (0.5 → 3).
/// Missing inputs drop out of their group's mean and are marked; a group with no input counts as 0.
/// Evidence: every input (`pump.*`, renormalised weight within its group), then `pump.susceptibility`
/// and `pump.anomaly`.
pub fn pump_risk(info: &SymbolInfo, f: &FeatureSet) -> PumpRisk {
    let price = f
        .intraday
        .last
        .or(f.daily.close)
        .filter(|p| p.is_finite() && *p > 0.0);
    let log_float =
        (info.float_shares.is_finite() && info.float_shares > 0.0).then(|| info.float_shares.log10());
    let log_dadv = f
        .daily
        .dollar_adv20
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(f64::log10);
    let susceptibility = [
        Component::new("pump.price", price, ramp(price, 10.0, 1.0), 1.0),
        Component::new("pump.log10_float", log_float, ramp(log_float, 8.0, 6.7), 1.0),
        Component::new("pump.log10_dollar_adv20", log_dadv, ramp(log_dadv, 7.5, 5.5), 1.0),
    ];
    let intra = &f.intraday;
    let daily = &f.daily;
    let anomaly = [
        Component::new(
            "pump.rvol_tod",
            intra.rvol_tod,
            ramp(intra.rvol_tod, 3.0, 12.0),
            1.0,
        ),
        Component::new("pump.ret_z", daily.ret_z, ramp(daily.ret_z, 2.5, 6.0), 1.0),
        Component::new("pump.ret_5d", daily.ret_5d, ramp(daily.ret_5d, 0.3, 1.2), 1.0),
        Component::new(
            "pump.vwap_dist_atr",
            intra.vwap_dist_atr,
            ramp(intra.vwap_dist_atr, 2.0, 5.0),
            1.0,
        ),
        Component::new(
            "pump.float_rotation_5d",
            daily.float_rotation_5d,
            ramp(daily.float_rotation_5d, 0.5, 3.0),
            1.0,
        ),
    ];
    let (sus, mut evidence) = weighted(&susceptibility);
    let (anom, ev_a) = weighted(&anomaly);
    evidence.extend(ev_a);
    evidence.push(Evidence::info("pump.susceptibility", sus));
    evidence.push(Evidence::info("pump.anomaly", anom));
    let score = 100.0 * sus.unwrap_or(0.0) * anom.unwrap_or(0.0).sqrt();
    PumpRisk {
        score: score.clamp(0.0, 100.0),
        confidence: PHASE1_CONFIDENCE,
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::ids::SymbolId;
    use artha_core::market::Archetype;
    use artha_core::market::Sector;
    use artha_core::time::Ts;

    /// Local test builders (the core `samples` feature does not pass clippy -D warnings yet).
    mod samples {
        use super::*;
        pub fn ts() -> Ts {
            Ts(1_735_828_260_000)
        }
        pub fn symbol_info() -> SymbolInfo {
            SymbolInfo {
                id: SymbolId(1),
                ticker: "ZABC".into(),
                name: "Zabc Industries".into(),
                sector: Sector::Industrials,
                archetype: Archetype::SmallCap,
                float_shares: 4.0e7,
                shares_out: 5.0e7,
                tick: 0.01,
                is_benchmark: false,
            }
        }
    }

    fn pump_like() -> (SymbolInfo, FeatureSet) {
        let info = SymbolInfo {
            archetype: Archetype::NanoCap,
            float_shares: 5.0e6,
            ..samples::symbol_info()
        };
        let mut f = FeatureSet::empty(info.id, samples::ts());
        f.intraday.last = Some(2.10);
        f.intraday.rvol_tod = Some(10.0);
        f.intraday.vwap_dist_atr = Some(4.0);
        f.daily.close = Some(1.60);
        f.daily.dollar_adv20 = Some(1.0e6);
        f.daily.ret_z = Some(5.0);
        f.daily.ret_5d = Some(0.9);
        f.daily.float_rotation_5d = Some(2.5);
        (info, f)
    }

    #[test]
    fn pump_like_symbol_scores_high() {
        let (info, f) = pump_like();
        let r = pump_risk(&info, &f);
        assert!(r.score >= 60.0, "score {}", r.score);
        assert_eq!(r.confidence, 0.5);
        assert!(r.evidence.iter().all(|e| !e.missing));
    }

    #[test]
    fn large_cap_scores_low() {
        let info = SymbolInfo {
            archetype: Archetype::LargeCap,
            float_shares: 2.0e9,
            ..samples::symbol_info()
        };
        let mut f = FeatureSet::empty(info.id, samples::ts());
        f.intraday.last = Some(180.0);
        f.intraday.rvol_tod = Some(1.3);
        f.intraday.vwap_dist_atr = Some(0.8);
        f.daily.dollar_adv20 = Some(4.0e9);
        f.daily.ret_z = Some(1.2);
        f.daily.ret_5d = Some(0.03);
        f.daily.float_rotation_5d = Some(0.04);
        let r = pump_risk(&info, &f);
        assert!(r.score <= 10.0, "score {}", r.score);
    }

    #[test]
    fn large_cap_with_an_anomalous_day_still_scores_low() {
        // Susceptibility is zero for a $180 name with a 2e9 float, so even a wild day stays at 0.
        let (_, mut f) = pump_like();
        f.intraday.last = Some(180.0);
        f.daily.dollar_adv20 = Some(4.0e9);
        let info = SymbolInfo {
            float_shares: 2.0e9,
            ..samples::symbol_info()
        };
        assert_eq!(pump_risk(&info, &f).score, 0.0);
    }

    #[test]
    fn missing_inputs_are_marked_and_drop_out() {
        let (info, mut f) = pump_like();
        f.daily.ret_z = None;
        let r = pump_risk(&info, &f);
        let e = r.evidence.iter().find(|e| e.key == "pump.ret_z").unwrap();
        assert!(e.missing && e.weight == 0.0);
        assert!(r.score > 0.0);
        let empty = FeatureSet::empty(info.id, samples::ts());
        let r = pump_risk(
            &SymbolInfo {
                float_shares: 0.0,
                ..info
            },
            &empty,
        );
        assert_eq!(r.score, 0.0);
    }
}
