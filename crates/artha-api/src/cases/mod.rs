//! The case library (docs/plan/wp-46-case-library.md, docs/11 §10): small scripted runs with
//! stated expectations, each a worked example and a test.
//!
//! - [`file`]: the case file format and the loader of `cases/<group>/<id>.toml`.
//! - [`rows`]: a finished run ([`rows::RunRecord`]) and the rows each expectation kind matches.
//! - [`matcher`]: how an expectation's keys match rows.
//! - [`runner`]: building the configuration, running it with its commands, the stored hash.
//! - [`unit`]: the registered functions of `level = "unit"` cases.
//! - [`catalogue`]: the members every library must cover, and the completeness check.
//! - [`doc`]: the generated blocks of the example pages (`artha case doc`).
//! - [`steps`]: the "what happens" account and the risk-check tables of those pages.

pub mod catalogue;
pub mod doc;
pub mod file;
pub mod matcher;
pub mod rows;
pub mod runner;
pub mod steps;
pub mod unit;

pub use file::{CaseEntry, CaseFile, Expect, Level, RunSpec, load_dir};
pub use matcher::ExpectResult;
pub use runner::{CaseResult, execute, run_all, run_case};
