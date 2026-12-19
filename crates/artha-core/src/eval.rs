//! Evaluation types (docs/11 §6). PLACEHOLDERS until docs/11 lands.

use serde::{Deserialize, Serialize};

/// End-of-session evaluation summary. Placeholder.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EvalSummary {
    /// Trades closed.
    pub trades: u32,
}
