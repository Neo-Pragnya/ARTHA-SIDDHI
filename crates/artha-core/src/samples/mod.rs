//! Small builders of every core type, for tests here and in other crates (feature `samples`).
#![allow(clippy::missing_panics_doc, clippy::expect_used, clippy::unwrap_used)]

use crate::config::{ArthaConfig, FutureSplice, Script};
use crate::config::{BucketWindow, MarketConfig, Policy, ScreenerConfig, SiddhiConfig, StrategiesConfig};
use crate::eval::{
    AbstainCount, BacktestReport, CalibrationReport, Confusion, EquityBandPoint, EvalSummary, FirstConfident,
    FirstConfidentAt, GroupSet, GroupStats, Interval, PlansByDayType, ReliabilityBin, RiskCodeCount,
    SYNTHETIC_NOTICE, SeedResult, Spread, StatusCount, StrategyBrier, TimedScore, TruthReport,
};
use crate::events::{Command, InputEvent, OutputBody, OutputEvent};
use crate::features::{DataQuality, FeatureSet};
use crate::ids::{DecisionId, EventSeq, FillId, IntentId, OrderId, PlanId, RunId, SymbolId, TradeId};
use crate::inference::{
    CalibrationStatus, DayTypePosterior, InferenceResult, MarketRegime, OutcomeEstimate, OutcomeMethod,
    PatternHypothesis, PatternKind, Prob, RegimeState, TemplateFit, VolForecast, VolMethod,
};
use crate::ledger::{
    BucketState, CashState, KillState, LedgerEntry, LedgerKind, PortfolioSnapshot, Position, SettlementDue,
};
use crate::market::{
    Archetype, Bar, CatalystItem, CatalystKind, Halt, HaltCode, Quote, Sector, SymbolInfo, Universe,
};
use crate::money::Money;
use crate::order::{Fill, Order, OrderIntent, OrderKind, OrderRole, OrderSide, OrderStatus, Tif};
use crate::plan::{AbstainCode, Abstention, EntrySpec, PlanStatus, Side, StrategyRef, Target, TradePlan};
use crate::risk::{AllocationDecision, RiskCheck, RiskCode, RiskDecision, RiskSubject, SizingBound};
use crate::run::{Environment, RunConfig, RunInfo, RunMode, RunStatus};
use crate::screener::{Evidence, PumpRisk, RejectCode, ScreenerCandidate, Tag};
use crate::time::{BucketId, Session, TradingDay, Ts};
use crate::trade::{ExitReason, PlanResolution, ShadowOutcome, Trade};
use crate::truth::{TruthSession, TruthSymbolDay};

/// 2025-01-02 14:31:00 UTC (09:31 ET).
pub fn ts() -> Ts {
    Ts(1_735_828_260_000)
}

/// 2025-01-02.
pub fn day() -> TradingDay {
    TradingDay::from_ymd(2025, 1, 2).expect("valid date")
}

/// A symbol.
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

/// A two-symbol universe with the benchmark at id 0.
pub fn universe() -> Universe {
    let bench = SymbolInfo {
        id: SymbolId(0),
        ticker: "ZMKT".into(),
        name: "Synthetic market".into(),
        sector: Sector::Financials,
        archetype: Archetype::IndexEtf,
        is_benchmark: true,
        ..symbol_info()
    };
    Universe {
        symbols: vec![bench, symbol_info()],
        benchmark: SymbolId(0),
    }
}

/// A valid regular-session bar.
pub fn bar() -> Bar {
    Bar {
        ts: ts(),
        o: 10.2,
        h: 11.0,
        l: 10.0,
        c: 10.5,
        v: 1000.0,
        vwap: 10.4,
        n: 12,
        session: Session::Regular,
    }
}

/// A quote with a 2-cent spread around 10.50.
pub fn quote() -> Quote {
    Quote {
        ts: ts(),
        bid: 10.49,
        ask: 10.51,
        bid_sz: 300.0,
        ask_sz: 200.0,
    }
}

/// An open halt.
pub fn halt() -> Halt {
    Halt {
        symbol: SymbolId(1),
        start: ts(),
        end: None,
        code: HaltCode::Volatility,
    }
}

/// A catalyst item.
pub fn catalyst(symbol: u32) -> CatalystItem {
    CatalystItem {
        id: 9,
        symbol: SymbolId(symbol),
        ts: ts(),
        kind: CatalystKind::Earnings,
        headline: "Synthetic earnings beat".into(),
        credibility: 0.8,
        sentiment: 0.4,
    }
}

/// A feature set with a few values present.
pub fn feature_set() -> FeatureSet {
    let mut fs = FeatureSet::empty(SymbolId(1), ts());
    fs.intraday.last = Some(10.5);
    fs.intraday.minute_of_session = Some(1);
    fs.daily.squeeze_on = Some(false);
    fs.daily.sessions = 61;
    fs.quality = DataQuality {
        stale: false,
        bars_missing_today: 0,
        warm: true,
        halted: false,
        last_bar: ts(),
    };
    fs
}

/// Evidence with a value.
pub fn evidence() -> Evidence {
    Evidence::new("intraday.rvol_tod", Some(2.5), Some(0.5), 0.25).with_note("sample")
}

/// An eligible screener candidate.
pub fn candidate() -> ScreenerCandidate {
    ScreenerCandidate {
        symbol: SymbolId(1),
        as_of: ts(),
        eligible: false,
        rejections: vec![RejectCode::SpreadWide],
        score: 62.5,
        rank: None,
        tags: vec![Tag::HighRvol, Tag::GapUp],
        components: vec![evidence(), Evidence::info("daily.atr_pct", None)],
        pump_risk: Some(PumpRisk {
            score: 12.0,
            confidence: 0.5,
            evidence: vec![evidence()],
        }),
    }
}

/// A calibrated probability.
pub fn prob() -> Prob {
    Prob {
        p: 0.55,
        raw: 0.6,
        lo: 0.45,
        hi: 0.65,
        status: CalibrationStatus::Shrunk,
        n: 40,
    }
}

/// A market regime.
pub fn regime() -> MarketRegime {
    MarketRegime {
        as_of: ts(),
        probs: [0.5, 0.25, 0.125, 0.125],
        state: RegimeState::Bull,
        model_version: 1,
        warm: true,
    }
}

/// A volatility forecast.
pub fn vol() -> VolForecast {
    VolForecast {
        sigma_day: 0.02,
        sigma_rem: 0.018,
        sigma_min: 0.001,
        ewma: Some(0.3),
        har: None,
        method: VolMethod::Blend,
    }
}

/// An inference result.
pub fn inference() -> InferenceResult {
    let hyp = |kind| PatternHypothesis {
        kind,
        prob: prob(),
        evidence: vec![evidence()],
    };
    InferenceResult {
        symbol: SymbolId(1),
        as_of: ts(),
        regime: regime(),
        intraday: vec![hyp(PatternKind::TrendUp)],
        multiday: vec![hyp(PatternKind::Rally)],
        vol: vol(),
        abstain: Some(AbstainCode::LowConfidence),
        model_version: 1,
    }
}

/// An outcome estimate.
pub fn outcome() -> OutcomeEstimate {
    OutcomeEstimate {
        horizon_min: 60,
        p_target: prob(),
        p_stop: 0.3,
        p_timeout: 0.1,
        exp_r_gross: 0.4,
        exp_r_net: 0.35,
        exp_r_net_lo: 0.1,
        r2_net_lo: 1.2,
        r_quantiles: [-1.0, -0.5, 0.25, 1.0, 2.0],
        mae_r_q50: 0.4,
        mae_r_q95: 0.95,
        method: OutcomeMethod::Analytic,
        n_paths: 0,
        drift_used: 0.0,
        sigma_used: 0.001,
        p_entry: None,
    }
}

/// A strategy reference.
pub fn strategy() -> StrategyRef {
    StrategyRef {
        id: "orb_breakout".into(),
        version: 1,
    }
}

/// A trade plan.
pub fn plan() -> TradePlan {
    TradePlan {
        id: PlanId(1),
        symbol: SymbolId(1),
        created: ts(),
        strategy: strategy(),
        bucket: BucketId::Open,
        side: Side::Long,
        thesis: PatternKind::TrendUp,
        entry: EntrySpec::StopLimit {
            trigger: 10.6,
            limit: 10.65,
        },
        ref_px: 10.5,
        stop_px: 10.2,
        targets: vec![Target { px: 11.0, frac: 0.5 }, Target { px: 11.4, frac: 0.5 }],
        expiry: ts().plus_minutes(15),
        time_stop: ts().plus_minutes(90),
        r_per_share: 0.4,
        est_cost_per_share: 0.02,
        outcome: outcome(),
        invalidation: vec!["close_below_vwap_2bars".into()],
        evidence: vec![evidence()],
        status: PlanStatus::Proposed,
        shadow_reason: None,
    }
}

/// An abstention.
pub fn abstention() -> Abstention {
    Abstention {
        symbol: SymbolId(1),
        as_of: ts(),
        strategy: strategy(),
        code: AbstainCode::NoSetup,
        detail: vec![],
        plan: None,
    }
}

/// An allocation decision.
pub fn allocation() -> AllocationDecision {
    AllocationDecision {
        plan: PlanId(1),
        as_of: ts(),
        rank: 1,
        utility: 0.1,
        qty: 100,
        notional: Money::notional(10.6, 100),
        risk: Money::from_dollars(42.0),
        binding: SizingBound::Risk,
        qty_by_risk: 100,
        qty_by_cash: 900,
        qty_by_position_cap: 400,
        qty_by_liquidity: 1000,
        qty_by_bucket: 300,
        kelly_scale: 0.5,
    }
}

/// A risk decision that failed one check.
pub fn risk_decision() -> RiskDecision {
    RiskDecision {
        id: DecisionId(1),
        subject: RiskSubject::Plan { plan: PlanId(1) },
        as_of: ts(),
        approved: false,
        checks: vec![
            RiskCheck {
                code: RiskCode::KillSwitch,
                passed: true,
                value: 0.0,
                limit: 0.0,
                binding: None,
            },
            RiskCheck {
                code: RiskCode::SpreadWide,
                passed: false,
                value: 30.0,
                limit: 25.0,
                binding: None,
            },
        ],
        policy_version: 1,
        client_ref: None,
    }
}

/// An entry order intent.
pub fn intent() -> OrderIntent {
    OrderIntent {
        id: IntentId(1),
        key: "run_aaaaaaaaaaab:1:entry:1".into(),
        plan: Some(PlanId(1)),
        decision: DecisionId(1),
        symbol: SymbolId(1),
        side: OrderSide::Buy,
        qty: 100,
        kind: OrderKind::StopLimit {
            stop: 10.6,
            limit: 10.65,
        },
        tif: Tif::Day,
        role: OrderRole::Entry,
        parent: None,
        oco: Some(3),
        env: Environment::Paper,
        created: ts(),
        client_ref: None,
    }
}

/// A partly filled order.
pub fn order() -> Order {
    Order {
        id: OrderId(1),
        intent: intent(),
        status: OrderStatus::PartiallyFilled,
        filled_qty: 40,
        avg_px: 10.61,
        created: ts(),
        updated: ts().plus_minutes(1),
        reason: None,
    }
}

/// A fill.
pub fn fill() -> Fill {
    Fill {
        id: FillId(1),
        order: OrderId(1),
        symbol: SymbolId(1),
        side: OrderSide::Buy,
        qty: 40,
        px: 10.61,
        fees: Money::from_dollars(0.2),
        ts: ts().plus_minutes(1),
        ref_px: 10.6,
        slippage_bps: 9.43,
    }
}

mod reports;
mod trading;

pub use reports::*;
pub use trading::*;
