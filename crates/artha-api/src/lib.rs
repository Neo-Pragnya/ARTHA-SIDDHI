//! `artha-api` — axum REST and WebSocket server, the OpenAPI document and the embedded console.
//!
//! Kind: shell (may use tokio, sockets, wall clock). See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! The public surface is filled in by this crate's work package.
#![cfg_attr(test, allow(clippy::float_cmp))]
