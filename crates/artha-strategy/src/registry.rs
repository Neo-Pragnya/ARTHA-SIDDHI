//! The strategy registry: playbooks by id with enabled flags and parameters from `StrategiesConfig`.

use crate::context::Strategy;
use crate::playbooks;
use artha_core::prelude::*;
use std::collections::BTreeMap;

/// A designed playbook that Phase 1 does not build, with the policy switch it would need (docs/08 §4.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unavailable {
    /// Strategy id.
    pub id: &'static str,
    /// The `Policy` switch it needs.
    pub requires: &'static str,
}

/// Playbooks listed as unavailable in Phase 1.
pub const UNAVAILABLE: [Unavailable; 2] = [
    Unavailable {
        id: "premarket_gap_long",
        requires: "allow_premarket",
    },
    Unavailable {
        id: "overnight_drift_long",
        requires: "allow_overnight",
    },
];

/// One registered playbook with its switches.
pub struct RegistryEntry {
    /// The playbook.
    pub strategy: Box<dyn Strategy>,
    /// Enabled (disabled ones never propose).
    pub enabled: bool,
    /// Move the stop to entry after this many R in favour (the kernel applies it).
    pub breakeven_at_r: Option<f64>,
    /// The parameters it was built from.
    pub params: BTreeMap<String, f64>,
}

impl std::fmt::Debug for RegistryEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegistryEntry")
            .field("id", &self.strategy.id())
            .field("version", &self.strategy.version())
            .field("enabled", &self.enabled)
            .field("breakeven_at_r", &self.breakeven_at_r)
            .finish_non_exhaustive()
    }
}

/// Strategies by id, in configuration order, with enabled flags and parameters.
#[derive(Debug)]
pub struct Registry {
    entries: Vec<RegistryEntry>,
}

impl Registry {
    /// Builds every configured playbook. Unknown, unavailable or duplicate ids, missing or unknown
    /// parameter names and non-finite values are `InvalidConfig` errors.
    pub fn from_config(cfg: &StrategiesConfig) -> Result<Self, CoreError> {
        let mut entries: Vec<RegistryEntry> = Vec::with_capacity(cfg.strategies.len());
        for sc in &cfg.strategies {
            if entries.iter().any(|e| e.strategy.id() == sc.id) {
                return Err(CoreError::InvalidConfig(format!("duplicate strategy {}", sc.id)));
            }
            if let Some(u) = UNAVAILABLE.iter().find(|u| u.id == sc.id) {
                return Err(CoreError::InvalidConfig(format!(
                    "strategy {} is not available in Phase 1 (needs {})",
                    u.id, u.requires
                )));
            }
            if sc.breakeven_at_r.is_some_and(|b| !(b.is_finite() && b > 0.0)) {
                return Err(CoreError::InvalidConfig(format!(
                    "{}: breakeven_at_r must be > 0",
                    sc.id
                )));
            }
            entries.push(RegistryEntry {
                strategy: playbooks::build(&sc.id, &sc.params)?,
                enabled: sc.enabled,
                breakeven_at_r: sc.breakeven_at_r,
                params: sc.params.clone(),
            });
        }
        Ok(Self { entries })
    }

    /// Enabled strategies that may propose in `bucket`, in registry order; none when `bucket` is `None`.
    pub fn eligible(&self, bucket: Option<BucketId>) -> impl Iterator<Item = &dyn Strategy> {
        self.entries
            .iter()
            .filter(move |e| e.enabled && bucket.is_some_and(|b| e.strategy.buckets().contains(&b)))
            .map(|e| e.strategy.as_ref())
    }

    /// The strategy with this id, enabled or not.
    pub fn get(&self, id: &str) -> Option<&dyn Strategy> {
        self.entry(id).map(|e| e.strategy.as_ref())
    }

    /// The entry with this id.
    pub fn entry(&self, id: &str) -> Option<&RegistryEntry> {
        self.entries.iter().find(|e| e.strategy.id() == id)
    }

    /// Every entry, in registry order.
    pub fn entries(&self) -> &[RegistryEntry] {
        &self.entries
    }

    /// Switches a strategy on or off (the console's strategy toggle); `NotFound` for an unknown id.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), CoreError> {
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.strategy.id() == id)
            .ok_or_else(|| CoreError::NotFound(format!("strategy {id}")))?;
        e.enabled = enabled;
        Ok(())
    }

    /// Playbooks designed but not built in Phase 1.
    pub fn unavailable(&self) -> &'static [Unavailable] {
        &UNAVAILABLE
    }
}
