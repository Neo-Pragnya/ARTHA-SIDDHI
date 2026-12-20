//! Comparing two backtest reports seed by seed (docs/11 §4.4, WP-46).
//!
//! Paired: both reports ran the same seeds on the same market, so the difference per seed removes
//! the market's own variation; the mean difference gets a 90 % interval from an iid bootstrap over
//! seeds (2,000 resamples, a fixed seed, so the interval is reproducible). Unpaired: the two
//! samples are resampled independently and the interval is of `mean(b) − mean(a)`. Fewer than two
//! seeds give no interval.

use artha_core::eval::{ComparedMetric, Comparison, SYNTHETIC_NOTICE, SeedResult, SeedValue};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Bootstrap resamples behind each interval.
pub const COMPARE_RESAMPLES: u32 = 2000;
/// Seed of the comparison bootstrap.
pub const COMPARE_SEED: u64 = 46;

type Metric = (&'static str, fn(&SeedResult) -> Option<f64>);

/// The metrics compared, in order.
pub const METRICS: [Metric; 4] = [
    ("net_return", |s| Some(s.summary.net_return)),
    ("expectancy_r", |s| s.summary.overall.expectancy_r),
    ("max_drawdown", |s| Some(s.summary.max_drawdown)),
    ("trades", |s| Some(f64::from(s.summary.overall.trades))),
];

fn mean(x: &[f64]) -> Option<f64> {
    (!x.is_empty()).then(|| x.iter().sum::<f64>() / x.len() as f64)
}

fn percentile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let i = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted.get(i).copied()
}

fn resample(rng: &mut ChaCha8Rng, x: &[f64]) -> f64 {
    let n = x.len();
    (0..n).map(|_| x[rng.random_range(0..n)]).sum::<f64>() / n as f64
}

/// 90 % interval of `mean(b) − mean(a)`; with `a` empty, of `mean(b)` (the paired case passes the
/// differences as `b`).
fn interval(a: &[f64], b: &[f64]) -> (Option<f64>, Option<f64>) {
    if b.len() < 2 || (!a.is_empty() && a.len() < 2) {
        return (None, None);
    }
    let mut rng = ChaCha8Rng::seed_from_u64(COMPARE_SEED);
    let mut stats: Vec<f64> = (0..COMPARE_RESAMPLES)
        .map(|_| {
            let mb = resample(&mut rng, b);
            if a.is_empty() {
                mb
            } else {
                mb - resample(&mut rng, a)
            }
        })
        .collect();
    stats.sort_by(f64::total_cmp);
    (percentile(&stats, 0.05), percentile(&stats, 0.95))
}

/// Compares the seeds of report A with those of report B.
pub fn compare(
    report_a: &str,
    a: &[SeedResult],
    report_b: &str,
    b: &[SeedResult],
    paired: bool,
) -> Comparison {
    let mut seeds: Vec<u64> = a.iter().chain(b).map(|s| s.seed).collect();
    seeds.sort_unstable();
    seeds.dedup();
    let find = |list: &[SeedResult], seed: u64| list.iter().find(|s| s.seed == seed).cloned();
    let metrics = METRICS
        .iter()
        .map(|(name, f)| {
            let per_seed: Vec<SeedValue> = seeds
                .iter()
                .map(|&seed| {
                    let va = find(a, seed).as_ref().and_then(f);
                    let vb = find(b, seed).as_ref().and_then(f);
                    SeedValue {
                        seed,
                        a: va,
                        b: vb,
                        diff: if paired {
                            va.zip(vb).map(|(x, y)| y - x)
                        } else {
                            None
                        },
                    }
                })
                .collect();
            let (mean_diff, (lo, hi), n) = if paired {
                let d: Vec<f64> = per_seed.iter().filter_map(|s| s.diff).collect();
                (mean(&d), interval(&[], &d), d.len())
            } else {
                let xa: Vec<f64> = per_seed.iter().filter_map(|s| s.a).collect();
                let xb: Vec<f64> = per_seed.iter().filter_map(|s| s.b).collect();
                let md = mean(&xb).zip(mean(&xa)).map(|(y, x)| y - x);
                (md, interval(&xa, &xb), xa.len().min(xb.len()))
            };
            ComparedMetric {
                metric: (*name).to_owned(),
                per_seed,
                mean_diff,
                lo,
                hi,
                n: u32::try_from(n).unwrap_or(u32::MAX),
            }
        })
        .collect();
    Comparison {
        report_a: report_a.to_owned(),
        report_b: report_b.to_owned(),
        paired,
        resamples: COMPARE_RESAMPLES,
        metrics,
        notice: SYNTHETIC_NOTICE.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::eval::EvalSummary;
    use artha_core::ids::RunId;
    use artha_core::money::Money;
    use artha_core::time::Ts;

    fn seed(seed: u64, net: f64, trades: u32) -> SeedResult {
        let mut summary = EvalSummary::empty(Ts::EPOCH, Money::from_dollars(100_000.0));
        summary.net_return = net;
        summary.overall.trades = trades;
        SeedResult {
            seed,
            run_id: RunId::from_u64(seed),
            summary,
            output_hash: String::new(),
        }
    }

    #[test]
    fn paired_differences_and_interval() {
        let a = [seed(1, 0.01, 5), seed(2, 0.02, 6), seed(3, -0.01, 4)];
        let b = [seed(1, 0.02, 7), seed(2, 0.025, 6), seed(3, 0.0, 5)];
        let c = compare("a", &a, "b", &b, true);
        let net = &c.metrics[0];
        assert_eq!(net.metric, "net_return");
        assert_eq!(net.n, 3);
        let diffs: Vec<f64> = net.per_seed.iter().map(|s| s.diff.unwrap()).collect();
        assert!((diffs[0] - 0.01).abs() < 1e-12 && (diffs[1] - 0.005).abs() < 1e-12);
        assert!((net.mean_diff.unwrap() - 0.025 / 3.0).abs() < 1e-12);
        let (lo, hi) = (net.lo.unwrap(), net.hi.unwrap());
        assert!(lo <= net.mean_diff.unwrap() && net.mean_diff.unwrap() <= hi);
        assert!(
            lo >= 0.005 - 1e-12 && hi <= 0.01 + 1e-12,
            "within the range of the differences"
        );
        // Reproducible.
        assert_eq!(c, compare("a", &a, "b", &b, true));
        // Undefined expectancy (fewer than 30 trades) gives no difference.
        assert!(c.metrics[1].mean_diff.is_none());
        assert_eq!(c.metrics[3].mean_diff, Some(1.0));
    }

    #[test]
    fn unpaired_and_one_seed() {
        let a = [seed(1, 0.01, 5), seed(2, 0.03, 5)];
        let b = [seed(8, 0.02, 5), seed(9, 0.04, 5)];
        let c = compare("a", &a, "b", &b, false);
        assert!(!c.paired);
        assert!((c.metrics[0].mean_diff.unwrap() - 0.01).abs() < 1e-12);
        assert!(c.metrics[0].per_seed.iter().all(|s| s.diff.is_none()));
        let one = compare("a", &a[..1], "b", &[seed(1, 0.02, 5)], true);
        assert!(one.metrics[0].lo.is_none());
    }
}
