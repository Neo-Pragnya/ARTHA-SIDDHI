# Integration 1 — wave 1 Rust crates into `phase-1`

Record of the first integration pass (I-1): merging WP-10 … WP-18 into `phase-1`, reconciling their shared-file changes and contract requests, and briefing the engine builder. Written by WP-43 from the integrator's return value, the engine brief it wrote (builder log), the `make check` log of the pass, the git history and [contract-changes.md](../contract-changes.md) at c98a518.

## Goal

From the integration section of [work-packages.md](../work-packages.md): merge each package branch with `--no-ff`, reconcile shared files and contract requests (recording them in the contract log), run `make check`, fix cross-package breaks, regenerate `CODEMAP.md`, remove merged worktrees and build output, and update the hand-off.

## What was built

| Commit | Time | What |
|---|---|---|
| 5aeb6e9 | 19:09 | Merge WP-10 `siddhi-features` |
| 8744ced | 19:09 | Merge WP-11 `artha-market` |
| f8fb387 | 19:09 | Merge WP-12 `siddhi-models` |
| b9a6bea | 19:09 | Merge WP-13 `artha-portfolio` and `artha-risk` |
| c98f685 | 19:09 | Merge WP-14 `artha-exec` |
| 92720e7 | 19:09 | Merge WP-15 `artha-eval` |
| feaf12f | 19:10 | Merge WP-16 `artha-store` |
| fee0ac9 | 19:10 | Merge WP-17 `siddhi-patterns` |
| e7d792a | 19:10 | Merge WP-18 `artha-screener` and `artha-strategy` |
| 032e782 | 19:10 | Regenerate `Cargo.lock`: the union of the branches' locked versions (+298 lines) |
| 159ff31 | 19:19 | Reconcile wave 1 shared-file changes and contract requests (48 files) |
| 25fedc1 | 19:23 | Correct two call-order doc comments (`crates/artha-market/src/provider.rs`, `crates/siddhi-features/src/state/mod.rs`) |

The reconcile commit added `crates/artha-core/src/rng.rs` (94 lines), `crates/artha-core/src/config/screener.rs` (109 lines), `config/screener.toml` (30 lines) and `crates/artha-market/tests/golden.rs` (36 lines); slimmed `crates/artha-market/src/rng.rs` and `crates/siddhi-models/src/stream.rs` to layers over core; and edited docs 02, 03, 04, 05, 06, 07, 09 and the contract log (8 rows).

## Public surface

Changes to `artha-core`, each a row of [contract-changes.md](../contract-changes.md):

- New module `artha_core::rng`: `stream_seed(seed, tag, a, b)`, `stream_rng` (`ChaCha8Rng`), `hash_tag`, and tag constants `rng::tag::{UNIVERSE = 1, REGIME, FACTOR, SKELETON, PATH, FAULTS = 6, OUTCOME = 7, TEST = 1000}`. Never renumber; a new kernel stream needs a new constant.
- `TruthReport.day_type_first_confident: FirstConfident { by_checkpoint: Vec<FirstConfidentAt { at, count }>, never }`.
- `SizingBound::Slots` (between `Kelly` and `Zero`).
- `ScreenerConfig` and `ScoreWeights` in `artha_core::config::screener`, `RunConfig.screener` (after `siddhi`, so it enters `config_hash`), `config/screener.toml`; `POST /runs` accepts an optional `"screener"` section.
- `siddhi-models`' `RngKey.tag` is a `u32`.

## Behaviour and nuances

- **The two random-stream derivations differed.** WP-11 hashed the stream tag as a `u32`; WP-12 hashed the tag's UTF-8 string (for example `"outcome"`). Both were otherwise SHA-256 of seed ‖ tag ‖ a ‖ b feeding ChaCha8. The integrator kept the market's byte layout (`u64 seed ‖ u32 tag ‖ u64 a ‖ u64 b`, little-endian) in core, so market output did not change, and proved it with a golden digest computed **before** the move (`artha-market/tests/golden.rs`: 30 symbols, 6 warm-up days, 3 sessions, seed 11, SHA-256 of events plus truth and of the warm-up).
- **Seeded expectations in `siddhi-models` moved.** Every `RngKey::new(.., "outcome", ..)` became `rng::tag::OUTCOME`, and test streams use `rng::tag::TEST + 5`. One regime test, `regime::tests::warm_up_then_nowcast`, failed under the new streams: the Bull/Chop/Bear labels of its simulated truth rest on mean-return gaps of about 1.5 standard errors over 720 sessions, and only 2 of 20 seeds recover all four labels. It moved to seed 11, with a comment saying why.
- **One clippy allow in core samples.** Six packages had each patched the `samples` clippy failure (WP-10, 13, 14, 15, 16, 18), two of them in different places (`samples/mod.rs` and the `mod samples` line in `lib.rs`). Merged together, clippy failed on `duplicated_attributes`; one `#![allow(clippy::missing_panics_doc, clippy::expect_used, clippy::unwrap_used)]` at the top of `samples/mod.rs` is kept.
- **Merge conflicts** were only in `Cargo.lock`, `CODEMAP.md` and core `samples/mod.rs`. The regenerated `Cargo.lock` holds exactly the versions the branches had locked.
- **Doc-comment fixes**: `SymbolState::set_vol_context` comes **after** `on_session_open` (the open clears it); `MarketProvider::warmup` is generated once. Also the `ExecConfig::same_bar_stop` comment (rule 2, not rule 1).
- **Dependency rule checked** with `cargo tree`: no violation. `artha-engine` must not depend on `artha-store`, because the store declares the engine.
- **Engine brief.** The integrator wrote a 233-line brief for WP-30 with every entry-point signature copied from `phase-1` and the call-order rules of each crate. Its rules are reproduced in the package records ([wp-10](wp-10.md) … [wp-18](wp-18.md)) and in the [findings](../findings.md).

## Deviations from the specification

Applied: the `rng` module, the `samples` allow, `day_type_first_confident`, `SizingBound::Slots`, `ScreenerConfig` in core, the `same_bar_stop` comment, and the recorded readings of WP-10, 12, 14, 15, 16, 17. **Deferred** (each changes wire output or the risk-code set beyond current need): a `LedgerEntry` intent field; a `RiskCode` for a non-reducing exit; a consecutive-closes-below-VWAP feature. WP-18 renamed no parameter.

## Tests and what each group proves

`make check` on `phase-1` after the pass: **394 passed, 0 failed, 3 ignored** (54 test binaries). By crate (counted from the pass's log): `artha-core` 58 (+1 ignored), `artha-eval` 43, `artha-exec` 38, `artha-market` 38 (+2 ignored, the statistical tests), `artha-portfolio` 29, `artha-risk` 15, `artha-screener` 12, `artha-store` 22 + 1 doctest, `artha-strategy` 28, `siddhi-features` 26, `siddhi-models` 52, `siddhi-patterns` 32. New in this pass: three `rng` tests in core and the golden digest in the market.

## Commands run and real results

- `make check`: green (fmt, clippy `-D warnings`, code map check, tests as above). Build output in a dedicated integration target folder.
- `make market-stats`: fails on one target, identical to WP-11's numbers: Bull mean pairwise correlation 0.107 against 0.15–0.40; all other targets pass.
- `cargo tree`: no breach of the dependency rule.
- The nine worktrees and their build output (about 13.6 GB) removed; branches kept. `df -h ~`: 1.4 TiB free.

## Measurements

None new.

## Not done / stubbed

The three deferred requests above.

## Open questions

Raised for the orchestrator, each decided later in [wp-32-33-follow-ups.md](../wp-32-33-follow-ups.md), Part 6:

| Question | Decision |
|---|---|
| Bull correlation 0.107 against 0.15–0.40 | Fix the generator: raise the market-factor share in Bull (aim near 0.20), bump `MARKET_MODEL_VERSION`, regenerate the golden digest |
| `rv_m` needs 22 minute sessions; the market keeps 10 | `intraday_history_days = 22` by default; check `artha serve` start-up with 200 symbols stays under 2 s |
| Full-session outcome simulation 7.94 ms against 4 ms | Accept; the scan budget binds and is met |

## Who built it

- Model: Claude Opus 5.5 (integrator; merge and reconcile commits carry its trailer).
- Branch `phase-1`, 2026-12-19 19:09–19:23, commits listed above.
