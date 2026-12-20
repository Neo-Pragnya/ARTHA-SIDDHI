//! The symbol-day scripts of the case library (docs/05 §9, WP-46): `path`, `halt`, `spread`,
//! `volume` and `stale`. Each changes one symbol on one session and nothing else.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::config::{MarketConfig, Script};
use artha_core::events::InputEvent;
use artha_core::ids::SymbolId;
use artha_core::market::{Bar, HaltCode, Quote};
use artha_core::time::{MINUTE_MS, TradingDay, Ts};
use artha_market::scripted::line_at;
use artha_market::{MarketProvider, SessionData, SyntheticMarket};

const SYM: SymbolId = SymbolId(3);

fn start() -> TradingDay {
    TradingDay::from_ymd(2026, 3, 2).unwrap()
}

fn cfg(scripts: Vec<Script>) -> MarketConfig {
    MarketConfig {
        universe_size: 12,
        warmup_days: 6,
        regime_history_days: 12,
        intraday_history_days: 2,
        scripts,
        ..MarketConfig::default()
    }
}

fn sessions(scripts: Vec<Script>, n: u32) -> Vec<SessionData> {
    let mut m = SyntheticMarket::new(&cfg(scripts), 7, start(), n, &UsEquityCalendar).unwrap();
    std::iter::from_fn(|| m.next_session()).collect()
}

/// Regular-session bars of `sym` with their minute of session, in order.
fn bars_of(s: &SessionData, sym: SymbolId) -> Vec<(u16, Bar)> {
    let open = UsEquityCalendar.session_bounds(s.day).open;
    s.events
        .iter()
        .filter_map(|e| match e {
            InputEvent::MinuteClose { ts, bars, .. } if *ts > open => bars
                .iter()
                .find(|(x, _)| *x == sym)
                .map(|(_, b)| (((ts.ms_since(open) / MINUTE_MS) - 1) as u16, *b)),
            _ => None,
        })
        .collect()
}

fn quotes_of(s: &SessionData, sym: SymbolId) -> Vec<(Ts, Quote)> {
    s.events
        .iter()
        .filter_map(|e| match e {
            InputEvent::MinuteClose { ts, quotes, .. } => {
                quotes.iter().find(|(x, _)| *x == sym).map(|(_, q)| (*ts, *q))
            }
            _ => None,
        })
        .collect()
}

/// Every event with everything about `sym` removed, as JSON.
fn without(s: &SessionData, sym: SymbolId) -> String {
    let evs: Vec<InputEvent> = s
        .events
        .iter()
        .filter(|e| e.symbol() != Some(sym))
        .map(|e| match e {
            InputEvent::MinuteClose { ts, bars, quotes } => InputEvent::MinuteClose {
                ts: *ts,
                bars: bars.iter().filter(|(x, _)| *x != sym).copied().collect(),
                quotes: quotes.iter().filter(|(x, _)| *x != sym).copied().collect(),
            },
            other => other.clone(),
        })
        .collect();
    serde_json::to_string(&evs).unwrap()
}

fn path(noise: f64) -> Script {
    Script::Path {
        symbol: SYM,
        day_offset: 1,
        waypoints: vec![(0, 50.0), (45, 50.8), (200, 51.4), (390, 51.1)],
        noise,
        volume_mult: vec![],
        open_gap: true,
    }
}

#[test]
fn a_noiseless_path_puts_every_close_on_the_line_and_leaves_the_rest_alone() {
    let base = sessions(vec![], 3);
    let with = sessions(vec![path(0.0)], 3);
    let tick = 0.01;
    let wp = [(0.0, 50.0), (45.0, 50.8), (200.0, 51.4), (390.0, 51.1)];
    let bars = bars_of(&with[1], SYM);
    assert_eq!(bars.len(), 390);
    for (r, b) in &bars {
        let want = (line_at(&wp, f64::from(*r) + 1.0) / tick).round() * tick;
        assert!((b.c - want).abs() < 1e-9, "minute {r}: close {} line {want}", b.c);
        assert!(b.n > 0 && b.v > 0.0, "no no-trade minute on a scripted path");
        assert!(b.is_valid());
    }
    // The open of the session is the line a quarter-minute in; the gap is from the previous close.
    assert!((bars[0].1.o - 50.0).abs() < 0.011);
    let truth = with[1].truth.symbols.iter().find(|t| t.symbol == SYM).unwrap();
    assert!(truth.scripted);
    let prev = bars_of(&with[0], SYM).last().unwrap().1.c;
    assert!((truth.gap - (50.0f64 / prev).ln()).abs() < 1e-3);
    // Other symbols, the benchmark and the other days are bit-identical.
    for d in 0..3 {
        assert_eq!(without(&base[d], SYM), without(&with[d], SYM), "day {d}");
    }
    assert_eq!(
        serde_json::to_string(&base[0].events).unwrap(),
        serde_json::to_string(&with[0].events).unwrap()
    );
    assert!(!base[1].truth.symbols.iter().any(|t| t.scripted));
}

#[test]
fn noise_keeps_a_wiggle_around_the_line_and_relative_prices_start_at_the_close() {
    let with = sessions(vec![path(0.5)], 2);
    let wp = [(0.0, 50.0), (45.0, 50.8), (200.0, 51.4), (390.0, 51.1)];
    let dev: f64 = bars_of(&with[1], SYM)
        .iter()
        .map(|(r, b)| (b.c - line_at(&wp, f64::from(*r) + 1.0)).abs())
        .fold(0.0, f64::max);
    assert!(dev > 0.02, "noise 0.5 leaves some wiggle ({dev})");
    let rel = Script::Path {
        symbol: SYM,
        day_offset: 1,
        waypoints: vec![(0, 100.0), (390, 110.0)],
        noise: 0.0,
        volume_mult: vec![(0, 3.0)],
        open_gap: false,
    };
    let base = sessions(vec![], 2);
    let s = sessions(vec![rel], 2);
    let prev = bars_of(&s[0], SYM).last().unwrap().1.c;
    let last = bars_of(&s[1], SYM).last().unwrap().1.c;
    assert!((last / prev - 1.10).abs() < 0.002, "relative line ends 10 % up");
    let v_base: f64 = bars_of(&base[1], SYM).iter().map(|(_, b)| b.v).sum();
    let v_s: f64 = bars_of(&s[1], SYM).iter().map(|(_, b)| b.v).sum();
    assert!(
        v_s > 2.0 * v_base,
        "volume_mult 3 triples the volume ({v_base} -> {v_s})"
    );
}

#[test]
fn a_scripted_halt_stops_the_symbol_for_its_minutes() {
    let s = sessions(
        vec![Script::Halt {
            symbol: SYM,
            day_offset: 0,
            minute: 100,
            minutes: 7,
        }],
        1,
    );
    let base = sessions(vec![], 1);
    let open = UsEquityCalendar.session_bounds(s[0].day).open;
    let halts: Vec<_> = s[0]
        .events
        .iter()
        .filter_map(|e| match e {
            InputEvent::HaltChange { halt } if halt.symbol == SYM => Some(*halt),
            _ => None,
        })
        .collect();
    let scripted: Vec<_> = halts.iter().filter(|h| h.code == HaltCode::NewsPending).collect();
    assert_eq!(scripted.len(), 2);
    assert_eq!(scripted[0].start, open.plus_minutes(101));
    assert_eq!(scripted[1].end, Some(open.plus_minutes(108)));
    let bars = bars_of(&s[0], SYM);
    for (r, b) in &bars {
        if (101..108).contains(r) {
            assert_eq!(b.n, 0, "flat bar in the halt at minute {r}");
        }
    }
    let quoted: Vec<Ts> = quotes_of(&s[0], SYM).iter().map(|(t, _)| *t).collect();
    for r in 101..108u16 {
        assert!(!quoted.contains(&open.plus_minutes(i64::from(r) + 1)));
    }
    assert!(
        quoted.contains(&open.plus_minutes(109)),
        "quotes resume after the reopening bar"
    );
    assert_eq!(without(&base[0], SYM), without(&s[0], SYM));
}

#[test]
fn spread_and_volume_scripts_change_only_their_symbol_day() {
    let base = sessions(vec![], 2);
    let s = sessions(
        vec![
            Script::Spread {
                symbol: SYM,
                day_offset: 1,
                bps: 80.0,
            },
            Script::Volume {
                symbol: SYM,
                day_offset: 1,
                mult: 4.0,
            },
        ],
        2,
    );
    let width = |d: &SessionData| -> f64 {
        let q = quotes_of(d, SYM);
        let mid = &q[q.len() / 2].1;
        (mid.ask - mid.bid) / f64::midpoint(mid.ask, mid.bid) * 1e4
    };
    assert!(width(&s[1]) > 60.0, "spread {} bps", width(&s[1]));
    assert!(width(&base[1]) < 60.0);
    let vol = |d: &SessionData| -> f64 { bars_of(d, SYM).iter().map(|(_, b)| b.v).sum() };
    let ratio = vol(&s[1]) / vol(&base[1]);
    assert!((ratio - 4.0).abs() < 0.05, "volume ratio {ratio}");
    assert_eq!(without(&base[1], SYM), without(&s[1], SYM));
    assert_eq!(
        serde_json::to_string(&base[0].events).unwrap(),
        serde_json::to_string(&s[0].events).unwrap()
    );
}

#[test]
fn a_stale_window_delivers_no_bars_and_then_resumes() {
    let base = sessions(vec![], 1);
    let s = sessions(
        vec![Script::Stale {
            symbol: SYM,
            day_offset: 0,
            from_minute: 60,
            minutes: 10,
        }],
        1,
    );
    let minutes: Vec<u16> = bars_of(&s[0], SYM).iter().map(|(r, _)| *r).collect();
    for r in 60..70 {
        assert!(!minutes.contains(&r), "no bar at minute {r}");
    }
    assert!(minutes.contains(&59) && minutes.contains(&70));
    assert_eq!(minutes.len(), 380);
    // The bar after the gap is the one the market would have delivered.
    let b70 = |d: &SessionData| bars_of(d, SYM).into_iter().find(|(r, _)| *r == 70).unwrap().1;
    assert_eq!(b70(&s[0]), b70(&base[0]));
    assert_eq!(without(&base[0], SYM), without(&s[0], SYM));
}

#[test]
fn bad_scripts_are_refused() {
    let bad = |sc: Script| {
        SyntheticMarket::new(&cfg(vec![sc]), 7, start(), 1, &UsEquityCalendar).unwrap_err();
    };
    bad(Script::Path {
        symbol: SymbolId(0),
        day_offset: 0,
        waypoints: vec![(0, 10.0)],
        noise: 0.0,
        volume_mult: vec![],
        open_gap: true,
    });
    bad(Script::Path {
        symbol: SYM,
        day_offset: 0,
        waypoints: vec![(10, 10.0), (5, 11.0)],
        noise: 0.0,
        volume_mult: vec![],
        open_gap: true,
    });
    bad(Script::Path {
        symbol: SYM,
        day_offset: 0,
        waypoints: vec![(0, 10.0)],
        noise: 1.5,
        volume_mult: vec![],
        open_gap: true,
    });
    bad(Script::Halt {
        symbol: SYM,
        day_offset: 0,
        minute: 385,
        minutes: 10,
    });
    bad(Script::Spread {
        symbol: SymbolId(99),
        day_offset: 0,
        bps: 10.0,
    });
    bad(Script::Volume {
        symbol: SYM,
        day_offset: 0,
        mult: 0.0,
    });
    bad(Script::Stale {
        symbol: SYM,
        day_offset: 0,
        from_minute: 10,
        minutes: 0,
    });
}

#[test]
fn scripts_round_trip_through_json_with_their_defaults() {
    let s: Script = serde_json::from_str(
        r#"{"type":"path","symbol":3,"day_offset":0,"waypoints":[[0,50.0],[390,51.0]]}"#,
    )
    .unwrap();
    assert_eq!(
        s,
        Script::Path {
            symbol: SYM,
            day_offset: 0,
            waypoints: vec![(0, 50.0), (390, 51.0)],
            noise: 0.0,
            volume_mult: vec![],
            open_gap: true,
        }
    );
    let back = serde_json::to_string(&s).unwrap();
    assert!(!back.contains("open_gap") && !back.contains("volume_mult"));
    let _ = UsEquityCalendar.next_trading_day(start());
}
