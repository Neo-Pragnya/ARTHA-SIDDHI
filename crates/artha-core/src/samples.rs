//! Small builders of every core type, for tests here and in other crates (feature `samples`).
#![allow(clippy::missing_panics_doc)]

use crate::config::{BucketWindow, MarketConfig, Policy, SiddhiConfig, StrategiesConfig};
use crate::eval::EvalSummary;
use crate::events::{Command, InputEvent, OutputBody, OutputEvent};
use crate::features::{DataQuality, FeatureSet};
use crate::ids::{DecisionId, EventSeq, FillId, IntentId, OrderId, PlanId, RunId, SymbolId, TradeId};
use crate::inference::{
    CalibrationStatus, InferenceResult, MarketRegime, OutcomeEstimate, OutcomeMethod, PatternHypothesis,
    PatternKind, Prob, RegimeState, VolForecast, VolMethod,
};
use crate::ledger::{
    BucketState, CashState, KillState, LedgerEntry, LedgerKind, PortfolioSnapshot, Position,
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
use crate::trade::{ExitReason, Trade};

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
        r_quantiles: [-1.0, -0.5, 0.25, 1.0, 2.0],
        mae_r_q50: 0.4,
        mae_r_q95: 0.95,
        method: OutcomeMethod::Analytic,
        n_paths: 0,
        drift_used: 0.0,
        sigma_used: 0.001,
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
            },
            RiskCheck {
                code: RiskCode::SpreadWide,
                passed: false,
                value: 30.0,
                limit: 25.0,
            },
        ],
        policy_version: 1,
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

/// A cash state.
pub fn cash() -> CashState {
    CashState {
        settled: Money::from_dollars(99_000.0),
        unsettled: Money::from_dollars(500.0),
        reserved: Money::ZERO,
    }
}

/// A ledger entry.
pub fn ledger_entry() -> LedgerEntry {
    LedgerEntry {
        seq: 2,
        ts: ts(),
        kind: LedgerKind::Sell,
        symbol: Some(SymbolId(1)),
        fill: Some(FillId(1)),
        order: Some(OrderId(1)),
        d_settled: Money::ZERO,
        d_unsettled: Money::from_dollars(500.0),
        d_reserved: Money::ZERO,
        after: cash(),
        settles_on: Some(day().succ()),
    }
}

/// An open position.
pub fn position() -> Position {
    Position {
        symbol: SymbolId(1),
        qty: 40,
        avg_px: 10.61,
        cost: Money::notional(10.61, 40),
        opened: ts(),
        plan: Some(PlanId(1)),
        bucket: BucketId::Open,
        stop_px: Some(10.2),
        last_px: 10.7,
        unrealized: Money::from_dollars(3.6),
        realized: Money::ZERO,
        mfe_px: 10.8,
        mae_px: 10.55,
    }
}

/// A bucket state.
pub fn bucket_state() -> BucketState {
    BucketState {
        id: BucketId::Open,
        enabled: true,
        weight: 0.25,
        envelope: Money::from_dollars(25_000.0),
        used: Money::notional(10.61, 40),
        reserved: Money::ZERO,
        open_risk: Money::from_dollars(16.0),
        realized_day: Money::ZERO,
    }
}

/// A portfolio snapshot with the kill switch engaged.
pub fn portfolio() -> PortfolioSnapshot {
    PortfolioSnapshot {
        as_of: ts(),
        cash: cash(),
        equity: Money::from_dollars(99_928.0),
        gross_exposure: Money::from_dollars(428.0),
        day_pnl: Money::from_dollars(-72.0),
        realized_day: Money::ZERO,
        unrealized: Money::from_dollars(3.6),
        peak_equity: Money::from_dollars(100_000.0),
        drawdown: 0.00072,
        open_positions: 1,
        open_risk: Money::from_dollars(16.0),
        buckets: vec![bucket_state()],
        kill: KillState::Engaged {
            reason: "manual".into(),
            at: ts(),
        },
    }
}

/// A closed trade.
pub fn trade() -> Trade {
    Trade {
        id: TradeId(1),
        plan: Some(PlanId(1)),
        symbol: SymbolId(1),
        strategy: Some(strategy()),
        bucket: BucketId::Open,
        thesis: Some(PatternKind::TrendUp),
        regime: RegimeState::Chop,
        entry_ts: ts(),
        exit_ts: ts().plus_minutes(30),
        qty: 40,
        entry_px: 10.61,
        exit_px: 11.0,
        gross: Money::from_dollars(15.6),
        fees: Money::from_dollars(0.4),
        net: Money::from_dollars(15.2),
        r: 0.95,
        mae_r: 0.2,
        mfe_r: 1.1,
        slip_entry_bps: 9.4,
        slip_exit_bps: 1.0,
        exit_reason: ExitReason::Target,
        p_target: Some(0.55),
        hit_target: true,
        hold_min: 30,
    }
}

/// Default bucket windows for calendar tests (placeholder layout).
pub fn bucket_windows() -> Vec<BucketWindow> {
    vec![
        BucketWindow {
            id: BucketId::Premarket,
            start_min: -150,
            end_min: 0,
        },
        BucketWindow {
            id: BucketId::Open,
            start_min: 0,
            end_min: 60,
        },
        BucketWindow {
            id: BucketId::PowerHour,
            start_min: 330,
            end_min: 390,
        },
    ]
}

/// A run configuration with defaults and its hash set.
pub fn run_config() -> RunConfig {
    RunConfig {
        id: RunId::from_u64(1),
        mode: RunMode::Backtest,
        env: Environment::Backtest,
        seed: 7,
        market: MarketConfig::default(),
        policy: Policy::default(),
        strategies: StrategiesConfig::default(),
        siddhi: SiddhiConfig::default(),
        start_day: day(),
        sessions: 5,
        starting_cash: Money::from_dollars(100_000.0),
        config_hash: String::new(),
        label: Some("sample".into()),
    }
    .with_hash()
    .expect("hashable")
}

/// Run info for [`run_config`].
pub fn run_info() -> RunInfo {
    RunInfo {
        config: run_config(),
        status: RunStatus::Paused,
        created_wall: "2026-01-01T00:00:00.000Z".into(),
        clock: Some(ts()),
        sessions_done: 1,
        last_seq: 99,
    }
}

/// One input event of each kind at the same `ts` (two catalysts), in tie order.
pub fn input_events_same_ts() -> Vec<InputEvent> {
    let t = ts();
    vec![
        InputEvent::SessionOpen { day: day(), ts: t },
        InputEvent::HaltChange { halt: halt() },
        InputEvent::Catalyst { item: catalyst(1) },
        InputEvent::Catalyst { item: catalyst(2) },
        InputEvent::MinuteClose {
            ts: t,
            bars: vec![(SymbolId(1), bar())],
            quotes: vec![(SymbolId(1), quote())],
        },
        InputEvent::Command {
            ts: t,
            cmd: Command::ManualOrder {
                symbol: SymbolId(1),
                side: OrderSide::Buy,
                qty: 10,
                kind: OrderKind::Limit { px: 10.5 },
                stop_px: Some(10.0),
            },
        },
        InputEvent::SessionClose { day: day(), ts: t },
    ]
}

/// Every command variant.
pub fn commands() -> Vec<Command> {
    vec![
        Command::ManualOrder {
            symbol: SymbolId(1),
            side: OrderSide::Sell,
            qty: 5,
            kind: OrderKind::Market,
            stop_px: None,
        },
        Command::CancelOrder { order: OrderId(3) },
        Command::ClosePosition { symbol: SymbolId(1) },
        Command::KillSwitch {
            engage: true,
            reason: "test".into(),
        },
        Command::SetStrategyEnabled {
            id: "orb_breakout".into(),
            enabled: false,
        },
    ]
}

/// One output event per body variant, numbered from 1.
pub fn output_events() -> Vec<OutputEvent> {
    let bodies = vec![
        OutputBody::DataFault {
            symbol: Some(SymbolId(1)),
            code: "bar_non_finite".into(),
            detail: "h is not finite".into(),
        },
        OutputBody::RegimeUpdated(regime()),
        OutputBody::ScreenerUpdated {
            candidates: vec![candidate()],
        },
        OutputBody::InferenceUpdated(inference()),
        OutputBody::PlanProposed(plan()),
        OutputBody::PlanStatusChanged {
            plan: PlanId(1),
            status: PlanStatus::Rejected,
            reason: Some("spread".into()),
        },
        OutputBody::Abstained(abstention()),
        OutputBody::AllocationDecided(allocation()),
        OutputBody::RiskDecided(risk_decision()),
        OutputBody::IntentCreated(intent()),
        OutputBody::OrderUpdated(order()),
        OutputBody::Filled(fill()),
        OutputBody::Ledger(ledger_entry()),
        OutputBody::PositionUpdated(position()),
        OutputBody::Portfolio(portfolio()),
        OutputBody::TradeClosed(trade()),
        OutputBody::BucketChanged {
            from: None,
            to: Some(BucketId::Open),
        },
        OutputBody::KillSwitchChanged {
            kill: KillState::Armed,
        },
        OutputBody::SessionSummary {
            day: day(),
            summary: EvalSummary::default(),
        },
    ];
    bodies
        .into_iter()
        .enumerate()
        .map(|(i, body)| OutputEvent {
            seq: EventSeq(i as u64 + 1),
            ts: ts(),
            body,
        })
        .collect()
}
