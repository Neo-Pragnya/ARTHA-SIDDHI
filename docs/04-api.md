# 04 — API

REST for queries and commands, one WebSocket for pushes. The machine-readable contract is the OpenAPI document generated from the Rust types (`artha openapi --out web/openapi.json`; without `--out` it goes to standard output); the console's types are generated from it. This page is the design that document must match.

## 1. Conventions

| Topic | Rule |
|---|---|
| Base path | `/api/v1` |
| Format | JSON, UTF-8; wire rules from [03 §1](03-contracts.md) |
| Envelope | `{ "data": …, "meta": { "run_id": "run_…" \| null, "mode": "paper", "clock": "…" \| null, "as_of": "…", "synthetic": true, "next_cursor": null } }` |
| Errors | HTTP status and `{ "error": { "code": "not_found", "message": "…", "request_id": "…", "details": … } }` |
| Error codes | `bad_request` 400, `not_found` 404, `conflict` 409, `unprocessable` 422, `refused` 403 (environment or kill switch), `internal` 500 |
| Symbols in paths | ticker, upper case |
| Run scope | Every run-scoped path starts with `/runs/{run_id}`; `current` is an alias for the active paper run (404 when none) |
| Pagination | `?limit=` (default 50, maximum 500) and `?cursor=`; newest first unless stated |
| Commands | `POST`; applied at the next kernel step; response is `202` with `{ "accepted": true, "applies_after": "<clock>" }` |
| Malformed input | A body that does not parse is `422 unprocessable`; a bad query or path parameter is `400 bad_request`; both use the error envelope |
| Auth | None on localhost in Phase 1. The server binds to loopback only, unless `server.allow_remote = true` and `server.access_token` is set; then every request needs `Authorization: Bearer <token>` (or `?token=` on `/ws`) |

`meta.synthetic` is `true` for every Phase 1 response; the console shows it as the persistent `SYNTHETIC` badge.

## 2. System

| Method | Path | Returns |
|---|---|---|
| GET | `/health` | `{ "ok": true, "version": "…" }` |
| GET | `/meta` | Build version, feature schema, active run summary, universe size, calendar bounds |
| GET | `/metrics` | Step timings, queue depths, client count |
| GET | `/config/defaults` | Default `MarketConfig`, `Policy`, `StrategiesConfig`, `SiddhiConfig` |
| GET | `/openapi.json` | The contract |

## 3. Runs and the clock

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs?mode=&status=` | List runs |
| POST | `/runs` | Create a run. Body: `{ "mode": "paper", "seed": 7, "sessions": 5, "label": "…", "starting_cash": 100000, "market": {…}?, "policy": {…}?, "strategies": {…}?, "siddhi": {…}?, "screener": {…}? }` — omitted sections take defaults; `start_day` (`"YYYY-MM-DD"`, the first reported session) is optional; `burn_in_sessions` (default 5, 0 for a cold start) and `preset` (`"exercise"`; default the server's `--preset`) are optional ([11 §8](11-evaluation-and-backtest.md)). A paper run becomes the active run (409 if one is already running); its burn-in sessions are stepped while the run is created, before its first event. A `backtest` run is played headless to its end and stored. |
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
| GET | `/runs/{id}/symbols/{ticker}/indicators?tf=&set=vwap,ema,bands,atr,rsi,volume&from=&to=` | `{ "ts": […], "series": { "vwap": […], … } }` aligned to bars |
| GET | `/runs/{id}/symbols/{ticker}/features` | Current `FeatureSet` |
| GET | `/runs/{id}/symbols/{ticker}/catalysts` | `CatalystItem[]` |
| GET | `/runs/{id}/halts?active=` | `Halt[]` |

The no-look-ahead rule is enforced here: any request for data later than the run's clock returns only what was released.

## 5. Screener and inference

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/screener?eligible=&tag=&limit=` | Latest scan: `{ "as_of": "…", "candidates": ScreenerRow[] }` |
| GET | `/runs/{id}/screener/history?from=&to=` | Scan times, for scrubbing |
| GET | `/runs/{id}/regime` | Current `MarketRegime` |
| GET | `/runs/{id}/regime/history` | One per scan |
| GET | `/runs/{id}/symbols/{ticker}/inference` | Latest `InferenceResult` |
| GET | `/runs/{id}/symbols/{ticker}/inference/history?from=&to=` | Series, for the probability pane |

`ScreenerRow` is `ScreenerCandidate` flattened for the table, plus `ticker`, `last`, `change_pct`, `gap_pct`, `rvol`, `atr_pct`, `dollar_volume`, `spread_bps`, `top_pattern`, `top_pattern_p`, `has_plan`, `has_position`, `spark` (up to 40 closes).

## 6. Plans, allocation, risk

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/plans?status=&strategy=&bucket=&symbol=&shadow=exclude\|only\|include&cursor=` | `TradePlan[]`; `shadow` (default `exclude`) selects real plans, shadow plans (`shadow_reason` set, [08 §3.1](08-strategies-and-plans.md)) or both |
| GET | `/runs/{id}/plans/{plan_id}` | `{ plan, allocation, decision, orders, fills, trade }` — the whole trail for one plan |
| GET | `/runs/{id}/abstentions?strategy=&code=&cursor=` | `Abstention[]` |
| GET | `/runs/{id}/decisions?approved=&code=&cursor=` | `RiskDecision[]` |
| GET | `/runs/{id}/policy` | The run's `Policy` |
| POST | `/runs/{id}/kill-switch` | `{ "engage": true, "reason": "…" }` |
| GET | `/runs/{id}/strategies` | Registry: id, version, enabled, parameters, counts of plans/abstentions/trades |
| POST | `/runs/{id}/strategies/{strategy_id}` | `{ "enabled": false }` |

## 7. Portfolio, orders, fills

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/portfolio` | `PortfolioSnapshot` |
| GET | `/runs/{id}/portfolio/history?from=&to=&every=5m\|session` | Equity, cash, exposure and drawdown series |
| GET | `/runs/{id}/positions` | `Position[]` |
| POST | `/runs/{id}/positions/{ticker}/close` | Exit at market through the gate (`409` when there is no position) |
| GET | `/runs/{id}/ledger?kind=&cursor=` | `LedgerEntry[]` |
| GET | `/runs/{id}/orders?status=&symbol=&cursor=` | `Order[]` |
| GET | `/runs/{id}/orders/{order_id}` | `{ order, fills }` |
| POST | `/runs/{id}/orders` | Manual paper order: `{ "ticker": "ZABC", "side": "buy", "qty": 100, "kind": { "type": "limit", "px": 12.34 }, "stop_px": 11.90 }` → goes through the gate; the response carries the command acknowledgement, the decision arrives by event. A buy without `stop_px` is rejected by the gate (`invalid_stop`); `403` while the kill switch is engaged |
| POST | `/runs/{id}/orders/{order_id}/cancel` | Cancel a working order (`409` when it is not working) |
| GET | `/runs/{id}/fills?cursor=` | `Fill[]` |

## 8. Evaluation, truth, backtests

| Method | Path | Purpose |
|---|---|---|
| GET | `/runs/{id}/trades?strategy=&bucket=&exit_reason=&cursor=` | `Trade[]` |
| GET | `/runs/{id}/evaluation` | `EvalSummary` for the run so far |
| GET | `/runs/{id}/evaluation/groups?by=strategy\|bucket\|regime\|thesis\|exit_reason\|day` | `GroupStats[]` |
| GET | `/runs/{id}/evaluation/calibration` | `CalibrationReport` |
| GET | `/runs/{id}/truth/report` | `TruthReport`: inference scored against the hidden labels |
| GET | `/runs/{id}/truth/symbols/{ticker}?day=` | The hidden labels for one symbol-day, **only for days the clock has passed** (409 otherwise, unless `?reveal=true` in a paper run, which marks the run as `truth_revealed`) |
| POST | `/backtests` | `{ "seeds": [1,2,3] \| { "from": 1, "count": 20 }, "sessions": 20, "label": "…", "burn_in_sessions": 5?, "preset": "exercise"?, overrides… }` → `{ "report_id": "…" }`; runs on the worker pool |
| GET | `/backtests` | Reports with status and headline numbers |
| GET | `/backtests/{report_id}` | `BacktestReport` |
| DELETE | `/backtests/{report_id}` | Remove a report and its runs |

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

## 11. Deviations recorded by WP-31

The build differs from the first draft of this page in these points, now written above: the `symbol`,
`portfolio`, `regime` and `alerts` frame types and payloads, the snapshot-on-subscribe frames, `pong` and
`heartbeat` frames, `status` in the clock body, `start_day` and headless `backtest` runs in `POST /runs`,
`stop` giving `interrupted`, the malformed-input rule, the remote-bind token, and `artha openapi --out`.
The backtest `config_hash` is the run config hash computed with `seed = 0`, so every seed of a report
shares it. `truth_revealed` is held in memory for the active run and is not stored.
