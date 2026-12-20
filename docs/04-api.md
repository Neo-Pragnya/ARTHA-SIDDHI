# 04 — API

REST for queries and commands, one WebSocket for pushes. The machine-readable contract is the OpenAPI document generated from the Rust types (`artha openapi --out web/openapi.json`; without `--out` it goes to standard output); the console's types are generated from it. This page describes the API as built (WP-31, extended by WP-32 and WP-33); the document must match it, and `make contracts` fails when the committed copy differs from the generated one.

## 1. Conventions

| Topic | Rule |
|---|---|
| Base path | `/api/v1` |
| Format | JSON, UTF-8; wire rules from [03 §1](03-contracts.md) |
| Envelope | `{ "data": …, "meta": { "run_id": "run_…" \| null, "mode": "paper", "clock": "…" \| null, "as_of": "…", "synthetic": true, "next_cursor": null, "total": null } }` |
| Errors | HTTP status and `{ "error": { "code": "not_found", "message": "…", "request_id": "…", "details": … } }` |
| Error codes | `bad_request` 400, `not_found` 404, `conflict` 409, `unprocessable` 422, `refused` 403 (environment or kill switch), `internal` 500 |
| Symbols in paths | ticker, upper case |
| Symbols in bodies | the numeric `symbol` id of [03](03-contracts.md); plan, order, fill, trade and position items also carry `ticker` beside it (an order's id is `intent.symbol`) |
| Days in queries | `YYYY-MM-DD`; a `day=` filter selects the America/New_York calendar day `[00:00, next 00:00)` |
| Run scope | Every run-scoped path starts with `/runs/{run_id}`; `current` is an alias for the active paper run (404 when none) |
| Pagination | `?limit=` (default 50, maximum 500), `?offset=` (items to skip; counted after the cursor when both are given) and `?cursor=`; newest first unless stated. Every list endpoint sets `meta.total`: the size of the whole filtered list, ignoring cursor, offset and limit (`null` on other endpoints). `GET /backtests` counts queued, running and failed backtests in it (WP-46a) |
| Commands | `POST`; applied at the next kernel step; response is `202` with `{ "accepted": true, "applies_after": "<clock>" }` |
| Malformed input | A body that does not parse is `422 unprocessable`; a bad query or path parameter is `400 bad_request`; both use the error envelope |
| Auth | None on localhost in Phase 1. The server binds to loopback only, unless `server.allow_remote = true` and `server.access_token` is set; then every request needs `Authorization: Bearer <token>` (or `?token=` on `/ws`) |

`meta.synthetic` is `true` for every Phase 1 response; the console shows it as the persistent `SYNTHETIC` badge.

## 2. System

| Method | Path | Returns |
|---|---|---|
| GET | `/health` | `{ "ok": true, "version": "…" }` |
| GET | `/meta` | `version`, `feature_schema`, `market_model_version`, `active_run` (`run_id`, `status`, `mode`, `clock`, `sessions_done`, `sessions`, `truth_revealed`, or `null`), `universe_size`, `calendar` (`first_day`, `last_day`), `notice` (the synthetic-market sentence; then the null-market sentence when the active run, or without one the server's market, has `drift_scale = 0`; then a sentence for an exercise run) and `exercise` (the active run, or without one the server's preset, is an exercise run) |
| GET | `/metrics` | `step_ms_p50`, `step_ms_p99`, `steps`, `events`, `events_per_sec`, `queue_depth`, `store_lag_events`, `clients`, `clients_dropped`, `backtests_running`, and `stages`: one row per kernel stage in pipeline order (`stage`, `count`, `total_ms`, `p50_ms`, `p99_ms`) over everything the process has run, paper and backtest |
| GET | `/config/defaults` | The sections a new run starts from: `market`, `policy`, `strategies`, `siddhi`, `screener`, plus `burn_in_sessions` (20), `preset` (the server's `--preset`, or `null`) and `market_preset` (the server's `--market-preset`, or `null`; WP-44) |
| GET | `/config/keys` | `ConfigKey[]`: every key a `set` override may name, `{ "key": "policy.risk_per_trade", "value": 0.005 }`, with its value in the defaults (no preset applied); see §8a |
| GET | `/openapi.json` | The contract |

## 3. Runs and the clock

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs?mode=&status=` | `RunListItem[]`: each `RunInfo` with `net_pnl` (equity − starting equity) and `trades` (closed trades) from the run's latest session summary; both `null` before the first session close |
| POST | `/runs` | Create a run. Body: `{ "mode": "paper", "seed": 7, "sessions": 5, "label": "…", "starting_cash": 100000, "market": {…}?, "policy": {…}?, "strategies": {…}?, "siddhi": {…}?, "screener": {…}? }` — omitted sections take defaults; `start_day` (`"YYYY-MM-DD"`, the first reported session) is optional; `burn_in_sessions` (default 20, 0 for a cold start) `preset` (`"exercise"`; default the server's `--preset`) and `market_preset` (`"standard"`, `"hard"` or `"null"`; default the server's `--market-preset`; applied to `market` before its overrides) are optional ([11 §8](11-evaluation-and-backtest.md)). `market.drift_scale` outside 0–2 is refused with 422. A paper run becomes the active run (409 if one is already running); its burn-in sessions are stepped while the run is created, before its first event. A `backtest` run is played headless to its end and stored. |
| GET | `/runs/{run_id}` | `RunInfo`; `burn_in` carries the `BurnInSummary` once the first reported step has run (`null` before, and without burn-in) |
| DELETE | `/runs/{run_id}` | Delete a stored run that is not active |
| POST | `/runs/{run_id}/clock` | `{ "action": "play" \| "pause" \| "step" \| "stop", "speed": 60, "step": "minute" \| "scan" \| "bucket" \| "session" }` |
| GET | `/runs/{run_id}/clock` | `{ "now": "…", "speed": 60, "paused": false, "day": "…", "session": "regular", "bucket": "open", "minute_of_session": 42, "sessions_done": 1, "sessions": 5, "status": "running" }` |

Speed is virtual seconds per wall second: 1, 10, 60, 300, 600, or `0` meaning unpaced. Steps queue in order while paused; `play` and `pause` clear queued steps. Gaps over 30 virtual minutes (overnight and other closed periods) are skipped, not waited out. `stop` ends a paper run with status `interrupted`; a run that plays to its end is `completed` (or `halted` by an invariant failure). Clock commands on a run that is not live are `409`.

## 4. Market

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/symbols?query=&sector=` | `SymbolInfo[]` |
| GET | `/runs/{id}/symbols/{ticker}` | Profile, last price, day change, quality, current tags |
| GET | `/runs/{id}/symbols/{ticker}/bars?tf=1m\|5m\|15m\|1d&from=&to=&limit=` | `Bar[]`, oldest first, never beyond the run's clock |
| GET | `/runs/{id}/symbols/{ticker}/indicators?tf=&set=&from=&to=` | `{ "ts": […], "series": { "vwap": […], … } }`, one value per bar (`null` while warming up); `set=` lists groups, default all (table below) |
| GET | `/runs/{id}/symbols/{ticker}/features` | Current `FeatureSet` |
| GET | `/runs/{id}/symbols/{ticker}/catalysts` | `CatalystItem[]` |
| GET | `/runs/{id}/halts?active=` | `Halt[]` |

The no-look-ahead rule is enforced here: any request for data later than the run's clock returns only what was released.

| `set=` value | Series keys | Notes |
|---|---|---|
| `vwap` | `vwap` | Session VWAP; intraday timeframes only (absent for `1d`) |
| `ema` | `ema9`, `ema20` | EMA of close |
| `bands` | `bb_mid`, `bb_upper`, `bb_lower` | Bollinger(20, 2) |
| `atr` | `atr` | ATR(14) |
| `rsi` | `rsi` | RSI(14) |
| `volume` | `volume` | Bar volume |
| `rv_pace` | `rv_pace` | Today's realised variance of one-minute log returns so far ÷ the forecast variance for the same part of the session: `Σ r² / (σ_open² · U_m)` at minute `m` (the feature of [06 §4](06-features-and-screener.md)). For `1m` the value after each bar; for `5m`/`15m` the value after the bar's last minute; all `null` for `1d`, outside the regular session, in the first minute (`U_0 = 0`), and for stored runs (the day's forecast is recorded by the active run's driver at each open and is not stored) |

An unknown `set=` value is `400`.

## 5. Screener and inference

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/screener?eligible=&tag=&limit=` | Latest scan: `{ "as_of": "…", "candidates": ScreenerRow[] }` |
| GET | `/runs/{id}/screener/history?from=&to=` | Scan times, for scrubbing |
| GET | `/runs/{id}/regime` | Current `MarketRegime` |
| GET | `/runs/{id}/regime/history?from=&to=` | One per scan, oldest first |
| GET | `/runs/{id}/symbols/{ticker}/inference` | Latest `InferenceResult` |
| GET | `/runs/{id}/symbols/{ticker}/inference/history?from=&to=` | Series, for the probability pane |

`ScreenerRow` is `ScreenerCandidate` flattened for the table, plus `ticker`, `last`, `change_pct`, `gap_pct`, `rvol`, `atr_pct`, `dollar_volume`, `spread_bps`, `top_pattern`, `has_plan`, `has_position`, `spark` (up to 40 one-minute closes, oldest first). `top_pattern` is `{ "kind": PatternKind, "prob": Prob }` for the most probable day type of the symbol's latest inference — the whole `Prob` (`p`, `raw`, `lo`, `hi`, `status`, `n`) — or `null` without inference.

The regime's state probabilities are a filtered model posterior ([07 §2](07-siddhi-inference.md)), not calibrated frequencies: `MarketRegime` carries no calibration status, and the console labels them as a model posterior.

## 6. Plans, allocation, risk

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/plans?status=&strategy=&bucket=&symbol=&day=&shadow=exclude\|only\|include&cursor=` | `PlanItem[]`: `TradePlan` plus `ticker`, `qty` and `binding` of the plan's latest `AllocationDecision` (`null` when the plan was never sized — shadow plans and plans allocation did not reach). `shadow` (default `exclude`) selects real plans, shadow plans (`shadow_reason` set, statuses `shadow` and `superseded`, [08 §3.1](08-strategies-and-plans.md)) or both; `day` selects plans created that day |
| GET | `/runs/{id}/plans/{plan_id}` | `{ plan, allocation, decision, orders, fills, trade, resolution }` — the whole trail for one plan; `plan` is a `PlanItem`, `orders`, `fills` and `trade` carry `ticker`, `resolution` is the shadow `PlanResolution` once resolved |
| GET | `/runs/{id}/abstentions?strategy=&code=&day=&cursor=` | `Abstention[]`; `day` selects abstentions whose `as_of` falls on that day. An abstention that produced a shadow plan names it in `plan` |
| GET | `/runs/{id}/decisions?approved=&code=&cursor=` | `RiskDecision[]`; `code` selects decisions in which that check failed. A manual order's decision carries its `client_ref` |
| GET | `/runs/{id}/policy` | The run's `Policy` |
| POST | `/runs/{id}/kill-switch` | `{ "engage": true, "reason": "…" }` |
| GET | `/runs/{id}/strategies` | Registry: id, version, enabled, parameters, counts of plans/abstentions/trades |
| POST | `/runs/{id}/strategies/{strategy_id}` | `{ "enabled": false }` |

**Loss checks.** `DailyLossLimit` and `DrawdownLimit` state a loss as a positive fraction against a positive limit, and pass when `value ≤ limit`: the day's loss of start-of-day equity (`−day_pnl / equity_at_open`, negative on an up day; limit `max_daily_loss`) and the drawdown from peak equity (limit `max_drawdown`) — [09 §5](09-portfolio-and-risk.md).

## 7. Portfolio, orders, fills

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/portfolio` | `PortfolioSnapshot`; `pending_settlements` lists unsettled sale proceeds as `{ settle_day, amount }`, one entry per day, ascending, summing to `cash.unsettled` |
| GET | `/runs/{id}/portfolio/history?from=&to=&every=5m\|session\|day` | `PortfolioPoint[]` (`ts`, `equity`, `cash` = settled + unsettled, `gross_exposure`, `drawdown`), oldest first. `5m` (default): the first snapshot of each five-minute bucket plus each session close; `session` and `day`: one point per session close (the daily equity series) |
| GET | `/runs/{id}/positions` | `PositionItem[]`: `Position` plus `ticker` |
| POST | `/runs/{id}/positions/{ticker}/close` | Exit at market through the gate (`409` when there is no position) |
| GET | `/runs/{id}/ledger?kind=&cursor=` | `LedgerEntry[]` |
| GET | `/runs/{id}/orders?status=&symbol=&cursor=` | `OrderItem[]`: `Order` plus `ticker` |
| GET | `/runs/{id}/orders/{order_id}` | `{ order, fills }`, both with `ticker` |
| POST | `/runs/{id}/orders` | Manual paper order: `{ "ticker": "ZABC", "side": "buy", "qty": 100, "kind": { "type": "limit", "px": 12.34 }, "stop_px": 11.90 }` → goes through the gate at the next step. `202` with `{ "accepted": true, "applies_after": "<clock>", "client_ref": "mo-1" }`; the `RiskDecision` the order produces carries the same `client_ref`, and so do its orders (`intent.client_ref`: the entry and its protective stop, or the exit of a sell that reduces a position). A manual order makes no plan. A buy without `stop_px` is rejected by the gate (`invalid_stop`); `403` while the kill switch is engaged; a refused command (unknown symbol, burn-in, no reservation price) arrives as a `data_fault` alert with code `command_refused` |
| POST | `/runs/{id}/orders/{order_id}/cancel` | Cancel a working order (`409` when it is not working) |
| GET | `/runs/{id}/fills?symbol=&cursor=` | `FillItem[]`: `Fill` plus `ticker`; every fill price is on the tick |

`client_ref` is generated by the server (`mo-<n>`, counting from 1 within the run); it is the way to match an order form's acknowledgement to the decision and orders that follow on the `decisions` and `orders` channels.

## 8. Evaluation, truth, backtests

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/trades?strategy=&bucket=&exit_reason=&symbol=&cursor=` | `TradeItem[]`: `Trade` plus `ticker` |
| GET | `/runs/{id}/evaluation` | `EvalSummary` for the run so far |
| GET | `/runs/{id}/evaluation/groups?by=strategy\|bucket\|regime\|thesis\|exit_reason\|day` | `GroupStats[]` |
| GET | `/runs/{id}/evaluation/calibration` | `CalibrationReport` |
| GET | `/runs/{id}/truth/report` | `TruthReport`: inference scored against the hidden labels |
| GET | `/runs/{id}/truth/symbols/{ticker}?day=` | The hidden labels for one symbol-day, **only for days the clock has passed** (409 otherwise, unless `?reveal=true` in a paper run, which marks the run as `truth_revealed`; the mark is stored and survives a restart) |
| POST | `/backtests` | `{ "seeds": [1,2,3] \| { "from": 1, "count": 20 }, "sessions": 20, "label": "…", "starting_cash": …?, "start_day": …?, "burn_in_sessions": 20?, "preset": "exercise"?, "market_preset": "standard" \| "hard" \| "null"?, "market"/"policy"/"strategies"/"siddhi"/"screener": {…}?, "keep_events": false?, "set": { "<key>": value }?, "enable_only": ["orb_long", …]?, "sweep": { "<key>": [v1, v2, …] }? }` → `202` with `{ "report_id": "…", "report_ids": ["…"], "sweep_id": "sw_…" \| null }`; 1 to 1,000 seeds (points × seeds for a sweep); runs on the worker pool. `keep_events` stores every event of each seed's run (as `artha backtest --keep-events`), so its plans, decisions and orders can be listed. `set`, `enable_only` and `sweep` are §8a |
| GET | `/backtests` | `BacktestListItem[]`: `report_id`, `label`, `status` (`queued`, `running`, `completed`, `failed`), `seeds_total`, `seeds_done`, `seeds` (same as `seeds_total`), `net_median`, `expectancy_r`, `error`; queued and running ones first on the first page |
| GET | `/backtests/{report_id}` | `BacktestReport` (`409` with `{ seeds, seeds_done }` in `details` while it runs). `equity_band` holds one point per reported session, `{ day_index, p05, p50, p95 }`: session-close equity ÷ starting cash across the seeds that have that session (`day_index` 0 = the first session) |
| DELETE | `/backtests/{report_id}` | Remove a report and its runs |
| GET | `/backtests/compare?a=&b=&unpaired=` | `Comparison` of report `b` against report `a` (§8a); `422` when they cannot be paired and `unpaired` is not `true` |
| GET | `/backtests/sweeps/{sweep_id}` | `SweepSummary` once every point is done (`404` before): `sweep_id`, `label`, `keys`, `points[]` with `report_id`, `set[]` (`{ key, value }`), `config_hash`, `trades`, `net_median`, `expectancy_r`, `sharpe`, `trials`, `dsr`, and `notice` |

### 8a. Backtest methods and the case library (WP-46a)

**Overrides by key.** A `set` key is a dotted path into the run configuration as it serialises: a section (`market`, `policy`, `strategies`, `siddhi`, `screener`) and field names (`policy.risk_per_trade`, `market.universe_size`, `policy.exec.commission_per_share`), or a top-level field (`sessions`, `start_day`, `burn_in_sessions`, `starting_cash`). In an array a segment picks the element whose `id` equals it, or the element at that index; `strategies.<id>.<field>` reaches a playbook's entry, and a field the entry lacks is one of its `params` (`strategies.orb_long.enabled`, `strategies.orb_long.target_r`). Sets apply after the presets and the section overrides, so a set wins. A key that names nothing is `422` with the nearest keys in the message and in `details.near`; `seed`, `id`, `mode`, `env`, `config_hash` and `label` cannot be set. `enable_only` enables exactly the named playbooks.

**Sweeps.** `sweep` runs the grid of every combination (keys in sorted order, the first varying slowest; at most 64 points), one report per point, as one job. Every distinct configuration of the grid is a trial against every point's deflated Sharpe, on top of the earlier stored reports under the same label: a point's `trials` is the number of distinct configurations in the grid plus the earlier distinct configurations of the label. A configuration whose pooled Sharpe is undefined counts in `trials` but adds nothing to the Sharpe variance of the deflated Sharpe.

**Comparison.** `Comparison` is `{ report_a, report_b, paired, resamples, metrics[], notice }`; each metric (`net_return`, `expectancy_r`, `max_drawdown`, `trades`) has `per_seed[]` (`{ seed, a, b, diff }`, `diff = b − a`, paired only), `mean_diff`, the 90 % bootstrap interval `lo`, `hi` (2,000 resamples over seeds, fixed seed; `null` with fewer than two seeds) and `n`. Paired comparison is refused unless both reports ran the same seeds, sessions, first day, burn-in and market section.

**Cases.**

| Method | Path | Returns |
|---|---|---|
| GET | `/cases?group=&limit=&offset=` | `CaseListItem[]` sorted by id: `id`, `title`, `group`, `shows`, `level` (`run` \| `unit`), `covers[]`, `has_control`, `last_passed` (the last run through this server process, or `null`) |
| GET | `/cases/{case_id}` | `CaseDetail`: `id`, `group`, `file` (the TOML text), `case` (the parsed `CaseFile`), `expectations[]`, `stored_hashes` (`main`, `control`, `unit`), `last` (`CaseResult` or `null`) |
| POST | `/cases/{case_id}/run` | Body optional, `{ "paused": false }`. Runs the case and checks it (`CaseResult`: `passed`, `expectations[]` with `kind`, `run`, `note`, `passed`, `matched`, `count`, `expected`, `observed`; `hashes`, `stored_hashes`, `hash_ok`, `elapsed_ms`, `error`, `worked`), and stores its main run and control run as paper runs at speed 0 with every event kept, labelled `case: <id>` → `201` with `{ "case_id", "run_id", "control_run_id", "paused": false, "result" }`. With `"paused": true` the main run becomes the active paper run, created and not yet stepped, with the case's commands scheduled; step it with `POST /runs/current/clock` (`409` while another paper run is live; `422` for a unit case) |

The server reads the case library from `artha --cases <dir>` (default `cases`, relative to where it was started).

## 9. WebSocket

One connection at `/ws`. Text frames, JSON. All channels are scoped to the active paper run.

**Client → server**

```json
{ "op": "subscribe",   "channels": ["clock", "portfolio", "screener", "bars.1m:ZABC", "symbol:ZABC", "plans", "orders"] }
{ "op": "unsubscribe", "channels": ["bars.1m:ZABC"] }
{ "op": "ping" }
```

**Server → client**

```json
{ "ch": "clock",        "type": "state",    "seq": 9120, "data": { "now": "…", "speed": 60, "paused": false, "bucket": "open", "minute_of_session": 42, … } }
{ "ch": "screener",     "type": "snapshot", "seq": 311,  "data": { "as_of": "…", "candidates": [ … ] } }
{ "ch": "quotes",       "type": "delta",    "seq": 5512, "data": { "t": "…", "rows": [ ["ZABC", 12.34, 0.021, 1.8], … ] } }
{ "ch": "bars.1m:ZABC", "type": "bar",      "seq": 88,   "data": { "ts": "…", "o": 12.1, "h": 12.4, "l": 12.0, "c": 12.34, "v": 41200, "vwap": 12.22, "n": 310, "session": "regular" } }
{ "ch": "plans",        "type": "changed",  "seq": 42,   "data": { "ids": [17, 18] } }
{ "ch": "symbol:ZABC",  "type": "state",    "seq": 7,    "data": { "features": { … }, "inference": { … } } }
{ "ch": "portfolio",    "type": "snapshot", "seq": 64,   "data": { …PortfolioSnapshot } }
{ "ch": "regime",       "type": "state",    "seq": 12,   "data": { …MarketRegime } }
{ "ch": "alerts",       "type": "alert",    "seq": 3,    "data": { "kind": "kill_switch" | "data_fault" | "run_status", "message": "…", "at": "…", "kill": …, "status": … } }
{ "type": "error", "data": { "code": "unknown_channel", "channel": "…" } }
{ "type": "pong" }
{ "type": "heartbeat", "data": { "t": "…" } }
```

The `clock` data is the whole `GET /clock` body. On subscribe each channel answers with its current state under the channel's current `seq` (no increment): `clock`, `regime`, `symbol:*` as `state`; `portfolio` and `screener` as `snapshot`; `quotes` as `delta` with every row; `bars.*` as `{ "type": "snapshot", "data": { "bars": [ …last 30 completed bars ] } }`; ids channels as `{ "type": "snapshot", "data": { "ids": [] } }` (the client refetches); `alerts` as `{ "type": "snapshot", "data": { "status": …, "kill": … } }`.

| Channel | Kind | Content |
|---|---|---|
| `clock` | data | Clock state on every step, throttled to 10 per second |
| `portfolio` | data | `PortfolioSnapshot`, throttled to 4 per second, always sent at a fill |
| `quotes` | data | Compact rows `[ticker, last, change_pct, rvol]` for every symbol that changed, once per step, throttled to 4 per second |
| `screener` | data | Full snapshot on each scan |
| `regime` | data | `MarketRegime` on each update |
| `bars.{tf}:{ticker}` | data | Each completed bar |
| `symbol:{ticker}` | data | `FeatureSet` and latest `InferenceResult` for one symbol, on each step it changes, throttled to 2 per second |
| `plans` | ids | Plan identifiers whose state changed |
| `orders` | ids | Order identifiers whose state changed; includes fills |
| `decisions` | ids | New risk decisions |
| `trades` | ids | Closed trades |
| `alerts` | data | Kill switch changes, data faults, run status changes |

**Two kinds of channel.** *Data* channels carry values straight into the console's live store. *Ids* channels carry only identifiers; the console invalidates the matching queries and fetches through REST. High-rate market data is pushed; records with an audit trail are always read from the store of record.

**Delivery rules**

- Each channel has its own `seq`, increased by one per broadcast frame; a snapshot sent on subscribe repeats the current number. On a gap (a number more than one above the last) or after reconnecting, the client resubscribes and receives a fresh state or snapshot for data channels and refetches for ids channels.
- Throttled channels are "latest wins"; completed bars, ids and alerts are never skipped for a connected client. A client that cannot keep up is disconnected.
- Heartbeat every 15 s; the client reconnects with backoff after 30 s of silence.
- Each client has a bounded queue (1024 frames by default); a client whose queue is full is disconnected (counted in `/metrics` as `clients_dropped`) and must reconnect and resubscribe.
- At unpaced speed the hub sends at most the throttled rates; the console is not meant to watch every step of a backtest.

## 10. Versioning

Breaking changes go to `/api/v2`. Additive fields do not bump the version. `artha openapi --check` fails the build when the committed `web/openapi.json` differs from the generated one.

## 11. Starting runs (WP-32)

- **Default paper run**: `POST /runs` with `{ "mode": "paper", "seed": 7, "sessions": 3, "market": { "universe_size": 50 } }`; then `POST /runs/current/clock` with `{ "action": "play", "speed": 0 }` (unpaced) or a step. Twenty burn-in sessions are stepped during the `POST` (the response comes after them); `GET /runs/{id}` shows their `burn_in` summary (`sessions`, `plans`, `entered`, `resolved`, `by_strategy[]` with `strategy`, `entered`, `target`, `stop`, `timeout`) once the first reported step has run. Burn-in is never stored and never streamed: the first event of the run is its first reported session; a manual order during burn-in is refused.
- **Exercise run**: add `"preset": "exercise"` (or start the server with `artha serve --preset exercise`): edge floor −1 R, Kelly off, fixed risk of 0.25 % per trade, so orders, fills, the ledger and settlement are exercised whatever calibration concludes. Its results say they are not about a strategy (`notice`, `exercise` in `/meta`).
- **Shadow plans**: `GET …/plans?shadow=only` (or `include`); a shadow plan has `status` `shadow` (or `superseded`) and `shadow_reason` (the `AbstainCode` that kept it from being a real plan). Shadow plans are never sized, so their `qty` and `binding` are `null`.
- **Cold start**: `"burn_in_sessions": 0`.
- **Null market** (WP-44): add `"market_preset": "null"` (or start the server with `artha serve --market-preset null`): `market.drift_scale = 0`, no directional term in the generator ([05 §4.1](05-mock-market.md)). The label gets the prefix `null market: `, `notice` (of `/meta` and of a backtest report) carries the null-market sentence, and the console shows `NULL`. Any edge found here is a defect. `"hard"` sets 0.35, `"standard"` 1.

## 12. Changes after the first draft

WP-31 built the API with these differences from the first draft of this page, all written above: the `symbol`, `portfolio`, `regime` and `alerts` frame types and payloads, the snapshot-on-subscribe frames, `pong` and `heartbeat` frames, `status` in the clock body, `start_day` and headless `backtest` runs in `POST /runs`, `stop` giving `interrupted`, the malformed-input rule, the remote-bind token, and `artha openapi --out`. The backtest `config_hash` is the run config hash computed with `seed = 0`, so every seed of a report shares it. (`truth_revealed` was then held in memory only; WP-42 stores it.)

WP-32 added `burn_in_sessions` and `preset` to `POST /runs` and `POST /backtests`, `RunInfo.burn_in`, the `shadow` filter of `GET …/plans`, and the shadow plan and burn-in fields of the core types ([contract-changes.md](plan/contract-changes.md)).

WP-33 added the console's needs: `ticker` on plan, order, fill, trade and position items; `qty` and `binding` on plan items; `day=` on plans and abstentions; `symbol=` on fills and trades; `top_pattern` as `{ kind, prob }` (replacing `top_pattern` + `top_pattern_p`); `rv_pace` in `/indicators` and the table of `set=` keys; the manual-order `client_ref`; `pending_settlements` in `PortfolioSnapshot`; `net_pnl` and `trades` on run list items; `seeds_total` on backtest list items; `equity_band` in `BacktestReport`; `every=day`; the sign of the loss checks; `burn_in_sessions` and `preset` in `/config/defaults` and `exercise` in `/meta`. The WebSocket channels are unchanged; the `portfolio` channel carries `pending_settlements` with the rest of the snapshot.

WP-42 (acceptance) added `truth_revealed` to `RunInfo`, stored with the run (store migration 3) and set the first time a run's truth is revealed; `stages` to `/metrics`; and made a backtest report's across-seed `expectancy_r` and `sharpe` `null` when no seed has a value (they were a spread of zeros) ([contract-changes.md](plan/contract-changes.md)).

WP-44 added `market_preset` to `POST /runs`, `POST /backtests` and `/config/defaults`, `drift_scale` to the market section, the null-market sentence of `notice`, and `offset_delta` and `offset_weight` on each strategy row of a calibration report ([contract-changes.md](plan/contract-changes.md)).

WP-46a added `offset` to every list query and `meta.total`; `keep_events`, `set`, `enable_only` and `sweep` to `POST /backtests` and `report_ids` and `sweep_id` to its response; `GET /backtests/compare`, `GET /backtests/sweeps/{sweep_id}`, `GET /config/keys`; the case routes; and the market scripts of [05 §9](05-mock-market.md) in `MarketConfig.scripts` ([contract-changes.md](plan/contract-changes.md)).
