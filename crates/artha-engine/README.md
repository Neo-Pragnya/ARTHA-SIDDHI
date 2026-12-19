# artha-engine

The kernel: wiring of the pipeline stages, scheduling by virtual time, run and backtest drivers.

## Public surface

To be filled by its work package. See [CODEMAP.md](../../CODEMAP.md) for the generated list of public items.

## Dependencies

`artha-core`, `siddhi-features`, `siddhi-models`, `siddhi-patterns`, `artha-market`, `artha-screener`, `artha-strategy`, `artha-portfolio`, `artha-risk`, `artha-exec`, `artha-eval` (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Deterministic: no wall clock, no unseeded randomness, no `HashMap` iteration reaching an output, no I/O.
- Cross-crate types live in `artha-core`; this crate does not re-export other crates' types.
- Every public item has a one-line doc comment.
