# artha-api

axum REST and WebSocket server, the OpenAPI document and the embedded console.

## Public surface

To be filled by its work package. See [CODEMAP.md](../../CODEMAP.md) for the generated list of public items.

## Dependencies

`artha-core`, `artha-engine`, `artha-store` (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Only shell crates (`artha-store`, `artha-api`, `bins/artha`) may use tokio, files, sockets or the wall clock.
- Cross-crate types live in `artha-core`; this crate does not re-export other crates' types.
- Every public item has a one-line doc comment.
