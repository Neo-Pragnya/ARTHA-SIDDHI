//! Samples of ledger, portfolio, trade, run and event types.
#![allow(clippy::wildcard_imports)]

use super::*;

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
        pending_settlements: vec![SettlementDue {
            settle_day: day().succ(),
            amount: Money::from_dollars(500.0),
        }],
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

/// The default bucket windows (docs/08 §2).
pub fn bucket_windows() -> Vec<BucketWindow> {
    crate::config::policy::default_buckets()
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
        screener: ScreenerConfig::default(),
        start_day: day(),
        sessions: 5,
        burn_in_sessions: crate::run::DEFAULT_BURN_IN_SESSIONS,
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
        burn_in: Some(burn_in()),
        truth_revealed: false,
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
                client_ref: Some("mo-1".into()),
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
            client_ref: None,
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
        OutputBody::PlanResolved(resolution()),
        OutputBody::BucketChanged {
            from: None,
            to: Some(BucketId::Open),
        },
        OutputBody::KillSwitchChanged {
            kill: KillState::Armed,
        },
        OutputBody::SessionSummary {
            day: day(),
            summary: eval_summary(),
        },
        OutputBody::BurnInDone(burn_in()),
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

/// A burn-in summary with one strategy.
pub fn burn_in() -> crate::events::BurnInSummary {
    crate::events::BurnInSummary {
        sessions: 5,
        plans: 40,
        entered: 22,
        resolved: 40,
        by_strategy: vec![crate::events::StrategyCases {
            strategy: crate::plan::StrategyRef {
                id: "orb_breakout".into(),
                version: 1,
            },
            entered: 22,
            target: 9,
            stop: 10,
            timeout: 3,
        }],
    }
}
