//! API errors: the error body and the mapping of docs/04 §1 (`bad_request` 400, `not_found` 404,
//! `conflict` 409, `unprocessable` 422, `refused` 403, `internal` 500).

use artha_core::error::CoreError;
use artha_store::StoreError;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

/// Stable error codes of docs/04 §1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// 400.
    BadRequest,
    /// 404.
    NotFound,
    /// 409.
    Conflict,
    /// 422.
    Unprocessable,
    /// 403: environment or kill switch.
    Refused,
    /// 500.
    Internal,
}

impl ErrorCode {
    /// The HTTP status of this code.
    pub fn status(self) -> StatusCode {
        match self {
            Self::BadRequest => StatusCode::BAD_REQUEST,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict => StatusCode::CONFLICT,
            Self::Unprocessable => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Refused => StatusCode::FORBIDDEN,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// The error object inside [`ErrorBody`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ErrorDetail {
    /// Stable code.
    pub code: ErrorCode,
    /// Human-readable message.
    pub message: String,
    /// Identifier of the request, for the logs.
    pub request_id: String,
    /// Extra detail, if any.
    #[schema(value_type = Option<Object>)]
    pub details: Option<serde_json::Value>,
}

/// Body of every error response: `{ "error": { code, message, request_id, details } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ErrorBody {
    /// The error.
    pub error: ErrorDetail,
}

/// An error returned by a handler.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    /// Code (decides the HTTP status).
    pub code: ErrorCode,
    /// Message.
    pub message: String,
    /// Extra detail.
    pub details: Option<serde_json::Value>,
}

/// Result type of handlers.
pub type ApiResult<T> = Result<T, ApiError>;

static REQUEST_SEQ: AtomicU64 = AtomicU64::new(1);

impl ApiError {
    /// An error with a code and message.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
        }
    }

    /// 400.
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, message)
    }

    /// 404.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    /// 409.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    /// 422.
    pub fn unprocessable(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unprocessable, message)
    }

    /// 403.
    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Refused, message)
    }

    /// 500.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }

    /// Attaches details.
    #[must_use]
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    /// The body with a fresh request id.
    pub fn body(&self) -> ErrorBody {
        let n = REQUEST_SEQ.fetch_add(1, Ordering::Relaxed);
        ErrorBody {
            error: ErrorDetail {
                code: self.code,
                message: self.message.clone(),
                request_id: format!("req_{n}"),
                details: self.details.clone(),
            },
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<CoreError> for ApiError {
    fn from(e: CoreError) -> Self {
        let code = match e.api_code() {
            "unprocessable" => ErrorCode::Unprocessable,
            "bad_request" => ErrorCode::BadRequest,
            "not_found" => ErrorCode::NotFound,
            "refused" => ErrorCode::Refused,
            _ => ErrorCode::Internal,
        };
        Self::new(code, e.to_string())
    }
}

impl From<StoreError> for ApiError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound(m) => Self::not_found(m),
            StoreError::Conflict(m) => Self::conflict(m),
            StoreError::InvalidCursor(m) => Self::bad_request(format!("invalid cursor: {m}")),
            other => Self::internal(other.to_string()),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = self.body();
        if self.code == ErrorCode::Internal {
            tracing::error!(request_id = %body.error.request_id, "{}", self.message);
        }
        (self.code.status(), Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_core_and_store_errors() {
        assert_eq!(
            ApiError::from(CoreError::EnvironmentRefused).code,
            ErrorCode::Refused
        );
        assert_eq!(
            ApiError::from(CoreError::InvalidConfig("x".into())).code,
            ErrorCode::Unprocessable
        );
        assert_eq!(
            ApiError::from(StoreError::Conflict("x".into())).code,
            ErrorCode::Conflict
        );
        assert_eq!(
            ApiError::from(StoreError::InvalidCursor("x".into())).code,
            ErrorCode::BadRequest
        );
        assert_eq!(ErrorCode::Conflict.status(), StatusCode::CONFLICT);
        let b = ApiError::not_found("gone").body();
        assert!(b.error.request_id.starts_with("req_"));
        let json = serde_json::to_value(&b).unwrap();
        assert_eq!(json["error"]["code"], "not_found");
    }
}
