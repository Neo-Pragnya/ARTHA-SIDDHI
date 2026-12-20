# Console integration — WP-20, WP-21, WP-22 into `int/web`

Record of the pass that merged the three screen branches into the console integration branch `int/web` and made the eight screens behave as one console. Written by WP-43 from the integrator's return value, the hand-off notes, the git history of `int/web` and the API-needs list the integrator wrote (builder log). The console chain stays off `phase-1` until WP-40 merges `int/web`; at c98a518 none of this is on `phase-1`. Screens show fixture data.

## Goal

The integration pass of [work-packages.md](../work-packages.md), applied to the console chain: merge each screen branch with `--no-ff`, reconcile shared files, run `npm run check`, the build and the full end-to-end suite, fix cross-screen breaks, and record what the screens need from the API that [04](../../04-api.md) does not give.

## What was built

| Commit | Time | What |
|---|---|---|
| 26eeea3 | 19:34 | Merge WP-20 (Desk, Symbol) |
| 3cb313f | 19:34 | Merge WP-21 (Plans, Portfolio, Orders) |
| 9939c8b | 19:34 | Merge WP-22 (Evaluation, Lab, Settings) |
| 37de9ba | 19:57 | Make the eight screens behave as one console (46 files, +560/−331) |
| cb48e7e | 20:23 | Answer a missing run the same way on every screen; stop fast keys acting on a stale selection (14 files) |
| 71a1b36 | 20:24 | Keep gate-check values whole; check open drawers with axe in both themes |
| 748d080 | 20:25 | Drop the manual-order cast now that POST results are typed |

New or consolidated modules (under `web/`): `src/ui/inspector.tsx` (one inspector for Desk, Plans and Orders), `src/lib/queries.ts` (policy, positions, trades and symbol-index queries), `src/lib/plan.ts` (entry price and id parsing), `src/ui/filters.tsx` (filter bars), `src/ui/BucketMark.tsx` (bucket marks), `src/ui/shell/RunGate.tsx` (the no-run notice), `e2e/console.spec.ts`, `test/plan.test.ts`. The unused route placeholder was removed.

## Public surface

The eight routes of [12 §6](../../12-frontend.md) on one shell. At this point the console had 107 source files, 21 Vitest files and 10 Playwright specs.

## Behaviour and nuances

- **The only merge conflict was the Playwright port variable**: WP-20 and WP-22 read `AS_E2E_PORT`, WP-21 read `E2E_PORT` (each with default 5199). Both are accepted now. `package-lock.json` did not conflict.
- **Fast keys acting on the previous selection.** React Router updates render in a transition, so the table's `j` then `Enter`, and the chart's `]` then `[`, could act on the selection or timeframe of the previous render. This caused intermittent failures in the Symbol and Lab keyboard specs. The table now remembers its own last choice, and URL updates start from the address bar rather than from the last render (cb48e7e). WP-20's keyboard test had been working around it by waiting between presses.
- **One inspector.** Docked from 1280 px; below that a non-modal drawer that opens on selecting a row, on `Enter` or from its Show button, and closes with Escape or Close, giving focus back.
- **One no-run state.** With no active run (`GET /runs/current` answers 404) every run-scoped screen shows its title and "No active run — start one in Lab." through `RunGate`.
- **Run badge** reads the run's own `config.mode` (`SYNTHETIC · PAPER` or `SYNTHETIC · BACKTEST`); viewing any stored run tints the bar and makes the console read-only. docs/12 §4 was updated to match on the console branch.
- **Visual fixes**: the screener no longer scrolls sideways at 1440 or 1024 px (it shows secondary columns only where they fit); the gate-decision Limit cell is whole; hidden tooltips no longer widen scroll areas; the global bar fits on one line at 1024 px; the Desk uses the common page header; Settings bucket marks and enabled states match other screens; the equity axis uses thousands separators; order times read like plan times; filter counts stay blank until their list has loaded instead of showing zeros.

## Deviations from the specification

None to docs/04 or core. The API-needs list (15 items) was written for WP-31 and WP-40 and decided by the architect as [WP-33](../wp-32-33-follow-ups.md):

| # | Need | Asked by | WP-33 decision |
|---|---|---|---|
| 1 | `ScreenerRow.top_pattern_p` as a full `Prob` | WP-20 | yes: `top_pattern: Option<{ kind, prob }>` |
| 2 | `?symbol=` on `/fills`, `/trades` | WP-20 | yes |
| 3 | Calibration status for regime probabilities | WP-20 | no: a filtered model posterior, labelled so |
| 4 | RV-pace history | WP-20 | yes: `rv_pace` series in `/indicators` |
| 5 | Decision id for a manual order | WP-20 | yes: server-generated `client_ref` |
| 6 | Allocation on `GET /plans` items | WP-21 | yes: `qty`, `binding` |
| 7 | Day filter on `/plans`, `/abstentions` | WP-21 | yes: `?day=` |
| 8 | Pending settlements in `PortfolioSnapshot` | WP-21 | yes |
| 9 | Sign of `daily_loss` and `drawdown` | WP-21 | both positive; pass when `value ≤ limit` |
| 10 | `seeds_done`, `seeds_total` | WP-22 | yes |
| 11 | Headline result on `GET /runs` items | WP-22 | yes: `net_pnl`, `trades` |
| 12 | Equity band across seeds | WP-22 | yes: `equity_band` |
| 13 | `rsi` series key | WP-20 | yes; list `set=` values in the OpenAPI document |
| 14 | `every=` on `/portfolio/history` | WP-22 | yes, plus `every=day` |
| 15 | Fixture WebSocket ignores `?fixture=` variants | WP-20 | console only, no change |

## Tests and what each group proves

- Vitest: 21 files, 232 tests.
- Playwright: 116 passed, 0 failed. 11 are in the new `e2e/console.spec.ts`: every screen's shell, no sideways scroll at 1024 and 1440 px, the drawer with axe in both themes, and the no-run notice.

## Commands run and real results

- `npm run check`: 21 files, 232 Vitest tests passed.
- `npm run build`: clean.
- `AS_E2E_PORT=5331 npx playwright test`: 116 passed, 0 failed.
- Screenshots: all eight screens at 1440 and 1920 px in both themes, 1024 px views, the drawers and the no-run states, in the builder log folder. WP-41 copied the eight 1440 px dark screens into its documentation branch.

## Measurements

Bundle: the initial chunk is 128.7 kB gzip plus 7.6 kB of CSS (budget 350 kB). Lightweight Charts is a lazy 60.2 kB chunk; screen chunks are 3.5–11 kB gzip.

## Not done / stubbed

Remaining defects at the end of the pass: the inspector cannot be resized (docs/12 §4 asks for it); the RV-pace pane is a browser estimate; volume bars are not coloured by relative volume; the fixture's cancel and close routes change nothing; with one session the Evaluation daily-results bar fills its panel.

## Open questions

The API needs above, all decided in WP-33.

## Who built it

- Model: Claude Opus 5.5 (integrator).
- Branch `int/web` (cut from `wp/web-foundation`), 2026-12-19 19:34–20:25, commits listed above. The three screen worktrees were removed; their branches kept.
- After this pass `int/web` received a merge of `phase-1` (39cf6c4 21:38) and the WP-40 first-pass commits 7f9dbef, bba46fd, ebec438 (21:51–22:16); those belong to WP-40's record.
