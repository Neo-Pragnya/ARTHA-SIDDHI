//! Reading a playbook's named parameters from `StrategyConfig::params` (docs/08 §6).

use artha_core::prelude::*;
use std::collections::BTreeMap;

/// Reads named parameters; every name must be present and finite, and no unknown name may remain.
pub(crate) struct ParamReader<'a> {
    id: &'a str,
    map: &'a BTreeMap<String, f64>,
    used: Vec<&'static str>,
}

impl<'a> ParamReader<'a> {
    /// A reader over one strategy's parameter map.
    pub(crate) fn new(id: &'a str, map: &'a BTreeMap<String, f64>) -> Self {
        Self {
            id,
            map,
            used: Vec::new(),
        }
    }

    /// The value of `name`; an error when it is missing or not finite.
    pub(crate) fn get(&mut self, name: &'static str) -> Result<f64, CoreError> {
        self.used.push(name);
        match self.map.get(name) {
            Some(v) if v.is_finite() => Ok(*v),
            Some(v) => Err(CoreError::InvalidConfig(format!(
                "{}: parameter {name} is not finite ({v})",
                self.id
            ))),
            None => Err(CoreError::InvalidConfig(format!(
                "{}: missing parameter {name}",
                self.id
            ))),
        }
    }

    /// Fails when the map holds a name no `get` asked for (a typo or a stale name).
    pub(crate) fn finish(self) -> Result<(), CoreError> {
        let unknown: Vec<&str> = self
            .map
            .keys()
            .map(String::as_str)
            .filter(|k| !self.used.contains(k))
            .collect();
        if unknown.is_empty() {
            Ok(())
        } else {
            Err(CoreError::InvalidConfig(format!(
                "{}: unknown parameters {}",
                self.id,
                unknown.join(", ")
            )))
        }
    }
}

/// Declares a playbook's parameter struct, its list of names and its reader in one place.
macro_rules! params {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct $name {
            $($(#[$fmeta])* pub $field: f64,)+
        }

        impl $name {
            /// Every parameter name, in declaration order.
            pub const NAMES: &'static [&'static str] = &[$(stringify!($field)),+];

            /// Reads every parameter from a strategy's map; missing, non-finite or unknown names fail.
            pub fn from_map(
                id: &str,
                map: &std::collections::BTreeMap<String, f64>,
            ) -> Result<Self, artha_core::error::CoreError> {
                let mut r = $crate::params::ParamReader::new(id, map);
                let p = Self { $($field: r.get(stringify!($field))?,)+ };
                r.finish()?;
                Ok(p)
            }
        }
    };
}
pub(crate) use params;
