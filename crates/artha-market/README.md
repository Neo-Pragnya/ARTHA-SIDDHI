# artha-market

Market provider trait, the synthetic market, scenarios, truth labels and calendar data.

## Public surface

To be filled by its work package. See [CODEMAP.md](../../CODEMAP.md) for the generated list of public items.

## Dependencies

`artha-core` (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Only shell crates (`artha-store`, `artha-api`, `bins/artha`) may use tokio, files, sockets or the wall clock.
- Cross-crate types live in `artha-core`; this crate does not re-export other crates' types.
- Every public item has a one-line doc comment.
