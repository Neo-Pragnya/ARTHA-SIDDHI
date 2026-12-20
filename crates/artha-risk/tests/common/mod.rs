//! A gate scenario that passes every check, for tests to break one thing at a time.
#![allow(dead_code)]

use artha_core::calendar::et_instant;
use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{Buckets, PortfolioView, WorkingEntry};
use artha_risk::{ExitOrder, GateInput, GateState, GateSubject, ManualEntry, MarketView, evaluate};

/// Owned inputs of one gate call.
pub struct Scene {
    pub policy: Policy,
    pub universe: Universe,
    pub buckets: Vec<BucketState>,
    pub positions: Vec<Position>,
    pub working: Vec<WorkingEntry>,
    pub cash: CashState,
    pub equity: Money,
    pub equity_at_open: Money,
    pub peak: Money,
    pub plan: TradePlan,
    pub alloc: AllocationDecision,
    pub catalysts: Vec<CatalystItem>,
    pub quote: Option<Quote>,
    pub features_ts: Option<Ts>,
    pub halted: bool,
    pub pump: Option<f64>,
    pub adv20: f64,
    pub session: Session,
    pub bucket: Option<BucketId>,
    pub now: Ts,
    pub env: Environment,
    pub key: String,
    pub state: GateState,
}

pub fn usd(x: f64) -> Money {
    Money::from_dollars(x)
}

/// ET wall time on the sample day.
pub fn at(h: u32, m: u32) -> Ts {
    et_instant(samples::day(), h, m)
}

impl Scene {
    /// $100k flat account at 09:31 ET in the Open bucket; the sample plan (stop-limit at 10.60,
    /// stop 10.20) sized at 100 shares.
    pub fn base() -> Self {
        let policy = Policy::default();
        let equity = usd(100_000.0);
        let mut alloc = samples::allocation();
        alloc.qty = 100;
        Self {
            buckets: Buckets::open_session(&policy, equity).states().to_vec(),
            policy,
            universe: samples::universe(),
            positions: Vec::new(),
            working: Vec::new(),
            cash: CashState {
                settled: equity,
                unsettled: Money::ZERO,
                reserved: Money::ZERO,
            },
            equity,
            equity_at_open: equity,
            peak: equity,
            plan: samples::plan(),
            alloc,
            catalysts: Vec::new(),
            quote: Some(samples::quote()),
            features_ts: Some(samples::ts()),
            halted: false,
            pump: Some(10.0),
            adv20: 1_000_000.0,
            session: Session::Regular,
            bucket: Some(BucketId::Open),
            now: samples::ts(),
            env: Environment::Paper,
            key: "run_aaaaaaaaaaab:1:entry:1".into(),
            state: GateState::new(),
        }
    }

    pub fn pf(&self) -> PortfolioView<'_> {
        PortfolioView {
            as_of: self.now,
            cash: self.cash,
            equity: self.equity,
            equity_at_open: self.equity_at_open,
            peak_equity: self.peak,
            positions: &self.positions,
            working: &self.working,
            buckets: &self.buckets,
        }
    }

    pub fn mkt(&self) -> MarketView<'_> {
        let day = samples::day();
        MarketView {
            now: self.now,
            day,
            bounds: UsEquityCalendar.session_bounds(day),
            session: self.session,
            bucket: self.bucket,
            quote: self.quote,
            features_ts: self.features_ts,
            halted: self.halted,
            pump_score: self.pump,
            adv20: self.adv20,
            catalysts: &self.catalysts,
            catalysts_since: self.now.plus_minutes(-24 * 60),
            universe: &self.universe,
        }
    }

    fn run(&mut self, subject: impl Fn(&Self) -> GateSubject<'_>) -> RiskDecision {
        let mut state = std::mem::take(&mut self.state);
        let input = GateInput {
            env: self.env,
            key: &self.key,
            subject: subject(self),
        };
        let d = evaluate(&input, &self.pf(), &self.mkt(), &self.policy, &mut state);
        self.state = state;
        d
    }

    /// Evaluates the plan with its allocation.
    pub fn eval_plan(&mut self) -> RiskDecision {
        self.run(|s| GateSubject::Plan {
            plan: &s.plan,
            alloc: &s.alloc,
        })
    }

    /// Evaluates a manual entry.
    pub fn eval_manual(&mut self, m: ManualEntry) -> RiskDecision {
        self.run(move |_| GateSubject::Manual(m))
    }

    /// Evaluates an exit.
    pub fn eval_exit(&mut self, x: ExitOrder) -> RiskDecision {
        self.run(move |_| GateSubject::Exit(x))
    }

    /// Adds an open position in `symbol` of `qty` shares at `px` with a stop.
    pub fn hold(&mut self, symbol: u32, qty: i64, px: f64, stop: f64) {
        let mut p = samples::position();
        p.symbol = SymbolId(symbol);
        p.qty = qty;
        p.avg_px = px;
        p.last_px = px;
        p.cost = Money::notional(px, qty);
        p.stop_px = Some(stop);
        p.bucket = BucketId::Open;
        self.positions.push(p);
    }
}
