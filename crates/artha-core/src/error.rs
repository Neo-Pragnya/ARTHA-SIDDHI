//! `CoreError`, the error every library crate converts into (docs/03 §11).

use thiserror::Error;

/// The shared error type of the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// A configuration value is missing or out of range.
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    /// An input (event, request, market datum) is malformed.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// A requested entity does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// The environment is refused (`Environment::Live` in this code base).
    #[error("environment refused: live trading is not available")]
    EnvironmentRefused,
    /// An internal invariant (ledger, ordering) does not hold.
    #[error("invariant broken: {0}")]
    InvariantBroken(String),
    /// Persistence failed.
    #[error("store error: {0}")]
    Store(String),
    /// Any other internal failure.
    #[error("internal error: {0}")]
    Internal(String),
}

impl CoreError {
    /// The API error code of docs/04 §1 this error maps to.
    pub fn api_code(&self) -> &'static str {
        match self {
            Self::InvalidConfig(_) => "unprocessable",
            Self::InvalidInput(_) => "bad_request",
            Self::NotFound(_) => "not_found",
            Self::EnvironmentRefused => "refused",
            Self::InvariantBroken(_) | Self::Store(_) | Self::Internal(_) => "internal",
        }
    }

    /// The HTTP status of [`CoreError::api_code`].
    pub fn http_status(&self) -> u16 {
        match self.api_code() {
            "unprocessable" => 422,
            "bad_request" => 400,
            "not_found" => 404,
            "refused" => 403,
            _ => 500,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_to_api_codes() {
        assert_eq!(CoreError::EnvironmentRefused.http_status(), 403);
        assert_eq!(CoreError::NotFound("x".into()).api_code(), "not_found");
        assert_eq!(CoreError::InvalidInput("x".into()).http_status(), 400);
        assert_eq!(CoreError::Store("x".into()).http_status(), 500);
        assert!(CoreError::InvalidConfig("bad".into()).to_string().contains("bad"));
    }
}
