# 11 — API specification

The contract between the Rust backend and the JavaScript frontend. REST for queries and commands, one WebSocket for pushes. The authoritative machine-readable version is the OpenAPI document the backend generates; this is the design it must match.

## 1. Conventions

| Topic | Rule |
|---|---|
| Base path | `/api/v1` |
| Format | JSON, UTF-8. Field names in `snake_case`. |
| Time | UTC ISO-8601 strings (`2026-11-24T15:42:00Z`). The UI converts to US Eastern. |
| Numbers | Volatilities and ratios as decimals (0.45 = 45%). Missing values are `null`, never 0. |
| Envelope | `{ "data": …, "meta": { "mode": "mock", "clock": "…", "delay_seconds": 0, "as_of": "…" } }` |
| Errors | HTTP status plus `{ "error": { "code": "not_found", "message": "…" } }` |
| Pagination | `?limit=` and `?cursor=`; responses carry `meta.next_cursor` |
| Auth | None when bound to localhost. On a server: session cookie; the webhook uses a shared secret. |

## 2. System

| Method | Path | Returns |
|---|---|---|
| GET | `/health` | Liveness |
| GET | `/meta` | Mode, clock, provider capabilities and freshness, funnel stage counts |
| GET | `/usage` | Provider calls against limits, estimated month-to-date cost |

## 3. Scanner and symbols

| Method | Path | Purpose |
|---|---|---|
| GET | `/scanner/pump?min_score=&phase=&venue=&min_confidence=&limit=` | Ranked pump-pattern candidates |
| GET | `/symbols?query=` | Symbol search |
| GET | `/symbols/{symbol}` | Profile, reference data, susceptibility, current phase and scores |
| GET | `/symbols/{symbol}/bars?tf=1m\|5m\|1d&from=&to=` | Adjusted bars |
| GET | `/symbols/{symbol}/indicators?tf=&set=vol,bands,volume&from=&to=` | Indicator series aligned to bars |
| GET | `/symbols/{symbol}/signals?kind=&from=&to=` | Signal history with evidence |
| GET | `/symbols/{symbol}/timeline?from=&to=` | News, filings, halts, phase changes merged by time |
| GET | `/symbols/{symbol}/short` | Short volume and short interest series |

**Scanner row**

```json
{
  "symbol": "ABCD", "name": "…", "venue": "NASDAQ", "price": 1.80, "change_pct": 0.621,
  "score": 77, "confidence": 0.84, "phase": "pump", "phase_since": "2026-11-24T14:35:00Z",
  "groups": { "susceptibility": 0.92, "anomaly": 0.77, "promotion": 0.73, "catalyst_gap": 1.0 },
  "rvol": 14.0, "return_z": 5.2, "float_shares": 6000000, "float_rotation": 2.2,
  "catalyst_band": "none", "dump_risk": 12, "spark": [0.71, 0.74, 0.92, 1.31, 1.80]
}
```

**Signal**

```json
{
  "id": "01JD…", "symbol": "ABCD", "ts": "2026-11-24T14:35:00Z",
  "kind": "phase_change", "phase": "pump", "score": 77, "confidence": 0.84, "detector_version": 3,
  "evidence": [
    { "group": "anomaly", "feature": "rvol_tod", "raw": 14.0, "norm": 1.0, "weight": 0.2, "missing": false },
    { "group": "susceptibility", "feature": "float", "raw": 6000000, "norm": 0.98, "as_of": "2026-08-14", "stale": true }
  ]
}
```

## 4. Options

| Method | Path | Purpose |
|---|---|---|
| GET | `/options/screener?iv_pct_min=&iv_pct_max=&vrp_min=&signal=&limit=` | Optionable symbols with volatility metrics |
| GET | `/options/{symbol}/summary` | Current metrics and active signals |
| GET | `/options/{symbol}/history?days=252` | Daily IV30/60/90, HV, skew, term slope |
| GET | `/options/{symbol}/expiries` | Listed expiries with ATM IV and expected move |
| GET | `/options/{symbol}/chain?expiry=` | Contracts with computed IV and Greeks |
| GET | `/options/{symbol}/surface` | Grid of IV by strike and expiry |
| GET | `/options/{symbol}/cone` | Realised-volatility cone percentiles by horizon |
| POST | `/options/{symbol}/structures` | Body: `{ "view": "neutral", "dte_min": 14, "dte_max": 60 }` → candidate structures with legs, payoff points, breakevens, max loss, spread cost |

**Summary**

```json
{
  "symbol": "XYZ", "spot": 48.20, "as_of": "…", "quote_quality": "indicative",
  "iv30": 0.62, "iv60": 0.58, "iv90": 0.55, "iv_rank": 81, "iv_percentile": 88, "history_days": 252,
  "hv20_yz": 0.44, "hv20_cc": 0.41, "vrp": 0.18, "term_slope": 1.13,
  "rr25": 0.06, "rr25_z": 0.4, "fly25": 0.03,
  "expected_move_30d": 8.57, "next_earnings": "2026-12-03", "earnings_implied_move_pct": 0.094,
  "signals": ["iv_rich", "term_inversion"]
}
```

## 5. News

| Method | Path | Purpose |
|---|---|---|
| GET | `/news?category=&source_kind=&min_credibility=&promo=&symbol=&cursor=` | Feed |
| GET | `/news/{id}` | Item with classification, scores, duplicates, linked symbols |
| GET | `/filings?symbol=&form=&flag=dilution` | Filings with platform flags |
| GET | `/halts?active=true` | Current and recent halts |

## 6. Alerts and watchlists

| Method | Path | Purpose |
|---|---|---|
| GET / POST | `/alerts/rules` | List / create rule (expression format in doc 07 §9) |
| PUT / DELETE | `/alerts/rules/{id}` | Update / delete |
| POST | `/alerts/rules/preview` | Body: a rule → how often it would have fired over stored signals |
| GET | `/alerts?status=&cursor=` | Fired alerts |
| POST | `/alerts/{id}/ack` | Acknowledge |
| GET / POST / DELETE | `/watchlists`, `/watchlists/{id}/symbols/{symbol}` | Watchlists (members are held at funnel stage 2) |

## 7. Explanations and inbound hooks

| Method | Path | Purpose |
|---|---|---|
| POST | `/explain/{signal_id}` | On-demand brief for a signal. Returns `{ "brief": "…", "inputs": [news ids, filing ids], "model": "…", "cached": false }`. Returns 409 if the labeler is disabled or the daily cap is reached. |
| POST | `/hooks/tradingview` | Receives a TradingView alert. Body must contain the shared secret. Accepted payload: `{ "secret": "…", "symbol": "NASDAQ:ABCD", "name": "…", "price": 1.80, "time": "…" }`. Creates an `external_alert` signal and promotes the symbol to funnel stage 2. Always returns 200 quickly; processing is asynchronous. |

## 8. Simulation (mock and replay modes only; 404 in live)

| Method | Path | Purpose |
|---|---|---|
| GET | `/sim/scenarios` | Available scenarios and recorded days |
| POST | `/sim/runs` | Body: `{ "scenario": "pump_classic", "seed": 7 }` or `{ "recording": "2026-11-20" }` → run id |
| GET | `/sim/runs/{id}` | Status, virtual time, progress |
| POST | `/sim/clock` | Body: `{ "action": "play" \| "pause" \| "step", "speed": 60 }` |
| GET | `/sim/runs/{id}/truth` | Ground-truth labels for a synthetic run |
| GET | `/sim/runs/{id}/evaluation` | Detected versus true phases, lead times |
| GET | `/backtests`, `/backtests/{id}` | Stored backtest reports |

## 9. WebSocket

One connection at `/ws`. Text frames, JSON.

**Client → server**

```json
{ "op": "subscribe",   "channels": ["scanner.pump", "alerts", "bars.1m:ABCD", "symbol:ABCD"] }
{ "op": "unsubscribe", "channels": ["bars.1m:ABCD"] }
{ "op": "ping" }
```

**Server → client**

```json
{ "ch": "scanner.pump", "type": "snapshot", "seq": 1041, "data": [ …scanner rows… ] }
{ "ch": "scanner.pump", "type": "delta",    "seq": 1042, "data": { "upsert": [ … ], "remove": ["WXYZ"] } }
{ "ch": "bars.1m:ABCD", "type": "bar",      "seq": 88,   "data": { "ts": "…", "o": 1.71, "h": 1.84, "l": 1.70, "c": 1.80, "v": 412000, "closed": true } }
{ "ch": "symbol:ABCD",  "type": "signal",   "seq": 12,   "data": { …signal… } }
{ "ch": "alerts",       "type": "alert",    "seq": 7,    "data": { …alert… } }
{ "type": "clock", "data": { "now": "…", "speed": 60, "paused": false } }
{ "type": "error", "data": { "code": "unknown_channel", "channel": "…" } }
```

| Channel | Content |
|---|---|
| `scanner.pump` | Snapshot on subscribe, then deltas, throttled to 4 per second |
| `bars.{tf}:{symbol}` | In-progress bar updates and closed bars |
| `indicators.{tf}:{symbol}` | Indicator values for each closed bar |
| `symbol:{symbol}` | Signals, phase changes, score updates, new timeline items for one symbol |
| `options.summary:{symbol}` | Metrics after each chain snapshot |
| `news` | New classified items |
| `alerts` | Fired alerts |
| `meta` | Feed freshness, mode changes, funnel counts |

**Delivery rules**

- Each channel has a monotonically increasing `seq`. On a gap, or after reconnecting, the client resubscribes and receives a fresh snapshot.
- In-progress bar updates are "latest wins": the server may skip intermediate states.
- Closed bars, signals and alerts are never skipped while a client is connected; a client too slow to keep up is disconnected and recovers by snapshot.
- Server sends a heartbeat every 15 seconds; the client reconnects with backoff after 30 seconds of silence.

## 10. Versioning

- Breaking changes go to `/api/v2`; additive fields do not bump the version.
- `detector_version` on every signal identifies the weights and thresholds that produced it, so stored signals remain interpretable after tuning.
