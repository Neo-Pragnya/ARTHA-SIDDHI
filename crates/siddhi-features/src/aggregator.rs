//! `Aggregator`: builds 5-minute, 15-minute and daily bars from one-minute bars (docs/06 §2).

use crate::indicator::Indicator;
use artha_core::market::Bar;
use artha_core::time::{MINUTE_MS, Session, Timeframe, Ts};

/// Up to two bars completed by one input: a bucket left incomplete by missing minutes (`late`)
/// and the bucket this minute closed (`closed`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Emitted {
    /// An earlier bucket, emitted when a bar of a later bucket arrived.
    pub late: Option<Bar>,
    /// The bucket the input completed.
    pub closed: Option<Bar>,
}

impl Emitted {
    /// The emitted bars, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = Bar> {
        self.late.into_iter().chain(self.closed)
    }
}

#[derive(Debug, Clone, Copy)]
struct Acc {
    bar: Bar,
    pv: f64,
    bucket: i64,
}

/// Aggregates one-minute bars into `tf` bars and emits each bar on its boundary.
///
/// Intraday buckets are aligned to epoch multiples of the timeframe (09:30 ET is aligned) and never
/// mix sessions; a bucket missing its last minute is emitted when a later bar arrives or on `flush`.
/// `D1` takes regular-session bars only and emits on `flush` (session close) or at the first
/// non-regular bar after them. The bar's `ts` is the bucket start (`D1`: the first bar's open time),
/// `vwap = Σ(vwapᵢ·vᵢ)/Σvᵢ` (the last bar's vwap when no volume traded).
#[derive(Debug, Clone)]
pub struct Aggregator {
    tf: Timeframe,
    acc: Option<Acc>,
}

impl Aggregator {
    /// An aggregator for `tf` (`M1` passes bars through).
    pub fn new(tf: Timeframe) -> Self {
        Self { tf, acc: None }
    }

    /// The target timeframe.
    pub fn timeframe(&self) -> Timeframe {
        self.tf
    }

    /// Emits the bucket in progress, if any (call at session close).
    pub fn flush(&mut self) -> Option<Bar> {
        self.acc.take().map(finish)
    }

    /// The bucket in progress (not a completed bar; never read by features).
    pub fn pending(&self) -> Option<Bar> {
        self.acc.map(finish)
    }

    fn add(&mut self, b: &Bar, bucket: i64) {
        if let Some(a) = &mut self.acc {
            a.bar.h = a.bar.h.max(b.h);
            a.bar.l = a.bar.l.min(b.l);
            a.bar.c = b.c;
            a.bar.v += b.v;
            a.bar.vwap = b.vwap;
            a.bar.n += b.n;
            a.pv += b.vwap * b.v;
        } else {
            let ts = if bucket == i64::MIN { b.ts } else { Ts(bucket) };
            self.acc = Some(Acc {
                bar: Bar { ts, ..*b },
                pv: b.vwap * b.v,
                bucket,
            });
        }
    }
}

fn finish(a: Acc) -> Bar {
    let mut bar = a.bar;
    if bar.v > 0.0 {
        bar.vwap = (a.pv / bar.v).clamp(bar.l, bar.h);
    }
    bar
}

impl Indicator for Aggregator {
    type Input = Bar;
    type Output = Emitted;
    fn update(&mut self, b: &Bar) -> Option<Emitted> {
        let mut out = Emitted::default();
        match self.tf.minutes() {
            None => {
                if b.session == Session::Regular {
                    let stale = self
                        .acc
                        .is_some_and(|a| b.ts.ms_since(a.bar.ts) >= 12 * 60 * MINUTE_MS);
                    if stale {
                        out.late = self.flush();
                    }
                    self.add(b, i64::MIN);
                } else {
                    out.closed = self.flush();
                }
            }
            Some(1) => out.closed = Some(*b),
            Some(min) => {
                let len = i64::from(min) * MINUTE_MS;
                let bucket = b.ts.0.div_euclid(len) * len;
                if self
                    .acc
                    .is_some_and(|a| a.bucket != bucket || a.bar.session != b.session)
                {
                    out.late = self.flush();
                }
                self.add(b, bucket);
                if b.ts.0 + MINUTE_MS >= bucket + len {
                    out.closed = self.flush();
                }
            }
        }
        (out.late.is_some() || out.closed.is_some()).then_some(out)
    }
    fn warmup(&self) -> usize {
        self.tf.minutes().map_or(1, |m| m as usize)
    }
    fn reset(&mut self) {
        self.acc = None;
    }
}
