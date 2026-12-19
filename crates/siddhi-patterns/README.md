# siddhi-patterns

Intraday and multi-day pattern hypotheses and the pump-pattern flag.

## Public surface

To be filled by its work package. See [CODEMAP.md](../../CODEMAP.md) for the generated list of public items.

## Dependencies

`artha-core`, `siddhi-features`, `siddhi-models` (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Deterministic: no wall clock, no unseeded randomness, no `HashMap` iteration reaching an output, no I/O.
- Cross-crate types live in `artha-core`; this crate does not re-export other crates' types.
- Every public item has a one-line doc comment.
