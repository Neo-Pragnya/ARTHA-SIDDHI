//! `artha-api` — axum REST and WebSocket server, the OpenAPI document and the embedded console.
//!
//! Kind: shell (may use tokio, sockets, wall clock). See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//!
//! - [`AppState::new`] opens the store and starts the hub; [`router`] builds the application.
//! - A paper run's [`driver`] thread owns the `PaperSession`; handlers read its published
//!   snapshots or the store, never the kernel. Commands are queued for the next step boundary.
//! - [`hub`] broadcasts output to WebSocket clients ([`ws`]) with per-channel sequence numbers.
//! - [`backtest`] runs multi-seed backtests on a worker pool; [`openapi::document`] is the contract.
#![cfg_attr(test, allow(clippy::float_cmp))]

pub mod app;
pub mod backtest;
pub mod cases;
pub mod console;
pub mod driver;
pub mod dto;
pub mod envelope;
pub mod error;
pub mod extract;
pub mod hub;
pub mod items;
pub mod methods;
pub mod openapi;
pub mod regen;
pub mod routes;
pub mod rows;
pub mod rvpace;
pub mod stage_times;
pub mod state;
pub mod store;
pub mod ws;

pub use app::{check_bind, router};
pub use error::{ApiError, ApiResult};
pub use state::{AppState, RunDefaults, ServerOptions};
pub use store::StoreHandle;

/// Serves `state` on `listener` until `shutdown` completes.
pub async fn serve(
    listener: tokio::net::TcpListener,
    state: AppState,
    shutdown: impl std::future::Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown)
        .await
}
