//! `ModelError`, the error of this crate; converts into `CoreError`.

use artha_core::CoreError;
use thiserror::Error;

/// Why a model call was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    /// A request is malformed (prices out of order, non-finite values, empty inputs).
    #[error("invalid model input: {0}")]
    InvalidInput(String),
}

impl From<ModelError> for CoreError {
    fn from(e: ModelError) -> Self {
        match e {
            ModelError::InvalidInput(m) => CoreError::InvalidInput(m),
        }
    }
}
