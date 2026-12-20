# WP-46c — Console for the case library and the backtest methods

Package record. Specification: [wp-46-case-library.md](../wp-46-case-library.md) (the console part), on the API of [WP-46a](wp-46a.md) ([04 §8a](../../04-api.md)) and the WP-44/WP-47 fields. The console as built is specified in [12 §5a, §5b, §6.7](../../12-frontend.md). Every result on these screens is on the synthetic market: it is a statement about the code and the generator, not about any real market, and nothing here is a claim about returns.

## Goal

Let the owner open a case in the console, see what it shows and how it is scripted, run it and see each expectation met or not with its observed value, and step through it to the moment that matters in the existing screens. Add the backtest methods to Lab (overrides, sweeps with the deflated Sharpe and its trials, a paired comparison by seed). Page every long list with `offset` and `meta.total`. Show the new server fields: market presets with the null-market notice, `p_entry`, the calibration evidence, the soft regime wording and the burn-in default. Stop the console logging 404s for `/runs/current` when no run is active.

## What was built

| Area | Files (under `web/`) | What |
|---|---|---|
| Examples tab | `src/pages/lab/examples/{model.ts,queries.ts,ExamplesTab.tsx,CaseView.tsx,ResultTable.tsx}` | Case list grouped by group with search (`cq=`), counts and j/k; case page with setup, the script in words, the decisive moment, expectations; Run with met/not met, expected against observed and hashes; Step through to just after the decisive minute; links to the stored run filtered to the case's symbol |
| CASE mark | `src/ui/shell/{caseScope.ts,RunBadge.tsx,Rail.tsx}`, `src/lib/adapt/cases.ts` | `CASE · <id>` in the global bar for a run started by a case (label `case: <id>`, also after a preset prefix and for a control run); the rail opens Plans, Orders and Portfolio filtered to the scripted symbol |
| Methods | `src/pages/lab/methods/{model.ts,queries.ts,MethodsFields.tsx,SweepView.tsx,PairView.tsx}`, `src/pages/lab/Backtests.tsx`, `src/pages/lab/index.tsx` | Override and sweep rows checked against `GET /config/keys`; sweep view with trials and the deflated Sharpe; paired comparison with interval and per-seed tables, and the unpaired choice after a refusal |
| Paging | `src/lib/paged.ts`, `src/ui/table/{DataTable.tsx,model.ts}`, the queries and tables of Lab runs and backtests, plans, abstentions, orders, ledger | `usePagedList` (infinite query, pages of 500), `footerText`, Load more |
| No-run gate | `src/lib/active-run.ts`, `src/lib/api.ts` | GETs under `/runs/current` answered locally with the server's 404 body while `/meta` says no run is active |
| New fields | `src/pages/lab/{MarketPresetField.tsx,NewRunForm.tsx,model.ts}`, `src/ui/ResultNotice.tsx`, `src/lib/notice.ts`, `src/ui/evidence/calibration.ts`, `src/pages/plans/Trail.tsx`, `src/pages/desk/Inspector.tsx` | Market preset choice and the NULL note and notice line; burn-in field with the server default as placeholder; calibration facts (raw → used, level correction, playbook offset, P(entry)); the regime caption "model posterior, not calibrated" |
| Types and client | `src/lib/types.ts`, `src/lib/api.ts` | WP-46a types (cases, sweeps, comparison, config keys, market preset) and paths; `CaseDetailWire` and `CaseRunResultWire` with adapters (see Deviations) |
| Fixtures | `fixtures/{cases.ts,methods.ts,lab.ts,routes.ts,session.ts,server/plugin.ts}` | Ten cases (one fails on purpose, one unit case, one with a control run), config keys, sweeps (409 until done), compare (422 on unpaired seeds), `offset` and `meta.total` on every paged list |
| Tests | `test/wp46c-model.test.ts`, `test/fixture-server.test.ts`, `e2e/examples.spec.ts`, `e2e/real/examples.real.spec.ts`; placeholder wait in five older specs | Below |
| Docs | `docs/12-frontend.md`, `docs/guides/console-tour.md` (+4 images in `docs/assets/console/`), `web/README.md`, this record, progress, findings, contract-changes | |

## Public surface

- URL state: `/lab?tab=examples&case=<id>&cq=<search>`; `/lab?tab=backtests&sweep=<sweep_id>`; `/lab?tab=backtests&pair=<A>,<B>[&unpaired=1]`. Screens opened from a case use the existing filters: `/?sel=T`, `/plans?day=all&q=T`, `/orders?q=T`, `/portfolio?pq=T&lq=T` (with `run=` for a stored run).
- Client modules: `lib/paged.ts` (`usePagedList(queryKey, fetchPage, {enabled, refetchInterval, pageSize})`, `pageState`, `pagingOf`, `SERVER_PAGE = 500`); `lib/active-run.ts` (`NO_RUN_TTL_MS = 3000`, `knowledge`, `noteMeta`, `noteActive`, `noteNone`, `isCurrentRunRead`, `startsRun`, `NO_RUN_BODY`); `DataTable` prop `paging: { total, loaded, hasMore, loadMore, loadingMore }`; `footerText(shown, matching, loaded, serverTotal)`.
- Test ids for the specs: `case-result`, `case-result-line`, `expectation[data-passed]`, `case-run`, `case-step`, `case-badge`, `decisive-moment`, `sweep-view`, `sweep-trials`, `sweep-running`, `pair-view`, `pair-metrics`, `override-row`, `sweep-row`, `grid-points`, `backtest-burn-in`, `backtest-market-preset`, `market-preset-select`, `null-market-form-note`, `null-market-notice`, `table-count`. `DataTable` placeholder rows carry `data-placeholder`.
- Server: no change.

## Behaviour and nuances

- **Step through** reads the clock after every step, because steps are uneven (measured on the real server): from a created run, `bucket` goes to 07:00 pre-market, the next `bucket` to 09:30; `session` goes to that session's close (post-market); `scan` moves 5 minutes; `minute` 1. Commands answer 202 and apply later, so after each step the console polls the clock until it changes (≤ 40 × 50 ms) and gives up after 400 steps. The target is `minute + 1`, so the decisive bar has been processed: for `fill.stop_gap` the clock stands at minute 78 (10:48 ET) with the 10:47 fill at $47 in the fills. `sessions_done` rises at the close (`artha-engine` schedule), so the post-market of the session before the target still reads `dayOffset` and steps on; the post-market of the target reads `dayOffset + 1` and stops.
- The decisive moment is the first **main-run** expectation that names a `minute` (with its `day_offset` and `symbol`; else the run's first scripted symbol). A case without one shows no decisive-moment line, and Step through stops at the first open (09:30 of the first session).
- The scripted symbol is resolved to a ticker through the run's symbol list (`/runs/{run}/symbols`, symbol index order). The CASE badge reads the label of the run in view, so it shows for a stored case run too.
- The console judges field agreement only for plain values (1e-9 relative), ranges and `one_of`; for other matchers (`contains`, `not`, `absent`, approximations it cannot see) it shows no ≠ mark. The server's `passed` decides met or not.
- Number display in results: up to 9 significant digits, typographic minus; a rounded zero in comparisons carries no sign (`0.00R`, not `−0.00R`).
- Sweep view while running: the real server answers **404** for `GET /backtests/sweeps/{id}` until every point is finished; docs/04 says 409. The console treats 409, or 404 while the backtests list has a running report, as "still running", polls, and refetches once the list says none is running. A 404 with nothing running is shown as not found.
- Compare: a 422 refusal shows the server's message (it mentions the CLI flag `--unpaired`) and a **Compare unpaired** button; a 409 (a report still running) polls.
- Paging: sorting and filtering are over the loaded rows; footers say "filtered from N loaded of M". Polling lists refetch every loaded page.
- No-run gate: "no run" is held for 3 s; "active" until a 404. The first run-scoped read after a page load waits for one shared `/meta`.
- Burn-in: the form's placeholder is the server default (`/config/defaults`, 20 on the real server, 5 in the fixtures); a value equal to the default is not sent.
- Playbook offset in the trail is the run's calibration report now, not the value at plan time (the plan carries no offset evidence).

## Deviations

- `src/lib/types.ts` is integrator-owned (web/README rule 1); WP-46c added the WP-46a wire types there because the screens need them and the generated schema already has them. Listed in [contract-changes](../contract-changes.md).
- `CaseDetailWire` and `CaseRunResultWire` instead of the generated types: the matchers are flattened maps, generated as `Record<string, never>`; the wire types are checked assignable by `ContractDrift`.
- Four images added to `docs/assets/console/` (outside the listed paths) because the console tour links its screenshots from there.
- Five older fixture specs (`plans`, `orders`, `lab`, `evaluation`, `portfolio`) now wait for a non-placeholder row before counting or focusing rows: they counted the eight skeleton rows when the first page was slow, which the extra `/meta` wait made more likely. The assertions are unchanged.

## Tests

- Vitest: 290 tests in 24 files (252 before; +32 in `test/wp46c-model.test.ts` for the gate, paging, footer, case labels, search/groups/j-k, script sentences, matchers, result rows, decisive moment and `nextStep`, overrides and sweeps, sweep rows, comparison rows, calibration facts, the null-market split and the backtest form; +6 in `test/fixture-server.test.ts` for the case, paging, sweep, compare and config-key routes).
- Playwright fixtures: 130 (119 before; +11 in `e2e/examples.spec.ts`: list and search, case page, Run pass and fail, unit case, keyboard path, Step through with the CASE mark and the rail filter, override + sweep + sweep table, paired comparison with the refusal and unpaired, market preset and burn-in, paging footer and Load more, axe with screenshots in both themes).
- Playwright real: 29 under `make e2e` (24 before); +5 in `e2e/real/examples.real.spec.ts` (three cases run from the tab with every expectation met as the server states them; Open run; Step through `fill.stop_gap` to minute 78 with the 10:47 fill; a 2-point sweep of `target_r` with trials and the deflated Sharpe; a paired comparison).

## Commands run and real results

- `npm run check` (= `make web-check`): Biome clean, tsc clean, Vitest 290/290.
- `AS_E2E_PORT=5293 npx playwright test --project=fixtures`: 130 passed.
- Fixture specs with tables, serially, `--repeat-each 4` after the placeholder wait: 136/136.
- `npx playwright test e2e/real/examples.real.spec.ts` against the real binary: 5/5 (11.2 s).
- `make e2e E2E_PORT=8863` (console built and embedded, release binary at seed 7): **159 passed** (130 fixtures + 29 real), 5.2 min. A first run before the placeholder wait had 157 passed and 2 failed (the skeleton-row race of finding 158).
- `make contracts`: passes; `openapi.json` and `schema.d.ts` unchanged.
- `make docs-site`: 75 pages, 8,004 internal links checked, 0 broken, 0 missing anchors.
- Screenshots at 1440 and 1024, dark and light (case page, result, failed case, backtest form with methods, sweep, pair, Desk after Step through): `ARTHA-SIDDHI-workbench/reports/wp-46c/`, reviewed. Nothing is clipped. At 1024 the global bar wraps to two lines with the CASE badge (the bar wrapped at 1024 before), and the Desk's pattern column truncates its "unc." label as before.

## Measurements

- Initial load: entry script 130.93 kB + stylesheet 7.93 kB + `index.html` 0.62 kB = **139.48 kB gzip** against the 350 kB budget (was 137.7 kB at WP-40). The Lab chunk grew from 11.99 to 24.95 kB gzip (lazy).
- Real server: Step through of `fill.stop_gap` takes about 2 s; a 2-seed × 2-point sweep of 2 sessions on 20 symbols with burn-in 0 finishes in a few seconds.

## Not done

- The keyboard shortcuts (`g p`, …) do not apply the case filter; only the rail does.
- No screen shows `enable_only` (the methods form sends `set` and `sweep` only); `artha reproduce` has no console form.
- The DataTable text filter is bound to the URL like the case search was before it got local state; it may drop fast keystrokes too (not observed in the tests).

## Open questions

- Should `GET /backtests/sweeps/{id}` answer 409 while running, as docs/04 says (the console accepts both)?
- Should `/config/keys` return `meta.total` like every other list?
- Should the compare refusal's message avoid naming the CLI flag when the request came from the API?

## Who built it

Claude Opus 5.5, on `wp/wp-46c` from `phase-1` at 20b2630, worktree `ARTHA-SIDDHI-workbench/wt/wp-46c`. Not merged.
