//! Property test of invariants 1–8 of docs/13 §2 over random operation sequences (docs/09 §7):
//! plans (raw and allocator-sized), manual entries, resubmissions, fills, cancels, exits, price
//! moves, session changes and the kill switch, with the loss limits acted on after every step.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use artha_core::calendar::et_instant;
use artha_core::money::round_to_tick;
use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{EntryMeta, Liquidity, Portfolio, allocate, entry_kind, reservation_amount};
use artha_risk::{
    ExitOrder, GateInput, GateState, GateSubject, LimitAction, ManualEntry, MarketView, check_limits,
    engage_kill, evaluate,
};
use proptest::prelude::*;
use std::collections::BTreeSet;

const BASE: [f64; 4] = [20.0, 35.5, 52.25, 80.0];
const SECTORS: [Sector; 4] = [
    Sector::Industrials,
    Sector::Industrials,
    Sector::Energy,
    Sector::Utilities,
];

#[derive(Debug, Clone, Copy)]
enum Op {
    Plan {
        sym: usize,
        qty: i64,
        off: i64,
        r_ticks: i64,
        market: bool,
        sized: bool,
    },
    Manual {
        sym: usize,
        qty: i64,
        with_stop: bool,
    },
    Resubmit {
        pick: usize,
    },
    Fill {
        pick: usize,
        frac: u8,
        below: i64,
    },
    Cancel {
        pick: usize,
    },
    Exit {
        sym: usize,
        qty: i64,
        all: bool,
    },
    Move {
        sym: usize,
        pct: i32,
    },
    Session,
    Kill {
        engage: bool,
    },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        6 => (0usize..4, 1i64..800, -5i64..5, 5i64..120, any::<bool>(), any::<bool>())
            .prop_map(|(sym, qty, off, r_ticks, market, sized)| Op::Plan { sym, qty, off, r_ticks, market, sized }),
        1 => (0usize..4, 1i64..400, any::<bool>()).prop_map(|(sym, qty, with_stop)| Op::Manual { sym, qty, with_stop }),
        1 => any::<usize>().prop_map(|pick| Op::Resubmit { pick }),
        5 => (any::<usize>(), 1u8..=100, 0i64..20).prop_map(|(pick, frac, below)| Op::Fill { pick, frac, below }),
        1 => any::<usize>().prop_map(|pick| Op::Cancel { pick }),
        2 => (0usize..4, 1i64..1_500, any::<bool>()).prop_map(|(sym, qty, all)| Op::Exit { sym, qty, all }),
        4 => (0usize..4, -8i32..=8).prop_map(|(sym, pct)| Op::Move { sym, pct }),
        1 => Just(Op::Session),
        1 => any::<bool>().prop_map(|engage| Op::Kill { engage }),
    ]
}

/// A working entry in the simulated order manager.
struct Work {
    intent: OrderIntent,
    filled: i64,
    /// Highest fill price inside the reservation: the limit, or the ask at acceptance for market.
    cap: f64,
}

/// How often each path was taken (to show the property is not vacuous).
#[derive(Debug, Default, Clone, Copy)]
struct Stats {
    entries: u64,
    refused_while_killed: u64,
    fills: u64,
    exits: u64,
    trades: u64,
    limit_actions: u64,
    duplicates: u64,
}

/// The simulated kernel around the portfolio and the gate.
struct Sim {
    stats: Stats,
    policy: Policy,
    universe: Universe,
    pf: Portfolio,
    st: GateState,
    day: TradingDay,
    now: Ts,
    px: [f64; 4],
    keys: BTreeSet<String>,
    approved: BTreeSet<DecisionId>,
    orders: Vec<OrderIntent>,
    working: Vec<Work>,
    submitted: Vec<(TradePlan, AllocationDecision, String)>,
    seq: u64,
}

impl Sim {
    /// A fresh run; `tight` lowers the loss limits (0.5% a day, 1% drawdown) so they trip often.
    fn new(tight: bool) -> Self {
        let mut policy = Policy::default();
        if tight {
            policy.max_daily_loss = 0.005;
            policy.max_drawdown = 0.01;
        }
        let symbols = (0..4)
            .map(|i| SymbolInfo {
                id: SymbolId(i as u32),
                ticker: format!("ZS{i}"),
                sector: SECTORS[i],
                ..samples::symbol_info()
            })
            .collect();
        let day = samples::day();
        let now = et_instant(day, 10, 15);
        Self {
            stats: Stats::default(),
            pf: Portfolio::open(Money::from_dollars(100_000.0), now, &policy),
            policy,
            universe: Universe {
                symbols,
                benchmark: SymbolId(0),
            },
            st: GateState::new(),
            day,
            now,
            px: BASE,
            keys: BTreeSet::new(),
            approved: BTreeSet::new(),
            orders: Vec::new(),
            working: Vec::new(),
            submitted: Vec::new(),
            seq: 0,
        }
    }

    fn next(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    fn quote(&self, sym: usize) -> Quote {
        Quote {
            ts: self.now,
            bid: self.px[sym] - 0.01,
            ask: self.px[sym] + 0.01,
            bid_sz: 500.0,
            ask_sz: 500.0,
        }
    }

    fn gate(&mut self, key: &str, subject: GateSubject<'_>, sym: usize) -> RiskDecision {
        let bounds = UsEquityCalendar.session_bounds(self.day);
        let mkt = MarketView {
            now: self.now,
            day: self.day,
            bounds,
            session: UsEquityCalendar.session_at(self.now),
            bucket: UsEquityCalendar.bucket_at(self.now, &self.policy.buckets),
            quote: Some(self.quote(sym)),
            features_ts: Some(self.now),
            halted: false,
            pump_score: Some(5.0),
            adv20: 2_000_000.0,
            catalysts: &[],
            catalysts_since: self.now,
            universe: &self.universe,
        };
        let input = GateInput {
            env: Environment::Paper,
            key,
            subject,
        };
        let d = evaluate(&input, &self.pf.view(self.now), &mkt, &self.policy, &mut self.st);
        if d.approved {
            self.approved.insert(d.id);
        }
        d
    }

    /// The order manager: creates an order only from an approved decision, never twice per key.
    fn create(&mut self, d: &RiskDecision, mut intent: OrderIntent) -> Result<OrderIntent, TestCaseError> {
        prop_assert!(d.approved, "invariant 6: an order needs an approved decision");
        prop_assert!(
            self.keys.insert(intent.key.clone()),
            "invariant 5: duplicate key {}",
            intent.key
        );
        intent.decision = d.id;
        self.orders.push(intent.clone());
        Ok(intent)
    }

    fn intent(
        &mut self,
        key: String,
        sym: usize,
        side: OrderSide,
        qty: i64,
        kind: OrderKind,
        role: OrderRole,
    ) -> OrderIntent {
        let id = self.next();
        OrderIntent {
            id: IntentId(id),
            key,
            plan: None,
            decision: DecisionId(0),
            symbol: SymbolId(sym as u32),
            side,
            qty,
            kind,
            tif: Tif::Day,
            role,
            parent: None,
            oco: None,
            env: Environment::Paper,
            created: self.now,
            client_ref: None,
        }
    }

    fn plan(&mut self, sym: usize, off: i64, r_ticks: i64, market: bool) -> TradePlan {
        let e = round_to_tick(self.px[sym] + off as f64 * 0.01);
        let r = r_ticks as f64 * 0.01;
        let mut p = samples::plan();
        p.id = PlanId(self.next());
        p.symbol = SymbolId(sym as u32);
        p.bucket = UsEquityCalendar
            .bucket_at(self.now, &self.policy.buckets)
            .unwrap_or(BucketId::Open);
        p.entry = if market {
            EntrySpec::Market
        } else {
            EntrySpec::Limit { px: e }
        };
        p.ref_px = e;
        p.stop_px = round_to_tick(e - r);
        p.r_per_share = r;
        p.est_cost_per_share = 0.02;
        p.targets = vec![Target {
            px: round_to_tick(e + 2.0 * r),
            frac: 1.0,
        }];
        p.outcome.p_target.lo = 0.55;
        p.outcome.exp_r_net_lo = 0.2;
        p.expiry = self.now.plus_minutes(15);
        p
    }

    fn entry(&mut self, plan: TradePlan, alloc: AllocationDecision) -> Result<(), TestCaseError> {
        let key = format!("run:{}:entry:1", plan.id.0);
        let killed = self.st.kill().is_engaged();
        let sym = plan.symbol.0 as usize;
        let d = self.gate(
            &key,
            GateSubject::Plan {
                plan: &plan,
                alloc: &alloc,
            },
            sym,
        );
        prop_assert!(
            !(killed && d.approved),
            "invariant 7: no entry with the kill switch engaged"
        );
        self.stats.refused_while_killed += u64::from(killed);
        if d.approved {
            self.stats.entries += 1;
            let kind = entry_kind(&plan.entry);
            let reserve =
                reservation_amount(&kind, alloc.qty, Some(self.px[sym] + 0.01), &self.policy).unwrap();
            let mut i = self.intent(
                key.clone(),
                sym,
                OrderSide::Buy,
                alloc.qty,
                kind,
                OrderRole::Entry,
            );
            i.plan = Some(plan.id);
            let i = self.create(&d, i)?;
            let accepted = self.pf.accept_entry(
                &i,
                EntryMeta::from_plan(&plan, RegimeState::Chop),
                reserve,
                self.now,
            );
            prop_assert!(
                accepted.is_ok(),
                "an approved entry fits its reservation: {accepted:?}"
            );
            let cap = match kind {
                OrderKind::Limit { px } => px,
                _ => self.px[sym] + 0.01,
            };
            self.working.push(Work {
                intent: i,
                filled: 0,
                cap,
            });
        }
        self.submitted.push((plan, alloc, key));
        Ok(())
    }

    fn exit(&mut self, sym: usize, qty: i64) -> Result<bool, TestCaseError> {
        let held = self.pf.positions().get(SymbolId(sym as u32)).map_or(0, |p| p.qty);
        let key = format!("run:x{}:exit:1", self.next());
        let x = ExitOrder {
            symbol: SymbolId(sym as u32),
            side: OrderSide::Sell,
            qty,
        };
        let d = self.gate(&key, GateSubject::Exit(x), sym);
        let reduces = qty > 0 && qty <= held;
        prop_assert_eq!(d.approved, reduces, "invariant 7: exits work whatever the limits");
        if d.approved {
            let i = self.intent(key, sym, OrderSide::Sell, qty, OrderKind::Market, OrderRole::Exit);
            let i = self.create(&d, i)?;
            let px = self.px[sym] - 0.01;
            let f = Fill {
                id: FillId(self.next()),
                order: OrderId(i.id.0),
                symbol: i.symbol,
                side: OrderSide::Sell,
                qty,
                px,
                fees: fill_fees(OrderSide::Sell, px, qty, &self.policy.exec),
                ts: self.now,
                ref_px: px,
                slippage_bps: 0.0,
            };
            let next = UsEquityCalendar.next_trading_day(self.day);
            let done = self.pf.apply_fill(&f, &i, next, None);
            prop_assert!(done.is_ok());
            self.stats.exits += 1;
            self.stats.trades += u64::from(matches!(done, Ok(Some(_))));
        }
        Ok(d.approved)
    }

    fn cancel_all(&mut self) {
        for w in std::mem::take(&mut self.working) {
            self.pf.close_entry(w.intent.id, self.now);
        }
    }

    fn flatten(&mut self) -> Result<(), TestCaseError> {
        let held: Vec<(usize, i64)> = self
            .pf
            .positions()
            .all()
            .iter()
            .map(|p| (p.symbol.0 as usize, p.qty))
            .collect();
        for (sym, qty) in held {
            prop_assert!(self.exit(sym, qty)?);
        }
        Ok(())
    }

    fn act(&mut self, actions: Vec<LimitAction>) -> Result<(), TestCaseError> {
        for a in actions {
            match a {
                LimitAction::CancelWorkingEntries => self.cancel_all(),
                LimitAction::FlattenAll => self.flatten()?,
                LimitAction::EntriesBlocked { .. } | LimitAction::KillEngaged { .. } => {}
            }
        }
        Ok(())
    }

    fn step(&mut self, op: Op) -> Result<(), TestCaseError> {
        self.now = self.now.plus_minutes(1);
        match op {
            Op::Plan {
                sym,
                qty,
                off,
                r_ticks,
                market,
                sized,
            } => {
                let plan = self.plan(sym, off, r_ticks, market);
                let alloc = if sized {
                    let liq = Liquidity {
                        symbol: plan.symbol,
                        adv20: 2_000_000.0,
                        avg_minute_volume: 20_000.0,
                        ask: Some(self.px[sym] + 0.01),
                    };
                    allocate(&[&plan], &self.pf.view(self.now), &[liq], &self.policy, self.now).remove(0)
                } else {
                    let mut a = samples::allocation();
                    a.plan = plan.id;
                    a.qty = qty;
                    a
                };
                self.entry(plan, alloc)?;
            }
            Op::Manual { sym, qty, with_stop } => {
                let px = round_to_tick(self.px[sym]);
                let stop = with_stop.then(|| round_to_tick(px * 0.97));
                let m = ManualEntry {
                    symbol: SymbolId(sym as u32),
                    side: OrderSide::Buy,
                    qty,
                    kind: OrderKind::Limit { px },
                    stop_px: stop,
                    bucket: None,
                };
                let key = format!("run:m:entry:{}", self.next());
                let killed = self.st.kill().is_engaged();
                let d = self.gate(&key, GateSubject::Manual(m), sym);
                prop_assert!(!(killed && d.approved), "invariant 7");
                prop_assert!(with_stop || !d.approved, "a manual buy without a stop fails");
                if d.approved {
                    let reserve = reservation_amount(&m.kind, qty, None, &self.policy).unwrap();
                    let bucket = UsEquityCalendar
                        .bucket_at(self.now, &self.policy.buckets)
                        .unwrap();
                    let i = self.intent(key, sym, OrderSide::Buy, qty, m.kind, OrderRole::Entry);
                    let i = self.create(&d, i)?;
                    let meta = EntryMeta::manual(bucket, stop, RegimeState::Chop);
                    prop_assert!(self.pf.accept_entry(&i, meta, reserve, self.now).is_ok());
                    self.working.push(Work {
                        intent: i,
                        filled: 0,
                        cap: px,
                    });
                }
            }
            Op::Resubmit { pick } if !self.submitted.is_empty() => {
                let (plan, alloc, key) = self.submitted[pick % self.submitted.len()].clone();
                if self.keys.contains(&key) {
                    let d = self.gate(
                        &key,
                        GateSubject::Plan {
                            plan: &plan,
                            alloc: &alloc,
                        },
                        plan.symbol.0 as usize,
                    );
                    prop_assert!(
                        !d.approved && d.failed().contains(&RiskCode::DuplicateIntent),
                        "invariant 5"
                    );
                    self.stats.duplicates += 1;
                }
            }
            Op::Fill { pick, frac, below } if !self.working.is_empty() => {
                let k = pick % self.working.len();
                let (intent, filled, cap) = (
                    self.working[k].intent.clone(),
                    self.working[k].filled,
                    self.working[k].cap,
                );
                let q = ((intent.qty - filled) * i64::from(frac) / 100).max(1);
                let sym = intent.symbol.0 as usize;
                let px = round_to_tick((cap - below as f64 * 0.01).max(0.01));
                let f = Fill {
                    id: FillId(self.next()),
                    order: OrderId(intent.id.0),
                    symbol: intent.symbol,
                    side: OrderSide::Buy,
                    qty: q,
                    px,
                    fees: Money::ZERO,
                    ts: self.now,
                    ref_px: px,
                    slippage_bps: 0.0,
                };
                let next = UsEquityCalendar.next_trading_day(self.day);
                prop_assert!(self.pf.apply_fill(&f, &intent, next, None).is_ok());
                self.stats.fills += 1;
                self.working[k].filled += q;
                if self.working[k].filled >= intent.qty {
                    self.working.remove(k);
                }
                self.pf.mark(intent.symbol, self.px[sym]);
            }
            Op::Cancel { pick } if !self.working.is_empty() => {
                let w = self.working.remove(pick % self.working.len());
                self.pf.close_entry(w.intent.id, self.now);
            }
            Op::Exit { sym, qty, all } => {
                let held = self.pf.positions().get(SymbolId(sym as u32)).map_or(0, |p| p.qty);
                self.exit(sym, if all { held } else { qty })?;
            }
            Op::Move { sym, pct } => {
                let moved = self.px[sym] * (1.0 + f64::from(pct) / 100.0);
                self.px[sym] = round_to_tick(moved.clamp(0.8 * BASE[sym], 1.2 * BASE[sym]));
                self.pf.mark(SymbolId(sym as u32), self.px[sym]);
            }
            Op::Session => {
                // Flat by the close under the Phase 1 policy; Day orders expire.
                self.cancel_all();
                self.flatten()?;
                self.day = UsEquityCalendar.next_trading_day(self.day);
                self.now = et_instant(self.day, 10, 15);
                self.pf.start_session(self.day, self.now, &self.policy);
                prop_assert!(self.pf.ledger().pending().iter().all(|p| p.settles_on > self.day));
            }
            Op::Kill { engage } => {
                if engage {
                    let a = engage_kill(&mut self.st, "console", self.now, &self.policy);
                    self.act(a)?;
                } else {
                    self.st.disarm();
                }
            }
            _ => {}
        }
        let actions = check_limits(
            &self.pf.view(self.now),
            &self.policy,
            self.day,
            self.now,
            &mut self.st,
        );
        self.stats.limit_actions += actions.len() as u64;
        self.act(actions)?;
        self.check()
    }

    fn check(&self) -> Result<(), TestCaseError> {
        // Invariants 1–4 and 8 (cash, buckets, equity, replay, no negative position).
        let inv = self.pf.check_invariants();
        prop_assert!(inv.is_ok(), "{inv:?}");
        // Invariants 5 and 6 over every order created so far.
        prop_assert_eq!(self.keys.len(), self.orders.len());
        for o in &self.orders {
            prop_assert!(self.approved.contains(&o.decision), "invariant 6");
        }
        Ok(())
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]
    #[test]
    fn invariants_1_to_8_hold_after_every_operation(
        tight in any::<bool>(),
        ops in proptest::collection::vec(op(), 1..40),
    ) {
        let mut sim = Sim::new(tight);
        for op in ops {
            sim.step(op)?;
        }
    }
}

/// The random sequences reach every path: entries, fills, exits, closed trades, duplicate keys,
/// refusals while the kill switch is engaged, and loss-limit actions.
#[test]
fn the_sequences_exercise_every_path() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let strategy = proptest::collection::vec(op(), 1..40);
    let mut t = Stats::default();
    for case in 0..2_000 {
        let ops = strategy.new_tree(&mut runner).unwrap().current();
        let mut sim = Sim::new(case % 2 == 0);
        for op in ops {
            sim.step(op).unwrap();
        }
        let s = sim.stats;
        t.entries += s.entries;
        t.refused_while_killed += s.refused_while_killed;
        t.fills += s.fills;
        t.exits += s.exits;
        t.trades += s.trades;
        t.limit_actions += s.limit_actions;
        t.duplicates += s.duplicates;
    }
    println!("{t:?}");
    assert!(t.entries > 1_000 && t.fills > 1_000, "{t:?}");
    assert!(t.exits > 500 && t.trades > 200, "{t:?}");
    assert!(t.duplicates > 100 && t.refused_while_killed > 100, "{t:?}");
    assert!(t.limit_actions > 20, "{t:?}");
}
