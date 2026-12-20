//! Building a kernel: models warmed up on the history delivered before the first session.

use super::{Book, Evaluation, Inputs, Kernel, MarketMemory, Models, ScanCache};
use crate::emit::Emitter;
use crate::schedule::DayClock;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::error::CoreError;
use artha_core::market::{Bar, Universe};
use artha_core::run::{RunConfig, RunStatus};
use artha_core::time::Session;
use artha_eval::{InferenceRecord, RunCounts};
use artha_exec::{LiquidityTable, PaperBroker, ShadowTracker};
use artha_market::WarmupData;
use artha_portfolio::Portfolio;
use artha_risk::GateState;
use artha_strategy::Registry;
use siddhi_features::{FeatureConfig, SymbolState};
use siddhi_models::{Calibrator, RegimeModel, VolModel};
use siddhi_patterns::{DayTypeFilter, day_type_prior};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Squared one-minute log returns of the regular session of one day (the first is close over open),
/// as the synthetic market measures realised variance.
pub(crate) fn regular_sq_returns(bars: &[Bar]) -> Vec<f64> {
    let mut out = Vec::with_capacity(390);
    let mut prev: Option<f64> = None;
    for b in bars
        .iter()
        .filter(|b| b.session == Session::Regular && b.is_valid())
    {
        let base = prev.unwrap_or(b.o);
        let lr = (b.c / base).ln();
        out.push(if lr.is_finite() { lr * lr } else { 0.0 });
        prev = Some(b.c);
    }
    out
}

/// Close-to-close log returns of a daily bar series (one fewer than the bars).
fn daily_returns(bars: &[Bar]) -> Vec<f64> {
    bars.windows(2).map(|w| (w[1].c / w[0].c).ln()).collect()
}

pub(super) fn build(cfg: RunConfig, universe: Universe, warm: &WarmupData) -> Result<Kernel, CoreError> {
    let n = universe.len();
    if n == 0 || warm.daily.len() != n {
        return Err(CoreError::InvalidInput(format!(
            "warm-up holds {} symbols, the universe {n}",
            warm.daily.len()
        )));
    }
    let registry = Registry::from_config(&cfg.strategies)?;
    let burn_in = cfg.burn_in_sessions;
    let fcfg = FeatureConfig::from_market(&cfg.market);
    let bench = universe.benchmark.index();
    let bench_daily: &[Bar] = &warm.daily[bench];
    let empty: Vec<Vec<Bar>> = Vec::new();
    let features: Vec<SymbolState> = universe
        .symbols
        .iter()
        .enumerate()
        .map(|(i, info)| {
            let mut st = SymbolState::new(info, &fcfg);
            let minute = warm.minute.get(i).unwrap_or(&empty);
            st.warm_up(&warm.daily[i], minute, bench_daily);
            st
        })
        .collect();

    // Volatility: daily returns and RV aligned at the most recent session, minute returns for the
    // sessions with minute history.
    let mut vol = VolModel::new(&cfg.siddhi, n);
    let rets: Vec<Vec<f64>> = warm.daily.iter().map(|d| daily_returns(d)).collect();
    let rvs: Vec<Vec<f64>> = warm
        .daily_rv
        .iter()
        .map(|v| v.iter().skip(1).copied().collect())
        .collect();
    let mins: Vec<Vec<Vec<f64>>> = warm
        .minute
        .iter()
        .map(|days| {
            days.iter()
                .map(|d| {
                    let sq = regular_sq_returns(d);
                    if sq.len() == 390 { sq } else { Vec::new() }
                })
                .collect()
        })
        .collect();
    vol.warm_up(&rets, &rvs, &mins);
    let vol_days = rets.iter().map(Vec::len).max().unwrap_or(0) as u32;

    let mut regime = RegimeModel::new(&cfg.siddhi);
    let hist: Vec<(f64, f64)> = warm
        .benchmark_history
        .windows(2)
        .map(|w| ((w[1].0.c / w[0].0.c).ln(), w[1].1.ln()))
        .collect();
    regime.warm_up(&hist);
    let regime_days = hist.len() as u32;
    let regime_close = regime.current();

    let mut market = MarketMemory::new(n);
    for (i, d) in warm.daily.iter().enumerate() {
        market.prev_reg_close[i] = d.last().map(|b| b.c);
        market.last_close[i] = d.last().map(|b| b.c);
    }

    let cal = UsEquityCalendar;
    // The ledger opens at the first reported session; burn-in sessions come before it.
    let first_reported = if burn_in == 0 {
        warm.first_day
    } else if cal.is_trading_day(cfg.start_day) {
        cfg.start_day
    } else {
        cal.next_trading_day(cfg.start_day)
    };
    let open_ts = cal.session_bounds(first_reported).pre_open;
    let portfolio = Portfolio::open(cfg.starting_cash, open_ts, &cfg.policy);
    let exec = cfg.policy.exec.clone();
    let models = Models {
        features,
        vol,
        regime,
        calibrator: Calibrator::new(&cfg.siddhi),
        filters: vec![DayTypeFilter::from_config(&cfg.siddhi); n],
        sigma_open: vec![None; n],
        cum_share: Vec::new(),
        prior: day_type_prior(&[0; 5]),
        label_ring: VecDeque::new(),
        temp_cases: VecDeque::new(),
        pending_11: vec![None; n],
        vol_days,
        regime_days,
        snapshots: vec![Vec::new(); n],
        regime_close,
    };
    let book = Book {
        portfolio,
        broker: PaperBroker::new(exec.clone()),
        shadow: ShadowTracker::new(exec),
        gate: GateState::new(),
        liq: LiquidityTable::default(),
        plans: BTreeMap::new(),
        tracked: BTreeMap::new(),
        shadow_cooldown: BTreeMap::new(),
        orders: BTreeMap::new(),
        exits: BTreeMap::new(),
        next_plan: 1,
        next_intent: 1,
        next_exit: 1,
        next_manual: 1,
        last_stop_out: vec![None; n],
        last_snapshot: None,
        approved: BTreeSet::new(),
        commands: 0,
        invariant_failures: Vec::new(),
        last_command: None,
    };
    let eval = Evaluation {
        counts: RunCounts::new(open_ts, cfg.starting_cash),
        trades: Vec::new(),
        equity_daily: Vec::new(),
        equity_intraday: Vec::new(),
        resolutions: Vec::new(),
        cal_cases: Vec::new(),
        record: InferenceRecord::default(),
        summary: None,
    };
    Ok(Kernel {
        inputs: Inputs {
            cfg,
            universe,
            registry,
        },
        clock: DayClock::new(),
        market,
        models,
        scan: ScanCache::new(n),
        book,
        eval,
        emit: Emitter::new(),
        status: RunStatus::Running,
        pf_dirty: true,
        burn_in: super::BurnIn {
            left: burn_in,
            ..super::BurnIn::default()
        },
    })
}
