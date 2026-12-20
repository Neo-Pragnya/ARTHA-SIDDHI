//! Statistical targets of docs/05 §11, measured over seeds 1–10, 200 symbols, 250 sessions.
//!
//! Slow: run in release with `make market-stats`
//! (`cargo test --release -p artha-market --test stats -- --ignored --nocapture`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

use artha_core::calendar::UsEquityCalendar;
use artha_core::config::MarketConfig;
use artha_core::events::InputEvent;
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::market::{Archetype, Bar};
use artha_core::time::{Session, TradingDay};
use artha_market::tables::regime as regime_table;
use artha_market::{MarketProvider, SyntheticMarket};

const SEEDS: std::ops::RangeInclusive<u64> = 1..=10;
const SESSIONS: u32 = 250;

fn start() -> TradingDay {
    TradingDay::from_ymd(2026, 1, 5).unwrap()
}

/// Streaming lag-1 autocorrelation of a series made of separate segments.
#[derive(Default, Clone)]
struct Ac1 {
    n: f64,
    sx: f64,
    sxx: f64,
    np: f64,
    sxy: f64,
    prev: Option<f64>,
}

impl Ac1 {
    fn reset_segment(&mut self) {
        self.prev = None;
    }
    fn push(&mut self, x: f64) {
        self.n += 1.0;
        self.sx += x;
        self.sxx += x * x;
        if let Some(p) = self.prev {
            self.np += 1.0;
            self.sxy += p * x;
        }
        self.prev = Some(x);
    }
    fn value(&self) -> f64 {
        let m = self.sx / self.n;
        let var = self.sxx / self.n - m * m;
        (self.sxy / self.np - m * m) / var
    }
}

fn excess_kurtosis(x: &[f64]) -> f64 {
    let n = x.len() as f64;
    let m = x.iter().sum::<f64>() / n;
    let v = x.iter().map(|a| (a - m).powi(2)).sum::<f64>() / n;
    let k = x.iter().map(|a| (a - m).powi(4)).sum::<f64>() / n;
    k / (v * v) - 3.0
}

fn ac1(x: &[f64]) -> f64 {
    let mut a = Ac1::default();
    for v in x {
        a.push(*v);
    }
    a.value()
}

fn mean_pairwise_corr(cols: &[Vec<f64>]) -> f64 {
    // cols[s] = returns of symbol s over the selected days.
    let z: Vec<Vec<f64>> = cols
        .iter()
        .map(|c| {
            let n = c.len() as f64;
            let m = c.iter().sum::<f64>() / n;
            let sd = (c.iter().map(|a| (a - m).powi(2)).sum::<f64>() / n).sqrt();
            c.iter().map(|a| (a - m) / sd).collect()
        })
        .collect();
    let (mut s, mut k) = (0.0, 0.0);
    for i in 0..z.len() {
        for j in i + 1..z.len() {
            let n = z[i].len() as f64;
            s += z[i].iter().zip(&z[j]).map(|(a, b)| a * b).sum::<f64>() / n;
            k += 1.0;
        }
    }
    s / k
}

fn median(mut x: Vec<f64>) -> f64 {
    x.sort_by(f64::total_cmp);
    x[x.len() / 2]
}

/// Everything measured for one seed.
#[derive(Default, Debug, Clone)]
struct SeedStats {
    invalid_bars: usize,
    unaligned: usize,
    bars: usize,
    kurt_share: f64,
    ac_min_abs: f64,
    ac_day_abs: f64,
    season: f64,
    corr_bull: Option<f64>,
    corr_stress: Option<f64>,
    corr_bull_by_size: [f64; 3],
    bull_days: usize,
    stress_days: usize,
    trend_up: (u32, u32),
    spike_hod: (u32, u32),
    spike_mid: (u32, u32),
    range: (u32, u32),
    volume_share: f64,
}

fn measure(seed: u64) -> SeedStats {
    let cfg = MarketConfig {
        intraday_history_days: 0,
        ..MarketConfig::default()
    };
    let mut m = SyntheticMarket::new(&cfg, seed, start(), SESSIONS, &UsEquityCalendar).unwrap();
    let universe = m.universe().clone();
    let n = universe.len();
    let mut st = SeedStats::default();
    let mut daily_close: Vec<Vec<f64>> = vec![Vec::new(); n];
    let mut regimes = Vec::new();
    let mut min_ac = vec![Ac1::default(); n];
    let mut open_sq = vec![0.0; n];
    let mut noon_sq = vec![0.0; n];
    let (mut v_edge, mut v_all) = (0.0, 0.0);
    let mut day_bars: Vec<Vec<Bar>> = vec![Vec::with_capacity(390); n];
    while let Some(s) = m.next_session() {
        regimes.push(s.truth.regime);
        for b in &mut day_bars {
            b.clear();
        }
        for e in &s.events {
            if let InputEvent::MinuteClose { bars, .. } = e {
                for (id, bar) in bars {
                    st.bars += 1;
                    if !bar.is_valid() {
                        st.invalid_bars += 1;
                    }
                    let tick = universe.symbols[id.index()].tick;
                    if [bar.o, bar.h, bar.l, bar.c]
                        .iter()
                        .any(|x| ((x / tick) - (x / tick).round()).abs() > 1e-6)
                    {
                        st.unaligned += 1;
                    }
                    if bar.session == Session::Regular {
                        day_bars[id.index()].push(*bar);
                    }
                }
            }
        }
        for (sym, bars) in day_bars.iter().enumerate() {
            let nb = bars.len();
            min_ac[sym].reset_segment();
            let mut prev = bars[0].o;
            for (t, b) in bars.iter().enumerate() {
                let r = (b.c / prev).ln();
                prev = b.c;
                if sym > 0 {
                    min_ac[sym].push(r.abs());
                    if t < 30 {
                        open_sq[sym] += r * r;
                    } else if (150..180).contains(&t) {
                        noon_sq[sym] += r * r;
                    }
                    v_all += b.v;
                    if t < 30 || t >= nb - 30 {
                        v_edge += b.v;
                    }
                }
            }
            daily_close[sym].push(bars[nb - 1].c);
            if sym == 0 {
                continue;
            }
            let truth = &s.truth.symbols[sym];
            let (o, c) = (bars[0].o, bars[nb - 1].c);
            let h = bars.iter().map(|b| b.h).fold(f64::MIN, f64::max);
            let l = bars.iter().map(|b| b.l).fold(f64::MAX, f64::min);
            match truth.day_type {
                PatternKind::TrendUp => {
                    st.trend_up.1 += 1;
                    if h > l && (c - l) / (h - l) >= 0.75 {
                        st.trend_up.0 += 1;
                    }
                }
                PatternKind::SpikeFade => {
                    st.spike_hod.1 += 1;
                    st.spike_mid.1 += 1;
                    if truth.hod_min < 90 {
                        st.spike_hod.0 += 1;
                    }
                    if c < f64::midpoint(o, h) {
                        st.spike_mid.0 += 1;
                    }
                }
                PatternKind::Range => {
                    st.range.1 += 1;
                    if (c / o).ln().abs() < 0.8 * truth.sigma_day {
                        st.range.0 += 1;
                    }
                }
                _ => {}
            }
        }
    }
    let rets: Vec<Vec<f64>> = daily_close
        .iter()
        .map(|c| c.windows(2).map(|w| (w[1] / w[0]).ln()).collect())
        .collect();
    let syms = 1..n;
    st.kurt_share = syms.clone().filter(|&s| excess_kurtosis(&rets[s]) > 1.0).count() as f64 / (n - 1) as f64;
    st.ac_min_abs = median(syms.clone().map(|s| min_ac[s].value()).collect());
    st.ac_day_abs = median(
        syms.clone()
            .map(|s| ac1(&rets[s].iter().map(|x| x.abs()).collect::<Vec<_>>()))
            .collect(),
    );
    st.season = median(syms.clone().map(|s| open_sq[s] / noon_sq[s]).collect());
    st.volume_share = v_edge / v_all;
    // Return of day d (close d−1 → close d) belongs to day d's regime.
    let pick = |want: RegimeState| -> (usize, Option<f64>) {
        let days: Vec<usize> = (1..regimes.len()).filter(|&d| regimes[d] == want).collect();
        if days.len() < 8 {
            return (days.len(), None);
        }
        let cols: Vec<Vec<f64>> = syms
            .clone()
            .map(|s| days.iter().map(|&d| rets[s][d - 1]).collect())
            .collect();
        (days.len(), Some(mean_pairwise_corr(&cols)))
    };
    (st.bull_days, st.corr_bull) = pick(RegimeState::Bull);
    // Breakdown by size class, to show where the universe mean comes from.
    let bull_days: Vec<usize> = (1..regimes.len())
        .filter(|&d| regimes[d] == RegimeState::Bull)
        .collect();
    for (k, a) in [Archetype::LargeCap, Archetype::MidCap, Archetype::SmallCap]
        .into_iter()
        .enumerate()
    {
        let cols: Vec<Vec<f64>> = syms
            .clone()
            .filter(|&s| universe.symbols[s].archetype == a)
            .map(|s| bull_days.iter().map(|&d| rets[s][d - 1]).collect())
            .collect();
        st.corr_bull_by_size[k] = mean_pairwise_corr(&cols);
    }
    (st.stress_days, st.corr_stress) = pick(RegimeState::Stress);
    st
}

fn share((a, b): (u32, u32)) -> f64 {
    f64::from(a) / f64::from(b.max(1))
}

#[test]
#[ignore = "slow: run with `make market-stats` (release build)"]
fn statistical_targets_over_seeds_1_to_10() {
    let stats: Vec<SeedStats> = std::thread::scope(|sc| {
        SEEDS
            .map(|seed| sc.spawn(move || measure(seed)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect()
    });
    let mut fails = Vec::new();
    let mut check = |name: &str, ok: bool, detail: String| {
        println!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            fails.push(name.to_string());
        }
    };
    let sum =
        |f: &dyn Fn(&SeedStats) -> (u32, u32)| stats.iter().fold((0, 0), |a, s| (a.0 + f(s).0, a.1 + f(s).1));
    let bars: usize = stats.iter().map(|s| s.bars).sum();
    let invalid: usize = stats.iter().map(|s| s.invalid_bars).sum();
    let unaligned: usize = stats.iter().map(|s| s.unaligned).sum();
    check(
        "bar invariants",
        invalid == 0 && unaligned == 0,
        format!("{bars} bars, {invalid} invalid, {unaligned} off-tick"),
    );
    let kurt: Vec<f64> = stats.iter().map(|s| s.kurt_share).collect();
    let kurt_all = kurt.iter().sum::<f64>() / kurt.len() as f64;
    check(
        "fat tails (share of symbols with excess kurtosis > 1 ≥ 0.80)",
        kurt_all >= 0.8,
        format!("mean {kurt_all:.3}, per seed {kurt:.2?}"),
    );
    let acm: Vec<f64> = stats.iter().map(|s| s.ac_min_abs).collect();
    let acd: Vec<f64> = stats.iter().map(|s| s.ac_day_abs).collect();
    check(
        "clustering, |1-min| lag-1 AC > 0.10 (median symbol)",
        acm.iter().all(|x| *x > 0.10),
        format!("{acm:.3?}"),
    );
    check(
        "clustering, |daily| lag-1 AC > 0.05 (median symbol)",
        acd.iter().all(|x| *x > 0.05),
        format!("{acd:.3?}"),
    );
    let sea: Vec<f64> = stats.iter().map(|s| s.season).collect();
    check(
        "seasonality, var(first 30) / var(12:00–12:30) in [2, 6]",
        sea.iter().all(|x| (2.0..=6.0).contains(x)),
        format!("{sea:.2?}"),
    );
    // Correlation: pooled over seeds with enough days in the regime.
    let bull: Vec<f64> = stats.iter().filter_map(|s| s.corr_bull).collect();
    let stress: Vec<f64> = stats.iter().filter_map(|s| s.corr_stress).collect();
    let mb = bull.iter().sum::<f64>() / bull.len().max(1) as f64;
    let ms = stress.iter().sum::<f64>() / stress.len().max(1) as f64;
    let days_b: Vec<usize> = stats.iter().map(|s| s.bull_days).collect();
    let days_s: Vec<usize> = stats.iter().map(|s| s.stress_days).collect();
    check(
        "correlation in Bull in [0.15, 0.40]",
        (0.15..=0.40).contains(&mb),
        format!(
            "mean {mb:.3} over {} seeds; per seed {bull:.3?}; Bull days {days_b:?}",
            bull.len()
        ),
    );
    let by_size: Vec<[f64; 3]> = stats.iter().map(|s| s.corr_bull_by_size).collect();
    println!("     Bull correlation within LargeCap / MidCap / SmallCap per seed: {by_size:.3?}");
    check(
        "correlation in Stress ≥ Bull + 0.15",
        !stress.is_empty() && ms >= mb + 0.15,
        format!(
            "mean {ms:.3} over {} seeds with ≥ 8 Stress days; per seed {stress:.3?}; Stress days {days_s:?}",
            stress.len()
        ),
    );
    let tu = sum(&|s| s.trend_up);
    let sh = sum(&|s| s.spike_hod);
    let sm = sum(&|s| s.spike_mid);
    let rg = sum(&|s| s.range);
    check(
        "TrendUp close in top quartile > 55%",
        share(tu) > 0.55,
        format!("{:.3} of {}", share(tu), tu.1),
    );
    check(
        "SpikeFade high before 11:00 > 75%",
        share(sh) > 0.75,
        format!("{:.3} of {}", share(sh), sh.1),
    );
    check(
        "SpikeFade close below mid of open-to-high > 60%",
        share(sm) > 0.60,
        format!("{:.3} of {}", share(sm), sm.1),
    );
    check(
        "Range |open-to-close| < 0.8 σ_day > 65%",
        share(rg) > 0.65,
        format!("{:.3} of {}", share(rg), rg.1),
    );
    let vs: Vec<f64> = stats.iter().map(|s| s.volume_share).collect();
    check(
        "first and last 30 minutes > 25% of regular volume",
        vs.iter().all(|x| *x > 0.25),
        format!("{vs:.3?}"),
    );
    assert!(fails.is_empty(), "targets missed: {fails:?}");
}

#[test]
#[ignore = "slow: run with `make market-stats` (release build)"]
fn regime_frequencies_over_5000_sessions() {
    let stationary = regime_table::stationary(&regime_table::transition(1.0));
    let cfg = MarketConfig {
        universe_size: 1,
        warmup_days: 0,
        regime_history_days: 0,
        intraday_history_days: 0,
        premarket: false,
        ..MarketConfig::default()
    };
    let results: Vec<[f64; 4]> = std::thread::scope(|sc| {
        SEEDS
            .map(|seed| {
                let cfg = cfg.clone();
                sc.spawn(move || {
                    let mut m = SyntheticMarket::new(&cfg, seed, start(), 5_000, &UsEquityCalendar).unwrap();
                    let mut c = [0.0; 4];
                    while let Some(s) = m.next_session() {
                        c[regime_table::index(s.truth.regime)] += 1.0;
                    }
                    c.map(|x| x / 5_000.0)
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect()
    });
    println!("stationary {stationary:.3?}");
    let mut worst = 0.0f64;
    for (seed, r) in SEEDS.zip(&results) {
        println!("seed {seed}: {r:.3?}");
        for i in 0..4 {
            worst = worst.max((r[i] - stationary[i]).abs());
        }
    }
    println!(
        "{} regime frequencies: worst deviation {worst:.3} (target ±0.08)",
        if worst <= 0.08 { "PASS" } else { "FAIL" }
    );
    assert!(worst <= 0.08);
}
