//! The shadow tracker (docs/10 §6): resolves every proposed plan, funded or not, with the fill
//! rules of §3 for one share, no impact and no participation limit, prices on the tick against the
//! account as the broker's. It shares no state with the broker.

use crate::halts::HaltBook;
use crate::paper::half_spread;
use crate::rules::{self, BarView, StopLimitResult};
use artha_core::cost::ExecConfig;
use artha_core::ids::{PlanId, SymbolId};
use artha_core::market::{Bar, Halt, Quote};
use artha_core::order::OrderSide;
use artha_core::plan::{EntrySpec, Side, TradePlan};
use artha_core::time::Ts;
use artha_core::trade::{PlanResolution, ShadowOutcome};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// Entry not filled; `resting` once a stop-limit has triggered without filling.
    Waiting { resting: bool },
    /// Entered at `px` at `at`; `hi`/`lo` seen since (entry bar included), last bar's close `c`
    /// and low `l`.
    Entered {
        px: f64,
        at: Ts,
        hi: f64,
        lo: f64,
        c: f64,
        l: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Tracked {
    plan: PlanId,
    symbol: SymbolId,
    entry: EntrySpec,
    stop: f64,
    target: f64,
    expiry: Ts,
    time_stop: Ts,
    r_per_share: f64,
    created: Ts,
    state: State,
}

/// Follows proposed long plans to a [`PlanResolution`]; output in `PlanId` order.
#[derive(Debug, Clone)]
pub struct ShadowTracker {
    cfg: ExecConfig,
    plans: Vec<Tracked>,
    quotes: BTreeMap<SymbolId, Quote>,
    halts: HaltBook,
}

impl ShadowTracker {
    /// An empty tracker; only `stop_slippage_bps` and `same_bar_stop` of `cfg` matter here.
    pub fn new(cfg: ExecConfig) -> Self {
        Self {
            cfg,
            plans: Vec::new(),
            quotes: BTreeMap::new(),
            halts: HaltBook::default(),
        }
    }

    /// Starts following `plan`, proposed at `now`; it can enter from the next minute close.
    /// Returns false (and ignores it) for a short plan, a plan without targets or a plan already tracked.
    pub fn track(&mut self, plan: &TradePlan, now: Ts) -> bool {
        let Some(first) = plan.targets.first() else {
            return false;
        };
        if plan.side != Side::Long {
            return false;
        }
        let Err(at) = self.plans.binary_search_by_key(&plan.id, |p| p.plan) else {
            return false;
        };
        self.plans.insert(
            at,
            Tracked {
                plan: plan.id,
                symbol: plan.symbol,
                entry: plan.entry,
                stop: plan.stop_px,
                target: first.px,
                expiry: plan.expiry,
                time_stop: plan.time_stop,
                r_per_share: plan.r_per_share,
                created: now,
                state: State::Waiting { resting: false },
            },
        );
        true
    }

    /// Plans not yet resolved.
    pub fn open(&self) -> usize {
        self.plans.len()
    }

    /// True when `plan` is followed and its entry has filled.
    pub fn is_entered(&self, plan: PlanId) -> bool {
        self.plans
            .binary_search_by_key(&plan, |p| p.plan)
            .is_ok_and(|i| matches!(self.plans[i].state, State::Entered { .. }))
    }

    /// Stops following `plan` without a resolution (a superseded shadow plan). False if it was not followed.
    pub fn untrack(&mut self, plan: PlanId) -> bool {
        match self.plans.binary_search_by_key(&plan, |p| p.plan) {
            Ok(i) => {
                self.plans.remove(i);
                true
            }
            Err(_) => false,
        }
    }

    /// A halt starts or ends.
    pub fn on_halt(&mut self, halt: &Halt) {
        self.halts.record(halt);
    }

    /// Advances by one minute close and appends the plans resolved at `ts`.
    pub fn on_minute(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        quotes: &[(SymbolId, Quote)],
        out: &mut Vec<PlanResolution>,
    ) {
        self.halts.prune(ts);
        let bars: BTreeMap<SymbolId, Bar> = bars
            .iter()
            .filter(|(_, b)| b.n > 0 && b.is_valid())
            .copied()
            .collect();
        let fresh: BTreeMap<SymbolId, Quote> = quotes
            .iter()
            .filter(|(_, q)| half_spread(q).is_some())
            .copied()
            .collect();
        let mut kept = Vec::with_capacity(self.plans.len());
        for mut p in std::mem::take(&mut self.plans) {
            let bar = bars
                .get(&p.symbol)
                .filter(|_| !self.halts.is_halted(p.symbol, ts) && p.created < ts);
            let resolved = match bar {
                Some(bar) => {
                    let q = self.quotes.get(&p.symbol).or_else(|| fresh.get(&p.symbol));
                    let view = BarView::new(bar, q.and_then(half_spread).unwrap_or(0.0));
                    self.step_plan(&mut p, ts, &view)
                }
                None => None,
            };
            let resolved = resolved.or_else(|| self.timeout(&p, ts, fresh.get(&p.symbol)));
            match resolved {
                Some(r) => out.push(r),
                None => kept.push(p),
            }
        }
        self.plans = kept;
        self.quotes.extend(fresh);
    }

    /// Session close: entered plans time out, sold at the bid of their last close (see
    /// `timeout_exit`); the others are not entered.
    pub fn on_session_close(&mut self, ts: Ts, out: &mut Vec<PlanResolution>) {
        for p in std::mem::take(&mut self.plans) {
            out.push(match p.state {
                State::Waiting { .. } => not_entered(&p, ts),
                State::Entered { .. } => {
                    let exit = self.timeout_exit(&p, None);
                    resolve(&p, ts, ShadowOutcome::Timeout, exit)
                }
            });
        }
    }

    /// The price of a timed-out one-share exit (WP-44, docs/10 §6): a market sell at the last close,
    /// `max(l, c − half spread)` on the tick (sell down), as the broker's market exit pays the spread.
    /// The half spread is from `fresh` (this minute's quote) or else the symbol's last valid quote
    /// (0 without one). Before WP-44 the shadow exited at `c` itself and so beat the broker by half a
    /// spread on every timeout (found by the null-market check).
    fn timeout_exit(&self, p: &Tracked, fresh: Option<&Quote>) -> f64 {
        let State::Entered { c, l, .. } = p.state else {
            return 0.0;
        };
        let half = fresh
            .or_else(|| self.quotes.get(&p.symbol))
            .and_then(half_spread)
            .unwrap_or(0.0);
        rules::to_tick(OrderSide::Sell, (c - half).max(l.min(c)))
    }

    fn step_plan(&self, p: &mut Tracked, ts: Ts, b: &BarView) -> Option<PlanResolution> {
        let slip = rules::stop_slip(p.stop, &self.cfg);
        match p.state {
            State::Waiting { resting } => {
                let px = match p.entry {
                    EntrySpec::Market => Some(rules::market(OrderSide::Buy, b, 0.0)),
                    EntrySpec::Limit { px } => rules::limit(OrderSide::Buy, px, b, 0.0),
                    EntrySpec::StopLimit { limit, .. } if resting => {
                        rules::limit(OrderSide::Buy, limit, b, 0.0)
                    }
                    EntrySpec::StopLimit { trigger, limit } => {
                        match rules::stop_limit_buy(trigger, limit, b, 0.0) {
                            StopLimitResult::Fill(px) => Some(px),
                            StopLimitResult::Rest => {
                                p.state = State::Waiting { resting: true };
                                None
                            }
                            StopLimitResult::NoFill => None,
                        }
                    }
                };
                let px = rules::to_tick(OrderSide::Buy, b.clamp(OrderSide::Buy, px?));
                p.state = State::Entered {
                    px,
                    at: ts,
                    hi: b.h,
                    lo: b.l,
                    c: b.c,
                    l: b.l,
                };
                // §3.5 rule 2: the entry bar reached the stop, which is taken to be hit afterwards.
                (self.cfg.same_bar_stop && rules::stop_triggered(p.stop, b)).then(|| {
                    let exit = rules::to_tick(
                        OrderSide::Sell,
                        b.clamp(OrderSide::Sell, rules::stop_sell_inside(p.stop, b, 0.0, slip)),
                    );
                    resolve(p, ts, ShadowOutcome::Stop, exit)
                })
            }
            State::Entered { px, at, hi, lo, .. } => {
                p.state = State::Entered {
                    px,
                    at,
                    hi: hi.max(b.h),
                    lo: lo.min(b.l),
                    c: b.c,
                    l: b.l,
                };
                // The stop is checked first: a bar reaching both is a stop (§3.5 rule 1).
                if let Some(exit) = rules::stop_sell(p.stop, b, 0.0, slip) {
                    Some(resolve(
                        p,
                        ts,
                        ShadowOutcome::Stop,
                        rules::to_tick(OrderSide::Sell, b.clamp(OrderSide::Sell, exit)),
                    ))
                } else {
                    rules::limit(OrderSide::Sell, p.target, b, 0.0)
                        .map(|exit| resolve(p, ts, ShadowOutcome::Target, exit))
                }
            }
        }
    }

    fn timeout(&self, p: &Tracked, ts: Ts, fresh: Option<&Quote>) -> Option<PlanResolution> {
        match p.state {
            State::Waiting { .. } if ts >= p.expiry => Some(not_entered(p, ts)),
            State::Entered { .. } if ts >= p.time_stop => Some(resolve(
                p,
                ts,
                ShadowOutcome::Timeout,
                self.timeout_exit(p, fresh),
            )),
            _ => None,
        }
    }
}

fn not_entered(p: &Tracked, ts: Ts) -> PlanResolution {
    PlanResolution {
        plan: p.plan,
        resolved: ts,
        outcome: ShadowOutcome::NotEntered,
        r: 0.0,
        mae_r: 0.0,
        mfe_r: 0.0,
        entered: None,
    }
}

/// Result in R of a one-share round trip: `(exit − entry) / r_per_share`, excursions likewise
/// (docs/11 §2); all zero when `r_per_share` is not positive.
fn resolve(p: &Tracked, ts: Ts, outcome: ShadowOutcome, exit: f64) -> PlanResolution {
    let State::Entered { px, at, hi, lo, .. } = p.state else {
        return not_entered(p, ts);
    };
    let rps = p.r_per_share;
    let per_r = |x: f64| {
        if rps > 0.0 && rps.is_finite() {
            x / rps
        } else {
            0.0
        }
    };
    PlanResolution {
        plan: p.plan,
        resolved: ts,
        outcome,
        r: per_r(exit - px),
        mae_r: per_r(px - lo.min(exit)).max(0.0),
        mfe_r: per_r(hi.max(exit) - px).max(0.0),
        entered: Some(at),
    }
}
