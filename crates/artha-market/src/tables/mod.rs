//! The model tables of docs/05, one small module each, with the table in the module's doc comment.
//!
//! They are constants, not configuration. Changing any of them changes [`TABLES_VERSION`], which
//! must equal `artha_core::config::MARKET_MODEL_VERSION` (checked at compile time) so that the
//! run's config hash changes with the model.

pub mod archetype;
pub mod catalyst;
pub mod day_type;
pub mod episode;
pub mod regime;

/// Version of the tables in this module.
pub const TABLES_VERSION: u32 = 1;

const _: () = assert!(TABLES_VERSION == artha_core::config::MARKET_MODEL_VERSION);
