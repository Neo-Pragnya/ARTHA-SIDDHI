//! Provider-level tests: determinism, event order, bar validity, warm-up shape, truth, splice,
//! scripts and faults (docs/05 §9–11).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::config::{FutureSplice, MarketConfig, Script};
use artha_core::events::InputEvent;
use artha_core::ids::SymbolId;
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::market::{Archetype, Bar, CatalystKind};
use artha_core::time::{Session, TradingDay};
use artha_market::{MarketProvider, SessionData, SyntheticMarket};
use sha2::{Digest, Sha256};

fn day(y: i32, m: u32, d: u32) -> TradingDay {
    TradingDay::from_ymd(y, m, d).unwrap()
}

fn small() -> MarketConfig {
    MarketConfig {
        universe_size: 30,
        warmup_days: 6,
        regime_history_days: 12,
        intraday_history_days: 2,
        ..MarketConfig::default()
    }
}

fn market(cfg: &MarketConfig, seed: u64, sessions: u32) -> SyntheticMarket {
    SyntheticMarket::new(cfg, seed, day(2026, 3, 2), sessions, &UsEquityCalendar).unwrap()
}

fn all_sessions(m: &mut SyntheticMarket) -> Vec<SessionData> {
    std::iter::from_fn(|| m.next_session()).collect()
}

fn hash_events(sessions: &[SessionData]) -> String {
    let mut h = Sha256::new();
    for s in sessions {
        h.update(serde_json::to_vec(&s.events).unwrap());
    }
    hex::encode(h.finalize())
}

fn tick_aligned(x: f64, tick: f64) -> bool {
    let k = x / tick;
    (k - k.round()).abs() < 1e-6
}

#[test]
fn same_seed_same_bytes_different_seed_differs() {
    let cfg = small();
    let a = all_sessions(&mut market(&cfg, 5, 3));
    let b = all_sessions(&mut market(&cfg, 5, 3));
    let c = all_sessions(&mut market(&cfg, 6, 3));
    assert_eq!(a.len(), 3);
    assert_eq!(hash_events(&a), hash_events(&b));
    assert_eq!(
        serde_json::to_vec(&a[2].truth).unwrap(),
        serde_json::to_vec(&b[2].truth).unwrap()
    );
    assert_ne!(hash_events(&a), hash_events(&c));
    let wa = market(&cfg, 5, 3).warmup();
    let wb = market(&cfg, 5, 3).warmup();
    assert_eq!(wa, wb);
}

#[test]
fn events_are_in_kernel_order_and_bars_are_valid() {
    let cfg = MarketConfig {
        catalyst_rate: 0.2,
        ..small()
    };
    let mut m = market(&cfg, 11, 4);
    let universe = m.universe().clone();
    let sessions = all_sessions(&mut m);
    let cal = UsEquityCalendar;
    let mut last_key = None;
    let mut catalysts = 0;
    for s in &sessions {
        assert!(cal.is_trading_day(s.day));
        let b = cal.session_bounds(s.day);
        let mut minutes = 0;
        for e in &s.events {
            let k = e.order_key();
            if let Some(prev) = last_key {
                assert!(prev <= k, "{prev:?} then {k:?}");
            }
            last_key = Some(k);
            match e {
                InputEvent::SessionOpen { ts, day } => {
                    assert_eq!(*ts, b.pre_open);
                    assert_eq!(*day, s.day);
                }
                InputEvent::SessionClose { ts, .. } => assert_eq!(*ts, b.close),
                InputEvent::Catalyst { item } => {
                    catalysts += 1;
                    assert!(item.headline.contains("Synthetic"));
                    assert!(item.ts < b.open);
                    assert_eq!(s.truth.symbols[item.symbol.index()].catalyst, Some(item.id));
                }
                InputEvent::MinuteClose { ts, bars, quotes } => {
                    minutes += 1;
                    assert_eq!(bars.len(), universe.len());
                    assert!(bars.windows(2).all(|w| w[0].0 < w[1].0));
                    assert!(quotes.windows(2).all(|w| w[0].0 < w[1].0));
                    for (id, bar) in bars {
                        assert_eq!(bar.ts.plus_minutes(1), *ts);
                        assert!(bar.is_valid(), "{id:?} {bar:?}");
                        let tick = universe.symbols[id.index()].tick;
                        for x in [bar.o, bar.h, bar.l, bar.c] {
                            assert!(tick_aligned(x, tick), "{x} not on tick {tick}");
                        }
                        let expect = if *ts <= b.open {
                            Session::Pre
                        } else {
                            Session::Regular
                        };
                        assert_eq!(bar.session, expect);
                    }
                    for (_, q) in quotes {
                        assert!(q.ask > q.bid && q.bid > 0.0 && q.bid_sz >= 1.0);
                        assert_eq!(q.ts, *ts);
                    }
                }
                InputEvent::HaltChange { .. } | InputEvent::Command { .. } => {}
            }
        }
        assert_eq!(minutes, 150 + 390);
        assert_eq!(s.truth.symbols.len(), universe.len());
    }
    assert!(catalysts > 0);
}

#[test]
fn early_close_and_no_premarket() {
    let cfg = MarketConfig {
        premarket: false,
        ..small()
    };
    // 2026-11-27 is the day after Thanksgiving, a 13:00 ET early close.
    let mut m = SyntheticMarket::new(&cfg, 3, day(2026, 11, 27), 1, &UsEquityCalendar).unwrap();
    let s = m.next_session().unwrap();
    let minutes = s
        .events
        .iter()
        .filter(|e| matches!(e, InputEvent::MinuteClose { .. }))
        .count();
    assert_eq!(minutes, 210);
    let b = UsEquityCalendar.session_bounds(s.day);
    // Catalyst items published before the open may precede `SessionOpen`.
    let open = s
        .events
        .iter()
        .find(|e| matches!(e, InputEvent::SessionOpen { .. }))
        .unwrap();
    assert_eq!(open.ts(), b.open);
    assert!(matches!(s.events.last(), Some(InputEvent::SessionClose { ts, .. }) if *ts == b.close));
    assert!(m.next_session().is_none());
}

#[test]
fn warmup_has_the_configured_shape() {
    let cfg = small();
    let mut m = market(&cfg, 2, 1);
    let w = m.warmup();
    let n = m.universe().len();
    assert_eq!(w.first_day, day(2026, 3, 2));
    assert_eq!(w.daily.len(), n);
    assert!(w.daily.iter().all(|d| d.len() == 6));
    assert!(w.daily_rv.iter().flatten().all(|v| *v >= 0.0 && v.is_finite()));
    assert_eq!(w.minute.len(), n);
    assert!(
        w.minute
            .iter()
            .all(|s| s.len() == 2 && s.iter().all(|d| d.len() == 540))
    );
    assert_eq!(w.benchmark_history.len(), 12);
    for (bar, rv) in &w.benchmark_history {
        assert!(bar.is_valid() && *rv > 0.0);
    }
    assert!(w.daily.iter().flatten().all(Bar::is_valid));
    // The daily bar is consistent with the last warm-up session's minute bars.
    let last_day = w.daily[3][5];
    let mins = &w.minute[3][1];
    let reg: Vec<&Bar> = mins.iter().filter(|b| b.session == Session::Regular).collect();
    assert_eq!(last_day.c, reg.last().unwrap().c);
    assert_eq!(last_day.h, reg.iter().map(|b| b.h).fold(f64::MIN, f64::max));
    // The benchmark's warm-up days precede the first session.
    let first = m.next_session().unwrap();
    assert_eq!(first.day, w.first_day);
    assert!(w.benchmark_history.last().unwrap().0.ts < first.events[0].ts());
    // Later calls do not regenerate.
    assert_eq!(m.warmup().daily, Vec::<Vec<Bar>>::new());
}

#[test]
fn truth_switch_does_not_change_events() {
    let cfg = small();
    let mut a = market(&cfg, 9, 2);
    let mut b = market(&cfg, 9, 2);
    b.set_truth_enabled(false);
    let sa = all_sessions(&mut a);
    let sb = all_sessions(&mut b);
    assert_eq!(hash_events(&sa), hash_events(&sb));
    assert!(sb.iter().all(|s| s.truth.symbols.is_empty()));
}

#[test]
fn splice_leaves_the_prefix_bit_identical() {
    let cfg = small();
    let base = all_sessions(&mut market(&cfg, 21, 4));
    let splice_day = base[1].day;
    let minute = 120;
    let spliced_cfg = MarketConfig {
        future_splice: Some(FutureSplice {
            day: splice_day,
            minute,
            seed: 999,
        }),
        ..cfg.clone()
    };
    let mut sm = market(&spliced_cfg, 21, 4);
    let wa = market(&cfg, 21, 4).warmup();
    assert_eq!(sm.warmup(), wa);
    let spliced = all_sessions(&mut sm);
    assert_eq!(
        serde_json::to_vec(&base[0].events).unwrap(),
        serde_json::to_vec(&spliced[0].events).unwrap()
    );
    let cut = UsEquityCalendar
        .session_bounds(splice_day)
        .open
        .plus_minutes(i64::from(minute));
    let before = |s: &SessionData| -> Vec<u8> {
        let ev: Vec<&InputEvent> = s.events.iter().filter(|e| e.ts() <= cut).collect();
        serde_json::to_vec(&ev).unwrap()
    };
    assert_eq!(before(&base[1]), before(&spliced[1]));
    let after = |s: &SessionData| -> Vec<u8> {
        let ev: Vec<&InputEvent> = s.events.iter().filter(|e| e.ts() > cut).collect();
        serde_json::to_vec(&ev).unwrap()
    };
    assert_ne!(after(&base[1]), after(&spliced[1]));
    assert_ne!(hash_events(&base[2..]), hash_events(&spliced[2..]));
    // The first spliced bar continues from the original price: no jump at the cut.
    let bar_at = |s: &SessionData, ts| {
        s.events.iter().find_map(|e| match e {
            InputEvent::MinuteClose { ts: t, bars, .. } if *t == ts => Some(bars[5].1),
            _ => None,
        })
    };
    let prev = bar_at(&spliced[1], cut).unwrap();
    let next = bar_at(&spliced[1], cut.plus_minutes(1)).unwrap();
    assert!((next.o / prev.c - 1.0).abs() < 0.05);
}

#[test]
fn invalid_configs_are_refused() {
    let cal = UsEquityCalendar;
    let start = day(2026, 3, 2);
    for cfg in [
        MarketConfig {
            version: 2,
            ..small()
        },
        MarketConfig {
            universe_size: 0,
            ..small()
        },
        MarketConfig {
            regime_speed: 0.0,
            ..small()
        },
        MarketConfig {
            regime_speed: 10.0,
            ..small()
        },
        MarketConfig {
            catalyst_rate: 1.5,
            ..small()
        },
        MarketConfig {
            intraday_history_days: 9,
            ..small()
        },
        MarketConfig {
            future_splice: Some(FutureSplice {
                day: day(2026, 3, 7),
                minute: 0,
                seed: 1,
            }),
            ..small()
        },
        MarketConfig {
            future_splice: Some(FutureSplice {
                day: start,
                minute: 390,
                seed: 1,
            }),
            ..small()
        },
        MarketConfig {
            scripts: vec![Script::DataFaults { rate: -0.1 }],
            ..small()
        },
    ] {
        assert!(SyntheticMarket::new(&cfg, 1, start, 2, &cal).is_err(), "{cfg:?}");
    }
}

#[test]
fn regime_tour_and_stress_gap() {
    let cfg = MarketConfig {
        scripts: vec![Script::RegimeTour, Script::StressGap { day_offset: 3 }],
        ..small()
    };
    let sessions = all_sessions(&mut market(&cfg, 4, 5));
    let regimes: Vec<RegimeState> = sessions.iter().map(|s| s.truth.regime).collect();
    assert_eq!(
        regimes,
        [
            RegimeState::Bull,
            RegimeState::Bull,
            RegimeState::Bull,
            RegimeState::Stress,
            RegimeState::Bull
        ]
    );
    // The stress day's benchmark gap is −4 σ_M,d: much larger in size than the other days'.
    let gaps: Vec<f64> = sessions.iter().map(|s| s.truth.symbols[0].gap).collect();
    assert!(gaps[3] < -0.05, "{gaps:?}");
    for (i, g) in gaps.iter().enumerate() {
        if i != 3 {
            assert!(g.abs() < gaps[3].abs() / 2.0, "{gaps:?}");
        }
    }
}

#[test]
fn day_type_gallery_and_force() {
    let cfg = MarketConfig {
        scripts: vec![
            Script::DayTypeGallery,
            Script::Force {
                symbol: SymbolId(9),
                day_offset: 1,
                episode: Some(PatternKind::BlowOff),
                day_type: Some(PatternKind::SpikeFade),
            },
        ],
        ..small()
    };
    let sessions = all_sessions(&mut market(&cfg, 8, 3));
    for s in &sessions {
        for (k, kind) in PatternKind::INTRADAY.iter().enumerate() {
            assert_eq!(s.truth.symbols[k + 1].day_type, *kind);
        }
        let up = &s.truth.symbols[2];
        assert!(up.knots.last().unwrap().1 >= 1.0 + 1.2 * 2.0 / 3.0 - 1e-12);
    }
    let forced = &sessions[1].truth.symbols[9];
    assert_eq!(
        (forced.episode, forced.day_type, forced.episode_day),
        (PatternKind::BlowOff, PatternKind::SpikeFade, 0)
    );
    // A BlowOff lasts one session and is followed by a Selloff.
    assert_eq!(sessions[2].truth.symbols[9].episode, PatternKind::Selloff);
}

#[test]
fn pump_classic_runs_its_timeline() {
    let probe = market(
        &MarketConfig {
            universe_size: 200,
            ..small()
        },
        13,
        1,
    );
    let nano = probe
        .universe()
        .symbols
        .iter()
        .find(|s| s.archetype == Archetype::NanoCap)
        .unwrap()
        .id;
    let cfg = MarketConfig {
        universe_size: 200,
        scripts: vec![Script::PumpClassic { symbol: nano }],
        ..small()
    };
    let mut m = market(&cfg, 13, 15);
    let sessions = all_sessions(&mut m);
    let truth: Vec<_> = sessions
        .iter()
        .map(|s| s.truth.symbols[nano.index()].clone())
        .collect();
    for t in &truth[..6] {
        assert_eq!(t.episode, PatternKind::Consolidation);
    }
    for t in &truth[6..9] {
        assert_eq!(
            (t.episode, t.day_type),
            (PatternKind::Rally, PatternKind::TrendUp)
        );
        assert!(t.catalyst.is_some() && t.gap > 0.0);
    }
    assert_eq!(truth[9].episode, PatternKind::BlowOff);
    assert!(truth[9].halts >= 1, "the blow-off day halts");
    for t in &truth[10..15] {
        assert_eq!(t.episode, PatternKind::Selloff);
    }
    let promotions = sessions
        .iter()
        .flat_map(|s| &s.events)
        .filter(|e| matches!(e, InputEvent::Catalyst { item } if item.symbol == nano && item.kind == CatalystKind::Promotion))
        .count();
    assert!(promotions >= 3);
    let daily = |s: &SessionData| -> (f64, f64, f64) {
        let mut v = 0.0;
        let (mut first, mut last) = (None, 0.0);
        for e in &s.events {
            if let InputEvent::MinuteClose { bars, .. } = e {
                let b = bars[nano.index()].1;
                if b.session == Session::Regular {
                    v += b.v;
                    first.get_or_insert(b.o);
                    last = b.c;
                }
            }
        }
        (v, first.unwrap(), last)
    };
    let vol_cons = daily(&sessions[2]).0;
    let vol_pump = daily(&sessions[7]).0;
    assert!(vol_pump > 4.0 * vol_cons, "{vol_pump} vs {vol_cons}");
    let peak = daily(&sessions[9]).1.max(daily(&sessions[9]).2);
    let end = daily(&sessions[14]).2;
    assert!(end < 0.6 * peak, "selloff from {peak} to {end}");
}

#[test]
fn data_faults_break_bars_at_the_boundary_only() {
    let clean_cfg = small();
    let cfg = MarketConfig {
        scripts: vec![Script::DataFaults { rate: 0.02 }],
        ..small()
    };
    let clean = all_sessions(&mut market(&clean_cfg, 17, 1));
    let faulty = all_sessions(&mut market(&cfg, 17, 1));
    assert_eq!(clean[0].truth, faulty[0].truth);
    let (mut invalid, mut short, mut long, mut unordered) = (0, 0, 0, 0);
    for e in &faulty[0].events {
        if let InputEvent::MinuteClose { bars, .. } = e {
            invalid += bars.iter().filter(|(_, b)| !b.is_valid()).count();
            short += usize::from(bars.len() < 30);
            long += usize::from(bars.len() > 30);
            unordered += usize::from(bars.windows(2).any(|w| w[0].0 >= w[1].0));
        }
    }
    assert!(
        invalid > 0 && short > 0 && long > 0 && unordered > 0,
        "{invalid} {short} {long} {unordered}"
    );
}

#[test]
fn streamed_warmup_hands_over_the_same_rows_and_keeps_none() {
    let cfg = small();
    let full = market(&cfg, 9, 2).warmup();
    let mut m = market(&cfg, 9, 2);
    let mut sessions: Vec<Vec<Vec<Bar>>> = Vec::new();
    let streamed = m.warmup_streamed(&mut |rows| sessions.push(rows.to_vec()));
    // The same daily part; no minute bars kept.
    assert_eq!(streamed.daily, full.daily);
    assert_eq!(streamed.daily_rv, full.daily_rv);
    assert_eq!(streamed.benchmark_history, full.benchmark_history);
    assert_eq!(streamed.first_day, full.first_day);
    assert!(streamed.minute.iter().all(Vec::is_empty));
    assert_eq!(streamed.minute.len(), full.minute.len());
    // The rows handed over, session by session, are `warmup().minute` transposed.
    assert_eq!(sessions.len(), cfg.intraday_history_days as usize);
    for (k, rows) in sessions.iter().enumerate() {
        assert_eq!(rows.len(), full.minute.len());
        for (s, row) in rows.iter().enumerate() {
            assert_eq!(row, &full.minute[s][k], "session {k} symbol {s}");
        }
    }
    // Sessions after the warm-up are unchanged, and a second call hands nothing over.
    let mut calls = 0;
    let again = m.warmup_streamed(&mut |_| calls += 1);
    assert_eq!(calls, 0);
    assert_eq!(again.daily, Vec::<Vec<Bar>>::new());
    let mut plain = market(&cfg, 9, 2);
    plain.warmup();
    assert_eq!(
        hash_events(&all_sessions(&mut m)),
        hash_events(&all_sessions(&mut plain))
    );
}
