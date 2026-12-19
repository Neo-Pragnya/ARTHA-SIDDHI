//! Configuration types referenced by `RunConfig` (docs/05, 07, 08, 09). PLACEHOLDERS until those docs land.

use crate::calendar::SessionBounds;
use crate::time::{BucketId, Ts};
use serde::{Deserialize, Serialize};

/// Synthetic market configuration (docs/05). Placeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MarketConfig {
    /// Version.
    pub version: u32,
}

impl Default for MarketConfig {
    fn default() -> Self {
        Self { version: 1 }
    }
}

/// A bucket's time window (docs/09). Placeholder: minutes relative to the regular open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BucketWindow {
    /// Bucket.
    pub id: BucketId,
    /// Start, minutes after the regular open (negative = pre-market).
    pub start_min: i32,
    /// End (exclusive), minutes after the regular open.
    pub end_min: i32,
}

impl BucketWindow {
    /// True when `ts` lies in `[open + start_min, open + end_min)` of the day with bounds `b`.
    pub fn contains(&self, ts: Ts, b: &SessionBounds) -> bool {
        let start = b.open.plus_minutes(i64::from(self.start_min));
        let end = b.open.plus_minutes(i64::from(self.end_min));
        ts >= start && ts < end
    }
}

/// Risk, bucket, sizing and cost policy (docs/09). Placeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Policy {
    /// Version.
    pub version: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Self { version: 1 }
    }
}

/// Enabled strategies and parameters (docs/08). Placeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StrategiesConfig {
    /// Version.
    pub version: u32,
}

impl Default for StrategiesConfig {
    fn default() -> Self {
        Self { version: 1 }
    }
}

/// Model and calibration parameters (docs/07). Placeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SiddhiConfig {
    /// Version.
    pub version: u32,
}

impl Default for SiddhiConfig {
    fn default() -> Self {
        Self { version: 1 }
    }
}
