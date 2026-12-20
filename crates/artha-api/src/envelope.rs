//! The response envelope of docs/04 §1: `{ "data": …, "meta": { run_id, mode, clock, as_of, synthetic, next_cursor } }`,
//! the command acknowledgement and the pagination query.

use artha_core::ids::RunId;
use artha_core::run::RunMode;
use artha_core::time::Ts;
use serde::{Deserialize, Serialize};

/// `meta` of every response. `synthetic` is `true` for every Phase 1 response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Meta {
    /// Run the data belongs to; `null` for system endpoints.
    pub run_id: Option<RunId>,
    /// Mode of that run (`paper` for system endpoints).
    pub mode: RunMode,
    /// The run's virtual clock, when it has one.
    pub clock: Option<Ts>,
    /// Wall-clock time the response was produced.
    pub as_of: Ts,
    /// Always true in Phase 1: every value comes from the synthetic market.
    pub synthetic: bool,
    /// Cursor of the next page, for paginated lists.
    pub next_cursor: Option<String>,
    /// Items in the whole list (all pages, with the filters applied), on every list endpoint;
    /// `null` elsewhere.
    #[serde(default)]
    pub total: Option<u64>,
}

impl Meta {
    /// Meta of a system endpoint (no run).
    pub fn system() -> Self {
        Self {
            run_id: None,
            mode: RunMode::Paper,
            clock: None,
            as_of: wall_now(),
            synthetic: true,
            next_cursor: None,
            total: None,
        }
    }

    /// Meta of a run-scoped endpoint.
    pub fn run(run_id: &RunId, mode: RunMode, clock: Option<Ts>) -> Self {
        Self {
            run_id: Some(run_id.clone()),
            mode,
            clock,
            as_of: wall_now(),
            synthetic: true,
            next_cursor: None,
            total: None,
        }
    }

    /// Sets the next-page cursor.
    #[must_use]
    pub fn cursor(mut self, next: Option<String>) -> Self {
        self.next_cursor = next;
        self
    }

    /// Sets the list's total.
    #[must_use]
    pub fn total(mut self, total: u64) -> Self {
        self.total = Some(total);
        self
    }
}

/// The envelope of every successful response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Envelope<T> {
    /// The payload.
    pub data: T,
    /// Run, clock and paging information.
    pub meta: Meta,
}

impl<T> Envelope<T> {
    /// Wraps `data`.
    pub fn new(data: T, meta: Meta) -> Self {
        Self { data, meta }
    }
}

/// `202` response to every command: applied at the next kernel step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CommandAck {
    /// Always true.
    pub accepted: bool,
    /// The clock after which the command applies (`null` before the first step).
    pub applies_after: Option<Ts>,
}

/// `?limit=&offset=&cursor=` of paginated lists (limit defaults to 50, at most 500). `offset`
/// skips that many items (counted after the cursor when both are given); `meta.total` is the
/// size of the whole filtered list.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageQuery {
    /// Page size (default 50, maximum 500).
    pub limit: Option<u32>,
    /// Items to skip (default 0).
    pub offset: Option<u32>,
    /// Cursor returned with the previous page.
    pub cursor: Option<String>,
}

impl PageQuery {
    /// The store's page request.
    pub fn page(&self) -> artha_store::Page {
        artha_store::Page {
            limit: self.limit,
            cursor: self.cursor.clone(),
            offset: self.offset,
        }
    }
}

/// Wall-clock now as a `Ts` (the shell may read the wall clock; the kernel never does).
pub fn wall_now() -> Ts {
    Ts::from_utc(chrono::Utc::now())
}

/// Wall-clock now as RFC 3339 text.
pub fn wall_now_rfc3339() -> String {
    wall_now().to_rfc3339()
}
