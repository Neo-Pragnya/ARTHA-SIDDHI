# Integration 2 — engine and API into `phase-1`

Record of the second integration pass (I-2): merging WP-30 (`artha-engine`) and WP-31 (`artha-api`, `artha` binary) into `phase-1`, the checks, the benchmarks against the budgets, and a smoke test over HTTP. Written by WP-43 from the integrator's return value, its smoke-test and benchmark notes and logs (builder log), the git history and [contract-changes.md](../contract-changes.md) at c98a518.

## Goal

From [work-packages.md](../work-packages.md): merge the engine and the API, run `make check`, `make determinism` and `make contracts`, measure the [docs/02 §10](../../02-architecture.md) budgets, exercise the product over HTTP, record readings and defects, remove merged worktrees and build output, and update the hand-off.

## What was built

| Commit | Time (2026-12-19) | What |
|---|---|---|
| 746fc15 | 21:17 | Merge WP-30 `artha-engine` |
| 1223133 | 21:17 | Merge WP-31 `artha-api` and the `artha` binary |
| cd8650d | 21:33 | Record the wave 2 API readings in the contract log; add to docs/02 §2 the exception that `artha-api` may use `artha-market` at run time to regenerate a run's bars |

No merge conflicts. No Makefile target added (every target the pass needed already existed). The console branch `int/web` was **not** merged into `phase-1` in this pass; `phase-1` was merged into `int/web` later (39cf6c4, 21:38) for the console's first live-API pass (WP-40).

## Public surface

No new code. The contract-log row of this pass accepts the deviations of [docs/04 §11](../../04-api.md) listed in [wp-31.md](wp-31.md), and docs/02 §2 now names the `artha-api` exception.

## Behaviour and nuances

The smoke test ran the release binary over HTTP (`artha serve` from the repository root, seed 7, 50 symbols, each run played unpaced at speed 0 and finishing in about 2 s):

| Run | Settings | Result |
|---|---|---|
| Backtest | seeds 1..3, 3 sessions, headless | 0 trades |
| A | defaults, 2 sessions | 30 candidates, 156 scans, **0 plans**, 0 decisions, orders, fills or trades. Abstentions: `no_setup` 496, `costs_exceed_edge` 4 |
| B | defaults plus `strategies.min_edge_r = -1` | 3 plans, all rejected with `zero_quantity` (p_lo about 0.23, so the Kelly fraction is below zero) |
| C1 | forced trend-up days (`market.scripts`), `min_edge_r = -2`, 2 sessions | 86 plans, all rejected: `zero_quantity` (82) or `bucket_closed` plus `zero_quantity` (4) |
| C2 | as C1, 3 sessions | 30 candidates (20 eligible), 132 plans, 132 decisions (3 approved), 9 orders, 4 fills, **2 trades**, 11 ledger entries |

The two trades of C2, both `range_break_long` and both closed at target: plan 92, 212 shares, entry limit 46.99, fill 46.9863, exit 47.81, +173.52 (1.95 R), 61 minutes; plan 93, 160 shares, 22.77 to 23.04, +43.07 (1.92 R), 32 minutes. End of run: settled cash 86,394.92, unsettled 13,821.67, equity 100,216.59, no negative cash. Calibration at the end: n = 99, base rate 0.505, Brier skill −0.18, ECE 0.27. "Green" rests on run C2, which is the same set-up as the engine's end-to-end test; the default settings do not trade.

Oddities the integrator wrote down (each traced to code and handed on):

1. **Default rules propose no plan.** The calibrator starts uncalibrated, and below 20 samples `p_lo = p − 0.15`, so no setup clears the edge rule. WP-32 was asked to fix this (shadow plans, burn-in, an exercise preset).
2. **The exercise preset as first specified still gives no order.** Lowering only `min_edge_r` lets plans through the edge rule, but Kelly sizing uses `p_target.lo`, and a fraction at or below zero gives quantity 0. WP-32 was extended (0ebd13d): preset with `kelly_enabled = false` and `risk_per_trade = 0.0025`, and f* = `exp_r_net_lo / r2_net_lo` from the outcome distribution.
3. **The edge rule and Kelly sizing disagree.** Plans 107, 112, 118, 119 and 123 (`power_hour_long`) had `exp_r_net_lo` from +0.008 to +0.085 yet `kelly_scale = 0` (p_lo about 0.44, targets about 1.2 R).
4. **`binding = zero` hides an exhausted bucket.** Plans 94–96 and 98: the afternoon envelope was 13,636 with 13,605 used. Decided: a new `SizingBound::MinNotional` (WP-32).
5. **Fill prices off the tick.** Fill 46.9863 while the ledger rounds to the tick (46.99); for one fill the ledger shows 9,961.88 against 9,960.70 from qty × fill price. Decided: fills rounded adversely to the tick (WP-32).
6. **`daily_loss_limit` shows −0.015** while the drawdown limit is +0.06 ([WP-33 item 9](../wp-32-33-follow-ups.md)).
7. **Stated `p_raw` below the observed rate on forced days** (bin 0.2–0.3: stated 0.24, observed 0.57; bin 0.3–0.4: 0.36 against 0.76; `drift_used` about 0.0013). Not a bug: the forced trend days are outside what the model learnt.
8. Nothing odd in cash, settlement, ledger kinds or bucket accounting otherwise.

## Deviations from the specification

The docs/02 §2 exception for `artha-api` (above). The wave 2 deviations of docs/04 §11 were accepted as recorded by WP-31.

## Tests and what each group proves

`make check` after the merges: **427 passed, 3 ignored**. Beyond the 394 of the [first integration](integration-1.md) (with the reconcile tests): `artha` 7 (3 unit, 4 CLI), `artha-api` 14 (5 unit; clock 2, determinism 2, rest 2 and WebSocket 3, each binary counting `validator_basics`), `artha-engine` 12. `make determinism`: engine 6 (5.46 s in release) and API 2, all pass.

## Commands run and real results

- `make check`: green, 427 passed, 3 ignored.
- `make determinism`: pass. `make contracts`: pass (the committed `web/openapi.json` is current). `make codemap`: no change.
- `make e2e`: exits 2, because `web/` has no `package.json` on `phase-1` (the console is on `int/web`).
- Worktrees `wt/wp-30` and `wt/wp-31` removed with about 14 GB of build output; branches kept; 1.4 TiB free afterwards.

## Measurements

All against the [docs/02 §10](../../02-architecture.md) budgets, release build, on the build machine:

| Measure | Result | Budget |
|---|---|---|
| Minute close, features only, 200 symbols | 33.8 µs [33.0, 35.0] | 150 µs |
| Minute close with a scan | 0.685 ms | 5 ms |
| Backtest 200 symbols × 60 sessions, 1 seed, 1 worker | 10.7 s (about 1,120 symbol-sessions per second; 0 trades with defaults) | 20 s |
| One generated session | 11.8 ms | 40 ms |
| Memory, 200 × 60 backtest | 338 MB maximum resident (295 MB peak footprint) | 400 MB |
| Store write batch | 31.4 ms | not budgeted |
| Outcome estimate (Monte Carlo) | typical 2.42 ms; Gaussian 2.38 ms; full-session wide 7.39 ms | 4 ms (see [WP-12](wp-12.md)) |
| REST `GET` portfolio / screener / metrics | 0.6 / 1.3 / 0.4 ms | 20 ms |
| WebSocket p99 latency, console first paint | not measured | |

Also measured: the features crate alone 18.6 µs; a small backtest 1.09 s and 333 MB.

## Not done / stubbed

- `int/web` not merged into `phase-1`; `make e2e` therefore cannot pass on `phase-1`.
- WebSocket latency and console paint not measured.

## Open questions

Items 1–6 above went to the orchestrator, which extended WP-32 (0ebd13d, 21:36) and kept item 6 in WP-33. See [wp-32-33-follow-ups.md](../wp-32-33-follow-ups.md).

## Who built it

- Model: Claude Opus 5.5 (integrator).
- Branch `phase-1`, commits 746fc15, 1223133 (21:17) and cd8650d (21:33), 2026-12-19.
