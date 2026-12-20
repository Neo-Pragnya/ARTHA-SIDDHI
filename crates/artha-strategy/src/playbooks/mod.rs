//! The six Phase 1 playbooks of docs/08 §4 (all long-only research hypotheses) and their constructor.

pub mod orb;
pub mod plunge_reclaim;
pub mod power_hour;
pub mod range_break;
pub mod range_revert;
pub mod vwap_pullback;

pub use orb::{OrbLong, OrbParams};
pub use plunge_reclaim::{PlungeReclaimLong, PlungeReclaimParams};
pub use power_hour::{PowerHourLong, PowerHourParams};
pub use range_break::{RangeBreakLong, RangeBreakParams};
pub use range_revert::{RangeRevertLong, RangeRevertParams};
pub use vwap_pullback::{VwapPullbackLong, VwapPullbackParams};

use crate::context::Strategy;
use artha_core::prelude::*;
use std::collections::BTreeMap;

/// Ids of the built playbooks, in registry order.
pub const PLAYBOOK_IDS: [&str; 6] = [
    "orb_long",
    "vwap_pullback_long",
    "plunge_reclaim_long",
    "range_revert_long",
    "range_break_long",
    "power_hour_long",
];

/// The parameter names a playbook reads, or `None` for an unknown id.
pub fn param_names(id: &str) -> Option<&'static [&'static str]> {
    Some(match id {
        "orb_long" => OrbParams::NAMES,
        "vwap_pullback_long" => VwapPullbackParams::NAMES,
        "plunge_reclaim_long" => PlungeReclaimParams::NAMES,
        "range_revert_long" => RangeRevertParams::NAMES,
        "range_break_long" => RangeBreakParams::NAMES,
        "power_hour_long" => PowerHourParams::NAMES,
        _ => return None,
    })
}

/// Builds a playbook from its id and parameter map; unknown ids and bad parameters are config errors.
pub fn build(id: &str, params: &BTreeMap<String, f64>) -> Result<Box<dyn Strategy>, CoreError> {
    Ok(match id {
        "orb_long" => Box::new(OrbLong {
            p: OrbParams::from_map(id, params)?,
        }),
        "vwap_pullback_long" => Box::new(VwapPullbackLong {
            p: VwapPullbackParams::from_map(id, params)?,
        }),
        "plunge_reclaim_long" => Box::new(PlungeReclaimLong {
            p: PlungeReclaimParams::from_map(id, params)?,
        }),
        "range_revert_long" => Box::new(RangeRevertLong {
            p: RangeRevertParams::from_map(id, params)?,
        }),
        "range_break_long" => Box::new(RangeBreakLong {
            p: RangeBreakParams::from_map(id, params)?,
        }),
        "power_hour_long" => Box::new(PowerHourLong {
            p: PowerHourParams::from_map(id, params)?,
        }),
        _ => return Err(CoreError::InvalidConfig(format!("unknown strategy {id}"))),
    })
}
