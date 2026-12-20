# Working in this repository

ARTHA SIDDHI is a research and paper-trading platform: a Rust workspace (`crates/`, `bins/`), a TypeScript console (`web/`), a specification (`docs/`) and a documentation site (`website/`). Read [docs/01-vision-and-scope.md](docs/01-vision-and-scope.md) once; after that, read only what your task names.

## Hard rules

1. **No live trading.** `Environment::Live` is refused by the engine. Do not add a path around it, a real broker credential, or a network call to a market or broker service. Phase 1 has no outbound network calls at all.
2. **Contracts are frozen.** Types in `artha-core` and the API in [docs/04-api.md](docs/04-api.md) change only by an entry in [docs/plan/contract-changes.md](docs/plan/contract-changes.md) made by the integrator. If your package needs a change, write the request in your report; do not edit core from a package branch.
3. **The kernel is deterministic.** In pure crates: no wall clock, no `HashMap` iteration that reaches an output, no thread-dependent order, no unseeded randomness, no I/O. See [docs/02-architecture.md §3](docs/02-architecture.md).
4. **Point in time.** Nothing computed at time *t* may read data released after *t*. Truth labels never enter the kernel.
5. **Money is integer.** Ledger arithmetic uses `Money`; never accumulate cash in `f64`.
6. **Never invent results.** Report the tests you ran and what they printed. Stubs and gaps are listed, not hidden.
7. **Wording.** Results are on a synthetic market and say so. "Pump-pattern risk", never an accusation. No promise of returns anywhere.

## Reading code cheaply

Context is the scarce resource. In this order:

1. [CODEMAP.md](CODEMAP.md) — every crate's public items with one line each. Regenerate with `make codemap`.
2. The crate's `README.md` — purpose, public surface, invariants (≤ 60 lines; keep it true in the same change).
3. The code graph, instead of opening a file:
   ```bash
   ANANKE=../Ananke-Plexus/.venv/bin/ananke
   $ANANKE context outline crates/artha-exec/src/paper.rs     # what is in a file
   $ANANKE context symbol PaperBroker --path crates/artha-exec/src/paper.rs
   $ANANKE context callers size_plan
   ```
4. Open a whole file only when you are about to edit it.

Write code so the next reader can do the same: files under about 400 lines, one concept per module, a doc comment on every public item (its first line appears in the code map).

## Layout and ownership

Each work package owns the paths listed in [docs/plan/work-packages.md](docs/plan/work-packages.md) and edits nothing else. Shared files (`Cargo.toml` at the root, `Cargo.lock`, `artha-core`, `web/src/main.tsx`, `web/package.json`) belong to the integrator; ask in your report.

## Commands

```bash
export PATH="$HOME/.cargo/bin:$PATH"; unset CONDA_PREFIX
make check          # cargo fmt --check, clippy -D warnings, cargo test --workspace
make web-check      # biome, tsc, vitest (in web/)
make gate           # everything, including determinism and contract checks
make codemap        # regenerate CODEMAP.md
make run            # build the console and start the server on 127.0.0.1:8787
```

Inside a package branch, set `CARGO_TARGET_DIR=../../cargo-target/<package>` (a folder in the workbench) so worktrees do not each grow their own `target/`. Check `df -h ~` before a full build; stop and report below 200 GB free.

## Working files

Anything worth keeping that is not part of the product — harnesses, logs, screenshots, reports, briefs — goes in `../ARTHA-SIDDHI-workbench/` (outside git), never `/tmp`. `../ARTHA-SIDDHI-workbench/HANDOFF.md` records the current state and how to resume; update it when you stop part-way.

Headless browsers: use one shared copy outside `~/Documents`, and serve pages over `http://127.0.0.1:<port>`, never `file://`.

## Rust conventions

- Edition 2024, toolchain pinned in `rust-toolchain.toml`. Workspace lints: `unsafe_code = "forbid"`, clippy `all` and `pedantic` warnings with the allow-list in the root `Cargo.toml`; CI runs with `-D warnings`.
- Errors: `thiserror` enums in libraries, convertible to `CoreError`; `anyhow` only in `bins/artha`. No `unwrap`/`expect` outside tests except on invariants documented at the call site.
- Dependencies are declared once in `[workspace.dependencies]`. Adding one needs a line in your report saying why.
- Tests: unit tests beside the code; property tests with `proptest`; snapshot tests with `insta` for event sequences; benchmarks with `criterion` under `benches/`.
- Public numeric functions state units in their doc comment.

## Console conventions

See [docs/12-frontend.md](docs/12-frontend.md). In short: logic in pure `model.ts` modules with tests, thin components, tokens only, state in the URL, generated API types, one WebSocket.

## Documentation is part of the work

The owner reads the documentation to follow the build and to debug. A package is not done until its documentation is, and "current" means in depth, not a line saying it was touched.

1. **The specification states what the code does.** When you build or change behaviour, update the matching page in `docs/01`–`14` so it reads as settled fact: formulas, defaults and why they have those values, units, sign conventions, rounding, call order, what happens at the edges (first session, no data, halts, zero quantity, early close), and what is deliberately not handled. Put implementation-specific detail in that page's "How the implementation reads this page" section. A reader must not need the code to learn a rule.
2. **Every nuance you had to discover goes in writing.** A reading of an ambiguous sentence, a trap in call order, a value that surprised you, a test that needed a particular seed and why, a workaround and what would remove it: record each in the page it concerns and, in one line, in [docs/plan/findings.md](docs/plan/findings.md).
3. **A record per package** in `docs/plan/reports/<wp-id>.md` with these headings: Goal · What was built (by module, with file paths) · Public surface · Behaviour and nuances · Deviations from the specification (each also in `contract-changes.md`) · Tests and what each group proves · Commands run and real results · Measurements · Not done / stubbed · Open questions · Who built it (model, branch, commits, date). Reports written only in the workbench do not count; the repository copy is the record.
4. **The status board** [docs/plan/progress.md](docs/plan/progress.md): update your package's row (state, branch, merge commit, test counts, headline findings) when you start, when you finish and when you merge. Integration passes add their own rows.
5. **Crate and folder READMEs** describe the module layout, the public surface, invariants and how to run that part's tests and benchmarks.
6. **Guides** in `docs/guides/` are corrected whenever a command, flag, path or screen they show changes. Run a documented command before you leave it in a guide.
7. `make docs-site` must stay green (it builds the site from `docs/` and checks links).

## Done means

- The package's acceptance list passes and `make check` (or `make web-check`) is clean on your branch.
- The documentation is done as the section above requires: specification page, package record, status board, findings, READMEs, code map, guides.
- Your final report lists: what was built, the commands run with their real results, anything stubbed, contract-change requests, and open questions.
- Commits are small and described in plain sentences, ending with the trailer for the model that did the work.
