//! Serde round trips of every core type and wire-shape checks (docs/03 §1).

use crate::samples as s;
use serde::{Serialize, de::DeserializeOwned};
use std::fmt::Debug;

fn rt<T: Serialize + DeserializeOwned + PartialEq + Debug>(x: &T) {
    let json = serde_json::to_string(x).expect("serialise");
    assert!(!json.contains("NaN"), "{json}");
    let back: T = serde_json::from_str(&json).unwrap_or_else(|e| panic!("deserialise {json}: {e}"));
    assert_eq!(&back, x, "{json}");
}

#[test]
fn every_type_round_trips() {
    rt(&s::symbol_info());
    rt(&s::universe());
    rt(&s::bar());
    rt(&s::quote());
    rt(&s::halt());
    rt(&s::catalyst(1));
    rt(&s::feature_set());
    rt(&s::evidence());
    rt(&s::candidate());
    rt(&s::prob());
    rt(&s::regime());
    rt(&s::vol());
    rt(&s::inference());
    rt(&s::outcome());
    rt(&s::plan());
    rt(&s::abstention());
    rt(&s::allocation());
    rt(&s::risk_decision());
    rt(&s::intent());
    rt(&s::order());
    rt(&s::fill());
    rt(&s::cash());
    rt(&s::ledger_entry());
    rt(&s::position());
    rt(&s::bucket_state());
    rt(&s::portfolio());
    rt(&s::trade());
    rt(&s::run_config());
    rt(&s::run_info());
    rt(&s::bucket_windows());
    rt(&s::day_type_posterior());
    rt(&s::resolution());
    rt(&s::group_stats());
    rt(&s::eval_summary());
    rt(&s::calibration_report());
    rt(&s::truth_report());
    rt(&s::backtest_report());
    rt(&s::truth_session());
    rt(&s::artha_config());
    let (scripts, splice) = s::market_scripts();
    rt(&splice);
    for sc in &scripts {
        rt(sc);
    }
    let mut market = crate::config::MarketConfig {
        scripts,
        future_splice: Some(splice),
        ..Default::default()
    };
    market.initial_regime = Some(crate::inference::RegimeState::Stress);
    rt(&market);
    rt(&crate::config::Policy::default());
    rt(&crate::config::StrategiesConfig::default());
    rt(&crate::config::SiddhiConfig::default());
    for ev in s::input_events_same_ts() {
        rt(&ev);
    }
    for c in s::commands() {
        rt(&c);
    }
    for ev in s::output_events() {
        rt(&ev);
    }
}

#[test]
fn enums_round_trip() {
    use crate::prelude::*;
    for k in [
        EntrySpec::Market,
        EntrySpec::Limit { px: 1.5 },
        EntrySpec::StopLimit {
            trigger: 2.0,
            limit: 2.1,
        },
    ] {
        rt(&k);
    }
    for k in [
        OrderKind::Market,
        OrderKind::Limit { px: 1.0 },
        OrderKind::Stop { px: 1.0 },
    ] {
        rt(&k);
    }
    for subj in [
        RiskSubject::Plan { plan: PlanId(1) },
        RiskSubject::Manual { symbol: SymbolId(2) },
        RiskSubject::Exit { symbol: SymbolId(3) },
    ] {
        rt(&subj);
    }
    rt(&KillState::Armed);
    for c in RiskCode::ALL {
        rt(&c);
    }
    for b in BucketId::ALL {
        rt(&b);
    }
    for t in Timeframe::ALL {
        rt(&t);
    }
}

#[test]
fn wire_shapes() {
    use crate::prelude::*;
    let v = serde_json::to_value(EntrySpec::Limit { px: 1.5 }).unwrap();
    assert_eq!(v, serde_json::json!({"type": "limit", "px": 1.5}));
    let v = serde_json::to_value(OrderKind::Market).unwrap();
    assert_eq!(v, serde_json::json!({"type": "market"}));
    let v = serde_json::to_value(RiskSubject::Plan { plan: PlanId(4) }).unwrap();
    assert_eq!(v, serde_json::json!({"type": "plan", "plan": 4}));
    let v = serde_json::to_value(s::fill()).unwrap();
    assert_eq!(v["fees"], serde_json::json!(0.2));
    assert_eq!(v["ts"], "2025-01-02T14:32:00.000Z");
    let ev = s::output_events()
        .into_iter()
        .find(|e| e.body.kind() == "kill_switch_changed")
        .unwrap();
    let v = serde_json::to_value(ev).unwrap();
    assert_eq!(
        v["body"],
        serde_json::json!({"type": "kill_switch_changed", "kill": {"type": "armed"}})
    );
    let v = serde_json::to_value(&s::output_events()[1]).unwrap();
    assert_eq!(v["body"]["type"], "regime_updated");
    assert_eq!(v["body"]["state"], "bull");
    let v = serde_json::to_value(&s::input_events_same_ts()[4]).unwrap();
    assert_eq!(v["type"], "minute_close");
    assert_eq!(v["bars"][0][0], 1);
    let v = serde_json::to_value(RejectCode::DollarVolumeLow).unwrap();
    assert_eq!(v, "dollar_volume_low");
}

#[test]
fn nan_in_optional_feature_is_null() {
    let mut fs = s::feature_set();
    fs.intraday.gap_pct = Some(f64::NAN);
    let json = serde_json::to_string(&fs).unwrap();
    assert!(json.contains("\"gap_pct\":null"));
    let back: crate::features::FeatureSet = serde_json::from_str(&json).unwrap();
    assert_eq!(back.intraday.gap_pct, None);
}

#[cfg(feature = "openapi")]
#[test]
fn openapi_schemas_use_wire_types() {
    use utoipa::PartialSchema;
    let ts = serde_json::to_value(crate::time::Ts::schema()).unwrap();
    assert_eq!(ts["type"], "string");
    assert_eq!(ts["format"], "date-time");
    let money = serde_json::to_value(crate::money::Money::schema()).unwrap();
    assert_eq!(money["type"], "number");
    let tf = serde_json::to_string(&crate::time::Timeframe::schema()).unwrap();
    assert!(tf.contains("\"1m\"") && tf.contains("\"1d\""), "{tf}");
    let body = serde_json::to_string(&crate::events::OutputBody::schema()).unwrap();
    assert!(body.contains("kill_switch_changed"), "{body}");
}
