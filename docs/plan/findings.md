# Findings — what building Phase 1 taught us

Every nuance, trap, surprising value and workaround found while building, one entry each, grouped by area. Each entry says **what** was found, **why** it matters, **what was done**, **where** it is written down, and **which package** found it. Package records are in [reports/](reports/README.md); the status board is [progress.md](progress.md).

First written by WP-43 (first pass) at `phase-1` c98a518 from the package records, the builders' and integrators' reports and logs (builder log) and the git history. Builders add one line here for every nuance they record in a specification page (`AGENTS.md`, "Documentation is part of the work"). All numbers come from the synthetic market.

## Core and contracts

1. **The `samples` feature of `artha-core` failed clippy as soon as anyone enabled it.** Why: the workspace build never turned the feature on, so WP-00's clippy run was clean, but every crate that enabled it in dev-dependencies hit `expect` in `samples/mod.rs` and `samples/trading.rs` under `-D warnings`. Done: six packages (WP-10, 13, 14, 15, 16, 18) patched it on their own branches, two in different places; merged together they failed `duplicated_attributes`, and the first integration kept one allow at the top of `samples/mod.rs`. Where: [wp-00](reports/wp-00.md), [integration-1](reports/integration-1.md). Package: WP-00, found by WP-10 and others.
2. **Config structs reject unknown keys and keep defaults for missing ones** (`serde(default, deny_unknown_fields)`); shipped `config/*.toml` are tested equal to `Default`. The ignored test `dump_default_toml` is the generator of those files, which is why `artha-core` always shows "1 ignored". Where: [wp-00](reports/wp-00.md). Package: WP-00.
3. **`config_hash` leaves out `id`, `label` and itself, and adds `MARKET_MODEL_VERSION`**, because bars are regenerated from the seed; any change to the generator must bump the version. Where: [wp-00](reports/wp-00.md), [05](../05-mock-market.md). Package: WP-00.
4. **`KillSwitchChanged` had to be a struct variant** `{ kill }`: `KillState` is itself tagged with `"type"`, and a newtype variant emitted two `"type"` keys that could not be read back. Where: [wp-00](reports/wp-00.md). Package: WP-00.
5. **The event time of a halt change was unspecified**; fixed as the halt's `end` when present, else its `start`. `order_key()` is `(ts, rank, Option<SymbolId>)`. Where: [wp-00](reports/wp-00.md), [03](../03-contracts.md). Package: WP-00.
6. **Evaluation tuples became named structs** (`AbstainCount`, `RiskCodeCount`, …) for a readable OpenAPI document; the console foundation had used the tuple names and renamed them later (0510b83). Where: [wp-00](reports/wp-00.md), [wp-01](reports/wp-01.md). Package: WP-00.
7. **`Money::notional` rounds the price to the tick before multiplying**, so a fill off the tick is charged at a different price than it filled at (see the paper broker entries). Where: [wp-00](reports/wp-00.md), [wp-13](reports/wp-13.md). Package: WP-00, found in I-2.
8. **Cargo 1.100 warns on unused workspace dependencies**; both lints set to `allow` for the stub phase. Where: [wp-00](reports/wp-00.md). Package: WP-00.
9. **No `Eq`/`Hash`/`Ord` on types holding `f64`** (`EntrySpec`, `OrderKind` are `Copy + PartialEq` only). Where: [wp-00](reports/wp-00.md). Package: WP-00.
10. **New core fields from the first integration**: `TruthReport.day_type_first_confident` (WP-15 had returned it outside the type) and `SizingBound::Slots` (WP-13 had reported `Zero` when slots ran out). Where: [integration-1](reports/integration-1.md), [contract-changes.md](contract-changes.md). Package: I-1.
11. **`ScreenerConfig` moved into core and `RunConfig`**, so screener settings enter `config_hash`; `POST /runs` accepts a `"screener"` section. Where: [integration-1](reports/integration-1.md). Package: I-1.
12. **Three requests deferred**: a `LedgerEntry` intent field (reservation entries carry `order: None`), a risk code for an exit that does not reduce the position (recorded as `SideNotAllowed`), and a consecutive-closes-below-VWAP feature. Where: [integration-1](reports/integration-1.md), [wp-13](reports/wp-13.md), [wp-18](reports/wp-18.md). Package: I-1.

## Random streams and determinism

13. **Two random-stream derivations existed.** WP-11 hashed the stream tag as a `u32`, WP-12 as a UTF-8 string; both otherwise SHA-256 of seed ‖ tag ‖ a ‖ b into ChaCha8. Why: the same key gave different draws in two crates. Done: the market's layout (`u64 seed ‖ u32 tag ‖ u64 a ‖ u64 b`, little-endian) moved to `artha_core::rng` with fixed tag numbers (UNIVERSE 1 … FAULTS 6, OUTCOME 7, TEST 1000; never renumber); a golden digest computed before the move proves market output unchanged. Where: [integration-1](reports/integration-1.md), [wp-11](reports/wp-11.md), [wp-12](reports/wp-12.md). Package: I-1.
14. **A regime test needed a new seed after the stream move.** Regime labels rest on mean-return gaps of about 1.5 standard errors over 720 sessions; only 2 of 20 seeds recover all four labels. Done: `regime::tests::warm_up_then_nowcast` uses seed 11, with a comment saying why. Where: [wp-12](reports/wp-12.md), [integration-1](reports/integration-1.md). Package: I-1.
15. **Debug and release builds gave different outcome estimates.** An optimised build fused `sin_cos` into a platform call whose last bits differ, so output digests differed by build profile. Done on `wp/wp-32` (735a0a2): the Student-t table is computed without `sin_cos`. Where: [wp-12](reports/wp-12.md). Package: found by WP-32 (not merged at c98a518).
16. **Pacing and stepping must not change a run.** The engine's and the API's determinism tests run the same seed unpaced, stepped and paced and compare output hashes; 9965aac routed the API test through the driver. Where: [wp-30](reports/wp-30.md), [wp-31](reports/wp-31.md). Package: WP-30, WP-31.
17. **Collections iterate in a fixed order everywhere** (`BTreeMap`, outputs in `OrderId` / `PlanId` order); the bootstrap in `artha-eval` is seeded by the caller; `aggregate` sorts seeds first. Where: [wp-14](reports/wp-14.md), [wp-15](reports/wp-15.md). Package: WP-14, WP-15.

## Synthetic market

18. **Call `warmup()` once, before the first `next_session()`.** The history is handed over, not kept; a second call returns empty vectors; `next_session()` without `warmup()` generates and discards it, because carried state is advanced in order. Where: [wp-11](reports/wp-11.md). Package: WP-11; doc comment corrected in I-1 (25fedc1).
19. **Bull correlation 0.107 against a target of 0.15–0.40.** The tables were implemented literally, not tuned, so the target was missed rather than hidden. Decided: fix the generator (raise the market-factor share in Bull, aim near 0.20), bump `MARKET_MODEL_VERSION`, regenerate the golden digest. Where: [wp-11](reports/wp-11.md), [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md) Part 6. Package: WP-11; fix on `wp/wp-32`.
20. **Truth comes back beside the events, never inside them**; `set_truth_enabled(false)` exists so the engine can prove its output is identical without truth. Where: [wp-11](reports/wp-11.md), [wp-30](reports/wp-30.md). Package: WP-11.
21. **Readings fixed in the generator**: pre-market volume puts two thirds of its 3 % in the last 30 minutes; a breakout day forces a gap or a TrendUp day with probability 0.7; "low credibility" means below 0.5; the `pump_classic` timeline by session offset. Where: [wp-11](reports/wp-11.md), [05](../05-mock-market.md). Package: WP-11.
22. **Halts**: a halt starts at the close of the breaching minute, the five halted minutes have flat bars and no quotes, and a halt with its reopening bar must fit between regular minute 5 and the last five minutes. Where: [wp-11](reports/wp-11.md). Package: WP-11.
23. **Future splice is bit-identical up to the splice instant**: both seeds generate the splice day from the same carried state; later days use the alternate seed for every stream. Where: [wp-11](reports/wp-11.md). Package: WP-11.

## Features

24. **Call order each trading day is the trap most worth knowing**: `on_session_open` before the first bar (it clears the volatility context), then `set_vol_context`, then `on_minute` for every bar, then close the **benchmark first** with `on_session_close(day, None)` and every other symbol with the benchmark's `ret_1d` (`beta60` and `rs20` need it). Where: [wp-10](reports/wp-10.md); the doc comment was corrected in I-1. Package: WP-10.
25. **Completed bars only**: 5- and 15-minute values change only when their bucket completes; daily features are as of the previous close. Tested by `features_never_read_a_bar_in_progress`. Where: [wp-10](reports/wp-10.md). Package: WP-10.
26. **`rv_m` needs 22 sessions of minute bars; the market kept 10**, so `rv_m` was `None` for the first 12 sessions. Decided: `intraday_history_days = 22`. On `wp/wp-32`, e32fb84 delivers 22 sessions and 947c08e caps feature retention at 10; the WP-32 builder's notes measure memory with 22 days of minute history above the 400 MB budget (for WP-32 to record). Where: [wp-10](reports/wp-10.md), [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md). Package: WP-10, decided after I-1.
27. **`bb_width_pctile` is a fraction in 0–1, given once 60 bandwidths are stored** (a strict 120 would leave it `None` after the 80-day warm-up). WP-17 assumed 0–1 independently, so they agree. Where: [wp-10](reports/wp-10.md), [wp-17](reports/wp-17.md). Package: WP-10.
28. **Indicator edge conventions** (first true range `h − l`, RSI 100 with no losses and 50 with no movement, ADX zero rules, population standard deviation in Bollinger, `%B` `None` on zero width). Where: [wp-10](reports/wp-10.md), [06](../06-features-and-screener.md). Package: WP-10.
29. **"No allocation after warm-up" holds by design but has no test**: a counting allocator needs `unsafe`, which the workspace forbids. Where: [wp-10](reports/wp-10.md). Package: WP-10.
30. **`on_session_open` and `warm_up` use `UsEquityCalendar` internally**, not an injected calendar. Where: [wp-10](reports/wp-10.md). Package: WP-10.

## Models and calibration

31. **The cold-start loop.** Below 20 resolved cases a probability is `Uncalibrated` with `lo = p − 0.15`; that keeps `exp_r_net_lo` below `min_edge_r`, and calibration learns only from plans that passed that rule, so a fresh run never trades. Done: decided as shadow plans plus five burn-in sessions (ADR 015), on `wp/wp-32`. Where: [wp-30](reports/wp-30.md), [wp-18](reports/wp-18.md), [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md). Package: found by WP-30.
32. **The edge rule and Kelly sizing used different formulas.** The edge rule reads the Monte Carlo `exp_r_net_lo`; sizing used the two-outcome `f* = p_lo − (1 − p_lo)/b`. Plans with `exp_r_net_lo` from +0.008 to +0.085 got `kelly_scale = 0`. Decided: `f* = exp_r_net_lo / r2_net_lo` (ADR 016) and a `kelly_enabled` switch. Where: [wp-12](reports/wp-12.md), [wp-13](reports/wp-13.md), [integration-2](reports/integration-2.md). Package: found in I-2.
33. **Full-session outcome simulation takes 7.9 ms against 4 ms.** Accepted: the scan budget binds and is met. The follow-up page says docs/07 §6 gives 4 ms up to 120 minutes and 8 ms for a full session; docs/07 at c98a518 states only the 4 ms figure. Where: [wp-12](reports/wp-12.md), [integration-1](reports/integration-1.md). Package: WP-12.
34. **Student-t shocks come from an inverse-CDF table** for integer ν 3–30 (cubic Hermite, Newton refinement in the outer cells), because ChaCha8 draws are the cost that matters. Where: [wp-12](reports/wp-12.md). Package: WP-12.
35. **Regime refits start at 120 sessions**; before that the probabilities are uniform and the state is `Chop`. Regime probabilities are a filtered posterior and carry no calibration status (WP-33 item 3 kept it that way). Where: [wp-12](reports/wp-12.md), [wp-20](reports/wp-20.md). Package: WP-12.
36. **Refits happen only at the session open**, including the calibrator, so resolutions during a session take effect the next day; with forced trend days trades first appear on day 3. Where: [wp-30](reports/wp-30.md). Package: WP-30.
37. **Stated `p_raw` was below the observed rate on forced trend days** (0.24 against 0.57; 0.36 against 0.76). Not a bug: forced days are outside what the model learnt. Where: [integration-2](reports/integration-2.md). Package: I-2.
38. **The `pace` ratio is clamped to [0.1, 10]** before `pace^κ`, a guard against a zero or huge early realised variance. Where: [wp-12](reports/wp-12.md). Package: WP-12.

## Patterns

39. **`reset(sigma_day_open, open_px)` needs both values above zero, or every bar is ignored** (`not_ready_ignores_bars`). Where: [wp-17](reports/wp-17.md). Package: WP-17.
40. **The day-type prior must use yesterday's labels, never today's**: the labeller is retrospective. Where: [wp-17](reports/wp-17.md). Package: WP-17.
41. **The filter's status is `Uncalibrated` with `n = 0`**; the kernel fills status and `n` from the calibrator's temperature fit. Where: [wp-17](reports/wp-17.md), [wp-30](reports/wp-30.md). Package: WP-17.
42. **A missing 5-minute bar is scored exactly** as one increment over `k` steps. Where: [wp-17](reports/wp-17.md). Package: WP-17.

## Screener and strategies

43. **Missing input fails low**: a rule whose input is missing fails with its low-side code; a missing pump estimate does not reject. Where: [wp-18](reports/wp-18.md). Package: WP-18.
44. **`Skip` against `Abstain`**: `Abstain` only when the playbook's forming condition held, otherwise `Skip`, which records nothing. Where: [wp-18](reports/wp-18.md). Package: WP-18.
45. **Stateless invalidation approximates "two closes below VWAP"** from `ret_5m` and `vwap_slope`; a counter feature was requested and deferred. Where: [wp-18](reports/wp-18.md). Package: WP-18.
46. **Pump-pattern risk is an input to the screener**, because `artha-screener` may not depend on `siddhi-patterns`. Where: [wp-18](reports/wp-18.md). Package: WP-18.
47. **Price rounding**: entry triggers rounded up to the tick, limits to the nearest tick, stops and targets down for a long. Where: [wp-18](reports/wp-18.md). Package: WP-18.

## Portfolio and sizing

48. **Accept an entry before the next gate decision**: `pf.accept_entry` must run after each approval and before the next `evaluate`, or the next decision sees stale cash. Where: [wp-13](reports/wp-13.md), [wp-30](reports/wp-30.md). Package: WP-13.
49. **Cash per share is stricter than the specification** (`max(E × (1 + buffer), reservation price) + commission`), so an approved reservation always fits. Where: [wp-13](reports/wp-13.md). Package: WP-13.
50. **`binding = zero` hid an exhausted bucket** (afternoon envelope 13,636 with 13,605 used). Decided: `SizingBound::MinNotional` and `binding` names the bound that reached zero. Where: [wp-13](reports/wp-13.md), [integration-2](reports/integration-2.md). Package: found in I-2.
51. **Bucket `used` never falls within a session**; the fixture and the screens follow the same rule. Where: [wp-13](reports/wp-13.md), [wp-21](reports/wp-21.md). Package: WP-13.
52. **The bucket weights sum to 110 %**; the build uses normalised fractions marked illustrative (ADR 009 open). Where: [14](../14-roadmap.md). Package: specification.

## Risk gate

53. **A 10,000-case property test did not catch a planted bug in the gate's cash formula**; a boundary test (sized exactly to the room passes, one more share fails) does. Where: [wp-13](reports/wp-13.md). Package: WP-13.
54. **Sign of the daily-loss check**: `daily_loss` against `-0.015` while `drawdown` used `+0.06`. Decided: both positive fractions, pass when `value ≤ limit`. Where: [wp-13](reports/wp-13.md), [wp-21](reports/wp-21.md), WP-33 item 9. Package: found by WP-21, seen live in I-2.
55. **Exits run only four checks**; `Halted` passes for an exit (the broker queues it). Where: [wp-13](reports/wp-13.md). Package: WP-13.
56. **Every allocated plan is gated, including `qty = 0`**, which is rejected with `ZeroQuantity`; this is why every smoke-run plan showed a decision. Where: [wp-30](reports/wp-30.md). Package: WP-30.
57. **The kill switch does not re-engage on the same breach after a disarm**, but `DrawdownLimit` keeps refusing entries until drawdown is back under the limit. Where: [wp-13](reports/wp-13.md). Package: WP-13.

101. **The daily-loss check recorded a negative ratio against a negative limit and passed strictly below it**, while the limit action fired at `≥`. Done (WP-33): both loss checks state a positive loss against a positive limit and pass at `value ≤ limit`; the actions fire past the limit. The old and new `value` are exact negatives, so the additive test negates them back and its pinned digests did not move. Where: [09 §5](../09-portfolio-and-risk.md), [wp-33](reports/wp-33.md). Package: WP-33.

## Paper broker

58. **Fill prices were off the tick** (46.98631978958729 while the ledger charged 46.99). Decided: round every fill adversely to the tick after spread and impact. Where: [wp-14](reports/wp-14.md), [integration-2](reports/integration-2.md). Package: WP-14, found in I-2; fixed on `wp/wp-32` (9508543).
59. **Cancel a bracket's children before submitting an `Exit` for the same shares**, or the sell check rejects it. Where: [wp-14](reports/wp-14.md). Package: WP-14.
60. **No order fills in the step it was created**, except a child stop under rule 2 of 10 §3.5: the look-ahead barrier for execution. Where: [wp-14](reports/wp-14.md), [wp-30](reports/wp-30.md). Package: WP-14.
61. **The core doc comment of `same_bar_stop` described the wrong rule** (rule 1, not rule 2); corrected in I-1. Where: [wp-14](reports/wp-14.md). Package: WP-14.
62. **A proptest regression file is committed** (`tests/properties.proptest-regressions`): the property test once found a failing case that is now replayed. Where: [wp-14](reports/wp-14.md). Package: WP-14.
63. **The shadow tracker is long-only, first target only, one share, gross.** Where: [wp-14](reports/wp-14.md). Package: WP-14.

## Evaluation

64. **`equity_daily` holds the closes `E_1..E_D`; `E_0` is `start_equity`**; passing `E_0` in the series shifts every return. Where: [wp-15](reports/wp-15.md). Package: WP-15.
65. **Every ratio is `None` below 30 trades**; the console shows "n too small". Where: [wp-15](reports/wp-15.md), [wp-22](reports/wp-22.md). Package: WP-15.
66. **PSR and DSR were checked against values computed separately** (0.9197910937675732 and 0.8829279036000192). Where: [wp-15](reports/wp-15.md). Package: WP-15.
67. **Trades belong to the session of their exit**, by New York date. Where: [wp-15](reports/wp-15.md). Package: WP-15.

## Store

68. **`create_run` before `apply`**; applying to an unknown run fails and writes nothing. Replays with `seq <= last_seq` are skipped, so `seq` must strictly increase. Where: [wp-16](reports/wp-16.md). Package: WP-16.
69. **Lists are capped at 500 rows per page**, which is why the console loaded "up to 500 rows" where a filter was missing (WP-33 items 2 and 7). Where: [wp-16](reports/wp-16.md), [wp-21](reports/wp-21.md). Package: WP-16.
70. **`portfolio.at_close` was added** because `every=session` could not pick out close rows. Where: [wp-16](reports/wp-16.md). Package: WP-16.
71. **The engine must not depend on the store**: the store declares the engine, so the reverse edge would be a cycle. Where: [wp-16](reports/wp-16.md), [integration-1](reports/integration-1.md). Package: WP-16.

## Engine

72. **Default rules propose no plan**: 0 plans in 3 sessions; 0 trades in 200 × 60. The end-to-end test uses forced trend days and `min_edge_r = -2`. Where: [wp-30](reports/wp-30.md). Package: WP-30.
73. **Scans run every 5 completed minutes and at each bucket start**; the interval is a constant, not configuration. docs/02 §4 was corrected. Where: [wp-30](reports/wp-30.md). Package: WP-30.
74. **Invariants are checked after every step in debug builds**, which is why the debug suite takes about 3.3 minutes. Where: [wp-30](reports/wp-30.md). Package: WP-30.
75. **Bad market data becomes `DataFault` events; the kernel never panics on it.** Where: [wp-30](reports/wp-30.md). Package: WP-30.
76. **Invalidation exits one minute after the scan that saw it**; `BucketEnd` exits are not used. Where: [wp-30](reports/wp-30.md). Package: WP-30.

## API and binary

77. **Malformed input answered in plain text** (axum's default) until 9965aac; now 422 for bodies and 400 for queries and paths, with the error envelope. Where: [wp-31](reports/wp-31.md). Package: WP-31.
78. **`artha-api` regenerates bars with `artha-market`**, which docs/02 §2 had limited to the engine; an exception was added (cd8650d). Where: [wp-31](reports/wp-31.md), [integration-2](reports/integration-2.md). Package: WP-31.
79. **Wire shapes differ from what docs/04 suggests** (order `intent` nesting, numeric `SymbolId` except `ScreenerRow.ticker`, cash `{settled, unsettled, reserved}`, plan detail `{plan, allocation, decision, orders, fills, trade}`). Where: [wp-31](reports/wp-31.md). Package: I-2 notes.
80. **`truth_revealed` is kept in memory only**, and the backtest `config_hash` is computed with `seed = 0`. Where: [wp-31](reports/wp-31.md). Package: WP-31.
81. **Start the server from the repository root**: the default `--config` is `./config`. Where: [wp-31](reports/wp-31.md). Package: WP-31.
82. **A manual buy needs `stop_px`**, or the gate answers `invalid_stop`. Where: [wp-31](reports/wp-31.md). Package: WP-31.
83. **Passing criterion flags to library test harnesses failed `make bench`**; the bench targets are now named (34585ab). Where: [wp-31](reports/wp-31.md). Package: WP-31.

102. **`rv_pace` cannot be recomputed from stored data**: it needs the day's σ at the open and the fitted seasonal profile, which only the kernel holds. Done: the driver records them per day for the active run; stored runs answer `null`. Where: [04 §4](../04-api.md), [wp-33](reports/wp-33.md). Package: WP-33.
103. **A manual order makes no plan**, so the decision "plan, decision and order carry `client_ref`" reads as decision and orders; the reference is made by the API, not the client. Where: [04 §7](../04-api.md). Package: WP-33.
104. **List items carry the ticker by wrapping, not by changing core types** (`#[serde(flatten)]` plus `ticker`), so the stored JSON and the kernel stream stay as they were. Where: [04 §1](../04-api.md). Package: WP-33.

## Console

84. **The console foundation started before the full specification** and wrote its types by hand, leaving ten `TODO(contract)` markers until the OpenAPI document existed. Where: [wp-01](reports/wp-01.md). Package: WP-01.
85. **`api.ts` typed the response of a POST with a body as `never`**; fixed by WP-22, WP-20's cast removed in 748d080. Where: [wp-01](reports/wp-01.md), [wp-22](reports/wp-22.md). Package: found by WP-20.
86. **Fast keys acted on the previous render's selection** (router updates render in a transition); intermittent failures in keyboard specs. Fixed in cb48e7e. Where: [console-integration](reports/console-integration.md). Package: found by WP-20.
87. **The light-theme "down" colour failed contrast** (4.497:1 on warn-bg; about 4.3:1 on a selected row); changed from #b8460f to #a83f0c. Where: [wp-22](reports/wp-22.md), [wp-20](reports/wp-20.md). Package: WP-22.
88. **Two Playwright port variables** (`AS_E2E_PORT` and `E2E_PORT`) were the only merge conflict; both are accepted. Where: [console-integration](reports/console-integration.md). Package: console integration.
89. **The global bar labelled stored paper runs "SYNTHETIC · BACKTEST"**; the badge now reads the run's own mode (37de9ba). Where: [wp-22](reports/wp-22.md). Package: found by WP-22.
90. **A selector that builds a new object re-renders every frame** (`useLive`). Where: [wp-01](reports/wp-01.md). Package: WP-01.
91. **Fixtures live in `web/fixtures/`**, not `src/fixtures/` as docs/12 had said. Where: [wp-01](reports/wp-01.md). Package: WP-01.
92. **Fifteen API needs** were found while building on fixtures (allocation on plan lists, day filters, pending settlements, `client_ref`, RV-pace series, …); fourteen decided yes in WP-33. Where: [console-integration](reports/console-integration.md), [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md). Package: WP-20 … WP-22.

105. **50 symbols give no setup on seed 7**, in the default configuration and under the exercise preset alike, so the real end-to-end suite runs both of its runs on 200 symbols. Where: [wp-40](reports/wp-40.md), [contract-changes](contract-changes.md). Package: WP-40.
106. **The console showed exposure and open-risk checks as percentages of equity** while the gate records dollars (and shares for the liquidity cap): "162,960.0% against 1,000,000.0%". Values are now shown in their units and the fixtures use the gate's units. Where: [wp-40](reports/wp-40.md). Package: found by WP-40 in the real run.
107. **After a burn-in the first reported session opens with a scan already on the screener at 07:00 ET**, so a manual order sent then is refused as outside the session; the end-to-end test steps to the regular session's first scan before ordering. Where: [wp-40](reports/wp-40.md). Package: WP-40.
108. **A list page stops at 500 rows** (`MAX_LIMIT`), and a 3-session, 200-symbol run has more abstentions than that; the console now says "The first 500 … choose one day to see the rest" instead of presenting the page as the whole list. Paging is not built. Where: [wp-40](reports/wp-40.md). Package: WP-40.
109. **The live run's calibration counts no burn-in cases** (`from_burn_in = 0`) although its burn-in resolved 19: burn-in is never stored, as WP-32 recorded. The console prints both numbers side by side. Where: [wp-40](reports/wp-40.md), [wp-32](reports/wp-32.md). Package: WP-40.
110. **Across-seed expectancy and Sharpe are 0, not null, when every seed is below the sample-size gate**; the console reads them as "n too small". Where: [wp-40](reports/wp-40.md). Package: WP-40 (engine side not changed).
111. **The OpenAPI document referred to four schemas it did not define** (`Timeframe`, `Every`, `GroupKey`, `ShadowQuery`); the console's type generator had filled them in by hand. Now defined; the generator fails on any missing schema. Where: [contract-changes](contract-changes.md). Package: WP-40.

## Documentation site

93. **The guides were written while the CLI was a skeleton**, so nine commands are stated from the specification and must be run in WP-42. Where: [wp-41](reports/wp-41.md). Package: WP-41.
94. **The site's statistics are counted, with their sources stated**, and the test count (394) predates wave 2. Where: [wp-41](reports/wp-41.md). Package: WP-41.
95. **`npm audit` reports 4 moderate advisories** in the `svgo` chain; the forced fix was not applied. Where: [wp-41](reports/wp-41.md). Package: WP-41.

## Build, tools and process

96. **Build output per worktree is large**: removing nine worktrees freed about 13.6 GB (I-1) and two about 14 GB (I-2). Each package uses its own target folder, and `df -h ~` is checked before the first build. Where: [integration-1](reports/integration-1.md), [integration-2](reports/integration-2.md). Package: integrators.
97. **A safety check blocked a cleanup line in the `make e2e` recipe**, so the recipe reuses a fixed data directory under the cargo target folder instead of deleting one. Where: [wp-31](reports/wp-31.md). Package: WP-31.
98. **`make e2e` exits 2 on `phase-1`** because the console is on `int/web`. Where: [integration-2](reports/integration-2.md). Package: I-2.
99. **Commit times are not build times**: the six WP-12 commits all carry 19:06, and builder reports sometimes count commits differently from the branch (WP-01, WP-21). Where: [wp-12](reports/wp-12.md), [wp-21](reports/wp-21.md). Package: WP-43.
100. **Headless browsers**: one shared copy outside the user's documents folder, pages served over HTTP rather than opened as files (`AGENTS.md`). Package: all console packages.

## Acceptance (WP-42)

112. **The kernel's debug fill check contradicted the fill rules it guards.** Seed 11 of the 20 × 20 property run stopped with "stop sell fill 60 above its stop": a stop that triggers inside a bar may fill at a worse price in that bar (docs/10 §3.6), but the check forbade it in every bar. Done: the broker reports triggered stops before the minute and the check allows the gap only for them; property 9 of docs/13 now says so; an ignored test runs the 20 × 20 property sweep with debug assertions in release. Where: [wp-42](reports/wp-42.md), [contract-changes](contract-changes.md). Package: WP-42.
113. **Seed 7 has no setup on its first two sessions**, so A3 as written (2 sessions) gives no plans under either configuration; the third session gives 7 plans. Done: A3 run with 3 sessions, recorded as a reading. Where: [contract-changes](contract-changes.md). Package: WP-42.
114. **`truth_revealed` was lost on restart**, so a revealed run's evaluation stopped saying it had seen the truth. Done: stored (migration 3), shown as a `TRUTH` badge and on Evaluation. Package: WP-42.
115. **Timing per stage shows `session_open` and inference dominate.** In a 200-symbol paper run `session_open` is about 10 ms per session; in a 200 × 60 backtest it is 46 % of kernel time (54 ms per session); in a 50-symbol exercise backtest inference is 55 % of it. Done: spans per stage, `/metrics` `stages`, `artha backtest --timing`. Where: [debugging guide](../guides/debugging.md#6-debug-logging-and-per-stage-timing). Package: WP-42.
116. **Stated `P(target)` is too low on held-out seeds** (about 0.26 stated against 0.44–0.49 observed; Brier 0.2586 against a base-rate 0.2495 over 20 × 60 sessions; 4 of 911 cases `calibrated`). A9 fails and is listed, not tuned: held-out seeds are for reports only. Package: WP-42.
117. **The regime filter is accurate but overconfident on held-out seeds**: accuracy 0.40 against 0.25 uniform (persistence 0.396), log loss 5.9 against 1.39 uniform. Day-type log loss beats uniform (1.17–1.28 against 1.61). Package: WP-42.
118. **The guides named flags that did not exist** (`artha backtest --set`, `--keep-events`) and a stale "console not on `phase-1`" note. Done: `--keep-events` implemented as docs/03 §10 specified; `--set` removed from the guide (use a copy of `config/` or `ARTHA__SECTION__KEY`); every guide command re-run as written. Package: WP-42.
119. **A backtest stores only trades, summaries and session-close portfolio rows by default**, so following a plan of a backtest run in the API finds nothing; `--keep-events` (command line only) or a paper run does. Package: WP-42.
120. **The `shadow` filter takes `only`, `exclude` and `include`**, not a boolean; `shadow=true` answers 400. Written in the debugging guide. Package: WP-42.

## Null market, offsets and memory (WP-44)

121. **The shadow tracker exited a timed-out case at the close, the broker at the bid.** So every timeout of a shadow case was half a spread better than a real trade could be, which biases the calibration cases upward. Found by the null-market check: paired over development seeds 11–90, shadow minus real trade +0.043 R on timeouts against +0.006 R on stops. Done: a timeout sells at `max(c − half spread, min(l, c))` on the tick; two tests fail without the fix. Where: [10 §6](../10-paper-execution.md), [wp-44](reports/wp-44.md). Package: WP-44.
122. **CLI output hashes are not reproducible between invocations**, because the run id comes from the wall clock and plan ids carry it. Only fixed-id runs (the engine example, the tests) can be compared byte for byte. Where: [wp-44](reports/wp-44.md). Package: WP-44.
123. **A plan's own cost estimate is about three times the realised cost** (about 0.25 R against 0.08–0.12 R on the null and standard markets). "R before costs" built as `r + est_cost` therefore showed a false edge on the null market (+0.43 R, interval above 0); valuing trades at quote mids does not. Done: the null-market check uses mids; the estimate is printed beside the realised cost. Where: [13 §5](../13-testing-and-gates.md) rule 9, [contract-changes](contract-changes.md). Package: WP-44.
124. **The null-market check 1 has little power on its seeds.** The exercise preset makes 23 trades in 10 seeds × 60 sessions on the null market, below the platform's own 30-trade floor; their mean R after costs is +0.18 (90 % interval −0.22 to +0.60), so C2 ("mean after costs below 0") fails while C1 and C3 pass. Over 80 development seeds (11–90; 401 trades) the same machinery gave −0.052 R after costs (SE 0.058) and +0.018 R at mids (SE 0.063), and no fill outside its bar or entry at or before the plan's bar was found. Recorded as an open question; the bound is not moved. Where: [wp-44](reports/wp-44.md). Package: WP-44.
125. **Generator directional terms are all value multiplications**, so one `drift_scale` can switch them off without changing any random draw: `drift_scale = 1` is bit-identical, and the null market has the same regimes, day types and volatility as the standard one with the same seed. The Range pull counts as directional (predictable reversion); the unscripted overnight gap does not (symmetric noise). Where: [05 §4.1](../05-mock-market.md), [ADR 017](../adr/README.md). Package: WP-44.
126. **The playbook offset's widening dominates for young playbooks.** At `n_s = 5` and `|δ| = 0.4` the interval widens by 0.36 on each side, so `exp_r_net_lo` drops and Kelly sizes zero; on the default 5 × 60 × 200 backtest entered plans fell from 68 to 49. Two engine scenarios (kill switch, daily-loss limit) that needed a trade within 3–4 sessions under Kelly sizing now run under the exercise preset, assertions unchanged. Where: [07 §7.2](../07-siddhi-inference.md), [wp-44](reports/wp-44.md). Package: WP-44.
127. **The warm-up's 22 sessions of minute bars were the memory peak.** Streaming them through the models one session at a time (`warmup_streamed`, `Kernel::from_streamed_warmup`) cut one 200 × 60 backtest worker from 407 MB to 195 MB footprint with a bit-identical output. Feeding minute sessions before daily bars changes no feature (a test compares both orders). Where: [02 §10](../02-architecture.md), [wp-44](reports/wp-44.md). Package: WP-44.
128. **`artha-eval` cannot use `siddhi-models`' isotonic fit** under the dependency rule, so the report's end-of-run offsets use a small local copy of pool-adjacent-violators. Where: [contract-changes](contract-changes.md). Package: WP-44.


## Honest probabilities (WP-47)

129. **Hard regime labels left a label at probability zero.** Two fitted states often share a label, and then another label gets nothing, so the true regime sometimes had probability 0: log loss 6.97 on seeds 1–20 (standard market). Soft labels from each state's drift standard error (`252·√(var_r/n_s)`) and a fixed volatility standard error, plus a 4 % uniform floor, brought it to 1.355 (uniform 1.386) with accuracy 0.348 (was 0.359) and Brier 0.811 (was 1.204; uniform 0.75). It is still worse than the climatology reference (log loss 1.133, Brier 0.643) and the Brier score is still above uniform: open, and no temperature was fitted, because the model never sees truth labels. Where: [07 §3](../07-siddhi-inference.md), [wp-47](reports/wp-47.md). Package: WP-47.
130. **Soft labels moved a test expectation.** On the hand-built chain of `warm_up_then_nowcast` the top labels changed from four distinct ones to Bull, Bear, Bear, Stress: the two middle states' drifts lie within a standard error of the band. The test now checks the first and last labels and the membership conditions. Where: `siddhi-models/src/regime/tests.rs`. Package: WP-47.
131. **Below 20 cases the stated probability was the raw one, about 0.26 for events at about 0.47.** The level correction `p_raw + n/(n+20)·(ȳ − mean p_raw)` with 20 burn-in sessions raised all-case Brier skill on seeds 1–20 from +0.017 to +0.032 (standard market) and moved the hard market from +0.007 to −0.001; reported-session skill went from +0.027 to +0.039 (standard) and to −0.032 (hard). The correction is not continuous with `Shrunk` at 20 cases (measured jump +0.115 in the test). Where: [07 §7.2](../07-siddhi-inference.md), [wp-47](reports/wp-47.md). Package: WP-47.
132. **More burn-in means fewer plans.** With 20 burn-in sessions the learned day-type prior proposes fewer setups: on seeds 1–20 the standard market went from 1,848 to 1,645 plans. Seed 5's forced trend day in the API trading tests proposes none after 20 burn-in sessions (1 after 5), so those tests keep `burn_in_sessions = 5`. Where: [contract-changes](contract-changes.md). Package: WP-47.
133. **The entry-conditional outcome changed little because most entries are near the price.** Mean `p_entry` was about 0.97 (standard) and 0.96 (hard); raw Brier 0.280541 → 0.279805 (standard) and 0.213397 → 0.213803 (hard). The adoption rule, written before the measurement, needed both lower, so `immediate` stays the default. Where: [07 §6.2](../07-siddhi-inference.md). Package: WP-47.
134. **Forcing inline on the random draws made the simulation faster for both models.** The conditional full-session plan measured 9.7 ms against 8 ms; tighter loops and a fast path for "everyone entered" were not enough; `#[inline(always)]` on `Draws::unit`, `Shock::draw` and `TTable::sample` gave 7.8 ms, and the immediate rows also fell (typical 2.30 ms, wide 7.15 ms). The conditional wide row stays at the budget line (7.78–8.29 ms over five runs); machine noise between sessions is about 6 %. Where: [02 §10](../02-architecture.md). Package: WP-47.
135. **The day-type posterior on the hard market is worse than uniform**: log loss 1.91–2.09 against 1.609 on seeds 1–20, before and after WP-47 (on the standard market and on the held-out seeds it beats uniform: 1.16–1.27). A likely cause, not verified: the template bank expects the standard market's amplitudes, and the hard market's smaller moves make its labels ambiguous. Open. Where: [wp-47](reports/wp-47.md). Package: WP-47.
136. **The null-market check 1 still fails on C2 after WP-47**: the exercise preset's 33 trades on seeds 1–10 have a mean after costs of +0.214 R (90 % interval −0.149 to +0.567), while C1 (before costs, interval contains 0) and C3 (case R +0.016, z 0.94) pass. The defect hunt found nothing: trade R against its own shadow R differs by −0.001 (SE 0.013) on seeds 1–10; over development seeds 11–90 (406 trades) the mean after costs is −0.116 (SE 0.056); an audit of 439 trades on seeds 1–90 found no fill outside its bar's range and no entry in or before its plan's bar, with net R −0.092 (SE 0.054). The bounds were not changed. Where: [wp-47](reports/wp-47.md), finding 124. Package: WP-47.
137. **The throughput note of the backtest budget row is now read over every simulated session.** With 20 burn-in sessions the 200 × 60 backtest takes 14.0 s (under 20 s): 855 reported session·symbols per second, 1,140 counting burn-in. Where: [contract-changes](contract-changes.md). Package: WP-47.
138. **A release binary built before `web/dist` existed serves "Console not built" even after the console is built.** rust-embed with `allow_missing` tracks no files when the folder is missing at compile time, so `make e2e`'s `cargo build --release -p artha` does not rebuild `artha-api`. Touching `crates/artha-api/src/console.rs` (or a clean build) fixes it. Where: `crates/artha-api/src/console.rs`. Package: WP-47.
139. **With 20 burn-in sessions seed 7's three reported sessions have no setup**, in the default or the exercise configuration: the real-server e2e run (a) shows only empty states, and run (b) keeps 5 burn-in sessions to have a funded plan ([contract-changes](contract-changes.md)). Package: WP-47.
