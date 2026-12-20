//! Per-stage timing (docs/02 §12): a `tracing` layer that times the kernel's stage spans
//! ([`artha_engine::STAGE_TARGET`]) and keeps, per stage, a count, the total and the last 4,096 durations.
//!
//! The kernel opens the spans and reads no clock; this layer, installed by the binary, measures them. Nothing it
//! records reaches an output event, so timing cannot change a run. `/metrics` reports the table for the server
//! process, and `artha backtest --timing` prints it after a backtest. Durations are wall time on the thread that
//! ran the stage; with several backtest workers the totals add up the workers' time.

use artha_engine::STAGE_TARGET;
use parking_lot::Mutex;
use std::collections::{BTreeMap, VecDeque};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tracing::span::{Attributes, Id};
use tracing::{Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{FilterFn, Filtered};
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;

/// Durations kept per stage for the percentiles.
const KEEP: usize = 4096;

/// Timing of one stage.
#[derive(Debug, Default, Clone)]
struct Hist {
    count: u64,
    total_ns: u128,
    recent_ns: VecDeque<u64>,
}

/// One row of the stage table, durations in milliseconds.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct StageTiming {
    /// Stage name (`broker`, `manage`, `features`, `screen`, `infer`, `propose`, `allocate`, `gate`,
    /// `checkpoints`, `limits`, `session_open`, `session_close`).
    pub stage: String,
    /// Times the stage ran since the process started (or since the last reset).
    pub count: u64,
    /// Total wall time in the stage, milliseconds.
    pub total_ms: f64,
    /// Median of the last 4,096 runs of the stage, milliseconds.
    pub p50_ms: f64,
    /// 99th percentile of the same, milliseconds.
    pub p99_ms: f64,
}

/// Stage timings of the process.
#[derive(Debug, Default)]
pub struct StageTimes {
    stages: Mutex<BTreeMap<&'static str, Hist>>,
}

static GLOBAL: LazyLock<StageTimes> = LazyLock::new(StageTimes::default);

/// The process-wide table the layer writes to.
pub fn global() -> &'static StageTimes {
    &GLOBAL
}

impl StageTimes {
    /// Adds one run of `stage` that took `d`.
    pub fn record(&self, stage: &'static str, d: Duration) {
        let ns = u64::try_from(d.as_nanos()).unwrap_or(u64::MAX);
        let mut m = self.stages.lock();
        let h = m.entry(stage).or_default();
        h.count += 1;
        h.total_ns += u128::from(ns);
        if h.recent_ns.len() == KEEP {
            h.recent_ns.pop_front();
        }
        h.recent_ns.push_back(ns);
    }

    /// The table, in pipeline order (unknown names last, alphabetically).
    pub fn table(&self) -> Vec<StageTiming> {
        let m = self.stages.lock();
        let mut rows: Vec<StageTiming> = m
            .iter()
            .map(|(name, h)| {
                let mut v: Vec<u64> = h.recent_ns.iter().copied().collect();
                v.sort_unstable();
                let at = |q: f64| {
                    if v.is_empty() {
                        0.0
                    } else {
                        #[allow(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            clippy::cast_precision_loss
                        )]
                        let i = ((v.len() - 1) as f64 * q).round() as usize;
                        #[allow(clippy::cast_precision_loss)]
                        let ms = v[i] as f64 / 1e6;
                        ms
                    }
                };
                #[allow(clippy::cast_precision_loss)]
                let total_ms = h.total_ns as f64 / 1e6;
                StageTiming {
                    stage: (*name).to_owned(),
                    count: h.count,
                    total_ms,
                    p50_ms: at(0.5),
                    p99_ms: at(0.99),
                }
            })
            .collect();
        rows.sort_by_key(|r| (order(&r.stage), r.stage.clone()));
        rows
    }

    /// Forgets every recorded duration.
    pub fn reset(&self) {
        self.stages.lock().clear();
    }
}

/// Position of a stage in the pipeline (docs/02 §4), for the table order.
fn order(stage: &str) -> usize {
    const ORDER: [&str; 12] = [
        "session_open",
        "broker",
        "manage",
        "features",
        "screen",
        "infer",
        "propose",
        "allocate",
        "gate",
        "checkpoints",
        "limits",
        "session_close",
    ];
    ORDER.iter().position(|s| *s == stage).unwrap_or(ORDER.len())
}

/// Start time of an open stage span.
struct Started(Instant);

/// The layer that times stage spans into [`global`].
#[derive(Debug, Clone, Copy, Default)]
pub struct StageLayer;

fn is_stage(m: &Metadata<'_>) -> bool {
    m.target() == STAGE_TARGET
}

/// The filter that lets only stage spans reach [`StageLayer`].
pub type StageFilter = FilterFn<fn(&Metadata<'_>) -> bool>;

/// The timing layer with its own filter: it sees the stage spans whatever `log.level` or `RUST_LOG` say.
pub fn layer<S>() -> Filtered<StageLayer, StageFilter, S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    StageLayer.with_filter(FilterFn::new(is_stage as fn(&Metadata<'_>) -> bool))
}

impl<S> Layer<S> for StageLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        if is_stage(attrs.metadata())
            && let Some(span) = ctx.span(id)
        {
            span.extensions_mut().insert(Started(Instant::now()));
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(&id)
            && is_stage(span.metadata())
            && let Some(Started(t)) = span.extensions().get::<Started>()
        {
            global().record(span.metadata().name(), t.elapsed());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn a_backtest_records_every_minute_close_stage() {
        let t = StageTimes::default();
        t.record("gate", Duration::from_micros(30));
        t.record("broker", Duration::from_micros(10));
        t.record("broker", Duration::from_micros(20));
        let rows = t.table();
        assert_eq!(rows[0].stage, "broker");
        assert_eq!(rows[0].count, 2);
        assert!((rows[0].total_ms - 0.03).abs() < 1e-9);
        assert_eq!(rows[1].stage, "gate");

        // The real layer over a short kernel run: the spans arrive with the stage target and are timed.
        let sub = tracing_subscriber::registry().with(layer());
        let mut cfg = artha_core::samples::run_config();
        cfg.market.universe_size = 12;
        cfg.sessions = 1;
        cfg.burn_in_sessions = 0;
        tracing::subscriber::with_default(sub, || {
            global().reset();
            artha_engine::run_backtest(&cfg).unwrap();
        });
        let names: Vec<String> = global().table().into_iter().map(|r| r.stage).collect();
        for s in [
            "session_open",
            "broker",
            "features",
            "screen",
            "propose",
            "session_close",
        ] {
            assert!(names.iter().any(|n| n == s), "{s} missing from {names:?}");
        }
    }
}
