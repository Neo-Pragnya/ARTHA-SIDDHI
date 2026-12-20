//! Unit cases: rules the kernel cannot be brought to from configuration and scripts, worked through
//! on constructed inputs by the crate that owns the rule. Each function returns rows of worked
//! numbers that the case's `[[expect]]` (kind `unit`) are matched against; `artha case run` prints
//! them. The case file says why it is not a run (`why_unit`).

use super::rows::Row;

/// A registered unit function.
pub type UnitFn = fn() -> Vec<Row>;

/// The registered functions, by name.
pub const REGISTRY: &[(&str, UnitFn)] = &[];

/// The function registered under `name`.
pub fn lookup(name: &str) -> Option<UnitFn> {
    REGISTRY.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}
