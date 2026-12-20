//! Policy: buckets, limits, sizing and execution costs (docs/09 §6, docs/08 §2).

use crate::calendar::{SessionBounds, et_instant};
use crate::cost::ExecConfig;
use crate::market::CatalystKind;
use crate::time::{BucketId, MINUTE_MS, TradingDay, Ts};
use serde::{Deserialize, Serialize};

/// A capital bucket's time window, weight and switches.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct BucketWindow {
    /// Bucket.
    pub id: BucketId,
    /// Start, ET wall time (hour, minute).
    pub start: (u8, u8),
    /// End, ET wall time (hour, minute); Overnight wraps to the next open.
    pub end: (u8, u8),
    /// Weight numerator.
    pub weight_num: u32,
    /// Weight denominator.
    pub weight_den: u32,
    /// Enabled by policy.
    pub enabled: bool,
    /// New entries allowed (false for Observation).
    pub entries: bool,
    /// Minutes before `end` after which no entry is created (PowerHour: 20).
    pub entry_cutoff_min: u32,
}

/// Minutes before an early close at which other day buckets are cut (docs/08 §2 rule 6).
pub const EARLY_CLOSE_CUT_MIN: i64 = 10;

impl BucketWindow {
    /// Weight as a fraction of equity.
    pub fn weight(&self) -> f64 {
        if self.weight_den == 0 {
            0.0
        } else {
            f64::from(self.weight_num) / f64::from(self.weight_den)
        }
    }

    /// True when the window wraps past midnight (end at or before start), like Overnight.
    pub fn wraps(&self) -> bool {
        self.end <= self.start
    }

    /// Effective `[start, end)` instants on trading day `day` with bounds `b`, early closes applied.
    ///
    /// Wrapping windows return `end` = the regular open of `day` (the morning part of the window).
    /// On an early close: PowerHour becomes the last hour before the close, other day buckets end at
    /// most `EARLY_CLOSE_CUT_MIN` minutes before it, and a wrapping window starts no later than that.
    pub fn effective(&self, day: TradingDay, b: &SessionBounds) -> (Ts, Ts) {
        let at = |(h, m): (u8, u8)| et_instant(day, u32::from(h), u32::from(m));
        let (mut start, mut end) = (at(self.start), at(self.end));
        if self.wraps() {
            end = b.open;
        }
        if b.early_close {
            let cut = b.close.plus_ms(-EARLY_CLOSE_CUT_MIN * MINUTE_MS);
            if self.id == BucketId::PowerHour {
                start = b.close.plus_minutes(-60);
                end = b.close;
            } else if self.wraps() {
                start = start.min(cut);
            } else {
                end = end.min(cut);
            }
        }
        (start, end)
    }

    /// True when `ts` lies in the window on trading day `day` (for wrapping windows: after `start`
    /// the same ET day, or before the open).
    pub fn contains(&self, ts: Ts, day: TradingDay, b: &SessionBounds) -> bool {
        let (start, end) = self.effective(day, b);
        if self.wraps() {
            ts >= start || ts < end
        } else {
            ts >= start && ts < end
        }
    }

    /// Last instant at which this bucket creates entries: `end − entry_cutoff_min`.
    pub fn entry_deadline(&self, day: TradingDay, b: &SessionBounds) -> Ts {
        let (_, end) = self.effective(day, b);
        end.plus_minutes(-i64::from(self.entry_cutoff_min))
    }
}

fn window(
    id: BucketId,
    start: (u8, u8),
    end: (u8, u8),
    num: u32,
    enabled: bool,
    entries: bool,
) -> BucketWindow {
    BucketWindow {
        id,
        start,
        end,
        weight_num: num,
        weight_den: 110,
        enabled,
        entries,
        entry_cutoff_min: 0,
    }
}

/// The eight bucket windows of docs/08 §2, weights as fractions of 110.
pub fn default_buckets() -> Vec<BucketWindow> {
    vec![
        window(BucketId::Premarket, (7, 0), (9, 30), 10, false, true),
        window(BucketId::Open, (9, 30), (10, 30), 25, true, true),
        window(BucketId::LateMorning, (10, 30), (11, 30), 15, true, true),
        window(BucketId::Midday, (11, 30), (13, 30), 10, true, true),
        window(BucketId::Observation, (13, 30), (14, 0), 0, true, false),
        window(BucketId::Afternoon, (14, 0), (15, 0), 15, true, true),
        BucketWindow {
            entry_cutoff_min: 20,
            ..window(BucketId::PowerHour, (15, 0), (16, 0), 10, true, true)
        },
        window(BucketId::Overnight, (15, 50), (9, 30), 25, false, true),
    ]
}

/// The versioned risk and capital policy (`config/policy.toml`). Every value is a research starting point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    /// Version (1); stamped on every decision.
    pub version: u32,
    /// True until the owner approves the bucket weights.
    pub illustrative_buckets: bool,
    /// Buckets (docs/08 §2).
    pub buckets: Vec<BucketWindow>,
    /// Everything flat by this ET time (15:50).
    pub flat_by: (u8, u8),
    /// Allow short positions (false).
    pub allow_short: bool,
    /// Allow overnight holding (false).
    pub allow_overnight: bool,
    /// Allow pre-market entries (false).
    pub allow_premarket: bool,
    /// Minimum price, dollars (5.0).
    pub min_price: f64,
    /// Risk per trade as a fraction of equity (0.005).
    pub risk_per_trade: f64,
    /// Fraction of the Kelly size (0.25).
    pub kelly_fraction: f64,
    /// Size by the growth-optimal (Kelly) term (true); false gives fixed-fraction sizing at `risk_per_trade`.
    pub kelly_enabled: bool,
    /// Maximum position notional ÷ equity (0.10).
    pub max_position_frac: f64,
    /// Maximum exposure to one symbol ÷ equity (0.10).
    pub max_symbol_frac: f64,
    /// Maximum exposure to one sector ÷ equity (0.30).
    pub max_sector_frac: f64,
    /// Maximum gross exposure ÷ equity (0.70).
    pub max_gross_frac: f64,
    /// Maximum open positions (8).
    pub max_open_positions: u32,
    /// Maximum open risk ÷ equity (0.02).
    pub max_open_risk: f64,
    /// Daily loss limit ÷ equity at open (0.015).
    pub max_daily_loss: f64,
    /// Drawdown limit from peak (0.06).
    pub max_drawdown: f64,
    /// Flatten positions when the kill switch engages (true).
    pub flatten_on_kill: bool,
    /// Maximum order size ÷ 20-session average volume (0.005).
    pub max_adv_frac: f64,
    /// Maximum share of a bar's volume (0.10).
    pub max_participation: f64,
    /// Minutes over which a sized order is expected to fill (10).
    pub fill_minutes: u32,
    /// Minimum order notional, dollars (500.0).
    pub min_notional: f64,
    /// Cash buffer for market orders as a fraction of notional (0.005).
    pub market_buffer: f64,
    /// Maximum spread, basis points (25.0).
    pub max_spread_bps: f64,
    /// Maximum age of quotes and features, seconds (120).
    pub max_data_age_s: u32,
    /// Minimum stop distance in ticks (3).
    pub min_stop_ticks: u32,
    /// Maximum orders per minute (30).
    pub max_orders_per_min: u32,
    /// Pump-pattern risk score that blocks entries (60.0).
    pub pump_block: f64,
    /// Catalyst kinds that restrict entries ([Offering, Promotion]).
    pub restricted_catalysts: Vec<CatalystKind>,
    /// Execution and cost model (docs/10 §7).
    pub exec: ExecConfig,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            version: 1,
            illustrative_buckets: true,
            buckets: default_buckets(),
            flat_by: (15, 50),
            allow_short: false,
            allow_overnight: false,
            allow_premarket: false,
            min_price: 5.0,
            risk_per_trade: 0.005,
            kelly_fraction: 0.25,
            kelly_enabled: true,
            max_position_frac: 0.10,
            max_symbol_frac: 0.10,
            max_sector_frac: 0.30,
            max_gross_frac: 0.70,
            max_open_positions: 8,
            max_open_risk: 0.02,
            max_daily_loss: 0.015,
            max_drawdown: 0.06,
            flatten_on_kill: true,
            max_adv_frac: 0.005,
            max_participation: 0.10,
            fill_minutes: 10,
            min_notional: 500.0,
            market_buffer: 0.005,
            max_spread_bps: 25.0,
            max_data_age_s: 120,
            min_stop_ticks: 3,
            max_orders_per_min: 30,
            pump_block: 60.0,
            restricted_catalysts: vec![CatalystKind::Offering, CatalystKind::Promotion],
            exec: ExecConfig::default(),
        }
    }
}

impl Policy {
    /// The window of a bucket, if configured.
    pub fn bucket(&self, id: BucketId) -> Option<&BucketWindow> {
        self.buckets.iter().find(|b| b.id == id)
    }
}
