# ARTHA SIDDHI console (web/)

The browser console for the paper-trading engine. Specification: `docs/12-web-console.md`.
Phase 1 runs on a synthetic market. Every screen shows the footer "Synthetic market · research only · not financial advice".

## Structure

```
src/main.tsx          router (createBrowserRouter, every screen lazy-loaded), query client, live binding
src/tokens/           tokens.css (all --as- variables, dark + light) and tokens.json (same values, for tests)
src/index.css         Tailwind 4 theme mapped to the tokens; .as-btn, .as-input, .as-table
src/lib/types.ts      wire types: the ONLY place app code imports engine types from (aliases of schema.d.ts)
src/lib/schema.d.ts   generated from the engine's openapi.json by `npm run contracts`; do not edit
src/lib/adapt/        small functions that bridge the engine's answers to the screens; each says what it waits for
src/lib/api.ts        typed REST client, ApiError, query client, refreshAfterChange
src/lib/active-run.ts answers /runs/current reads locally while no run is active (no 404 noise; docs/12 §5a)
src/lib/paged.ts      usePagedList: offset paging of 500-row pages with meta.total, and `pagingOf` for DataTable
src/lib/live*.ts      WebSocket client: live store, sequence/heartbeat/backoff, query invalidation
src/lib/format.ts     every number, price, percentage and probability on screen goes through here
src/lib/time.ts       New York time display and chart time
src/lib/keys.ts       query keys (runScope / globalKeys)
src/lib/queries.ts    run resources several screens read (policy, positions, trades, symbol index): one cache entry each
src/lib/plan.ts       plan facts shown on several screens (entry price E) and `parseId` for ids in the query string
src/ui/kit.tsx        Button, Card, Badge, StateBadge, Missing, Field, Dialog, Tabs, ErrorBox, Empty, ...
src/ui/table/         DataTable (sort, filter, keyboard, frozen live order) and its pure model
src/ui/charts/        PriceChart, EquityChart (Lightweight Charts 5), SVG ProbBar/Histogram/Reliability/...
src/ui/evidence/      EvidenceList, CheckList, ProbCell, PlanTrail
src/ui/inspector.tsx  InspectorPane (docked from 1280 px, drawer below), InspectorSection, Facts, InspectorToggle
src/ui/filters.tsx    FilterBar and UrlSelect: query-string filters
src/ui/BucketMark.tsx a bucket as its letter mark on its hue plus the name
src/ui/shell/         Layout, GlobalBar, Rail, CommandMenu, shortcuts, screens list; caseScope.ts (the CASE mark)
src/pages/<screen>/   one folder per route; index.tsx default-exports the page
src/pages/lab/examples/  the case library (list, case page, Run, Step through);  lab/methods/  overrides, sweeps, pairs
fixtures/             deterministic fixture engine used by `dev:fixtures` and tests (cases.ts: ten cases, one fails
                      on purpose; methods.ts: config keys, sweeps, paired comparison)
test/                 Vitest (node) for pure modules;  e2e/  Playwright (fixtures);  e2e/real/  against the binary
```

## Commands

| Command                | What it does                                                                                                   |
| ---------------------- | -------------------------------------------------------------------------------------------------------------- |
| `npm run dev`          | Vite on http://127.0.0.1:5173, proxies `/api` and `/ws` to the engine on 127.0.0.1:8787                        |
| `npm run dev:fixtures` | Same, with the fixture engine inside Vite (no Rust needed)                                                     |
| `npm run check`        | Biome, `tsc --noEmit`, Vitest                                                                                  |
| `npm run build`        | type check and production build into `dist/`                                                                   |
| `npm run e2e`          | Playwright against `dev:fixtures` (first time: `npx playwright install chromium`); `AS_E2E_PORT` sets the port |
| `npm run e2e:real`     | Playwright against the release binary (`$ARTHA_BIN` or `$CARGO_TARGET_DIR/release/artha`) on free ports        |
| `npm run contracts`    | regenerate `src/lib/schema.d.ts` from the engine's `openapi.json`                                              |

Open `/dev/kit` for the component gallery; `?state=empty|loading|error|long` shows other table states.
Add `?fixture=empty|norun|error|slow` to any page in fixture mode to see the other server answers.

## Rules for screen packages

1. Replace `src/pages/<screen>/index.tsx` (default export). Do not edit `main.tsx`, `lib/types.ts` or
   `package.json` without the integrator; ask for type changes instead.
2. Import wire types only from `lib/types.ts`. Format every value with `lib/format.ts`; show `Missing` for absent data.
3. Colours, spacing and sizes come from tokens (Tailwind classes such as `bg-surface`, `text-muted`, `h-row`).
   No hex, rgb or arbitrary pixel classes in `src/` — a test fails on them.
4. REST through `api.GET/POST` + TanStack Query with keys from `runScope(run, resource, ...)`.
   After a command, call `refreshAfterChange`. Live data through `useChannels([...])` and `useLive(key, selector)`;
   live store keys: `clock`, `portfolio`, `screener`, `regime`, `alerts`, `quotes`, `quote:TICKER`,
   `bars.1m:TICKER`, `symbol:TICKER`, `live:status`. `plans/orders/decisions/trades` channels invalidate queries.
5. Tables use `DataTable`; selection and sort live in the URL. A server list uses `usePagedList` and passes
   `paging={pagingOf(list)}`, so the footer counts against `meta.total` and offers Load more. Charts use the components in `ui/charts`.
6. Every page handles loading, empty, error and read-only states and passes axe in both themes.

## Adding a fixture

- REST: add the path to `ROUTE_PATTERNS` and a case in `route()` in `fixtures/routes.ts` (Lab, case and methods routes
  are in `fixtures/lab.ts`; answer lists with `page(items, query)` so `offset` and `meta.total` work); build the body with
  helpers from `fixtures/builders.ts` (typed against `lib/types.ts`), drawing state from `FixtureSession`.
- Live: emit frames from `fixtures/hub.ts` (per-channel sequence numbers are added for you).
- New behaviour of the scripted day belongs in `fixtures/session.ts`, `market.ts` or `trading.ts`; keep it seeded.
- Add a test in `test/fixtures.test.ts` or `test/fixture-server.test.ts`. `POST /api/v1/__fixture/reset` restarts the session.
