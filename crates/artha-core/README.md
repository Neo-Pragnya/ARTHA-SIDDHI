# artha-core

The shared contract of ARTHA SIDDHI ([docs/03](../../docs/03-contracts.md)): identifiers, time, money, market data, features, screener and inference results, plans, risk, orders, ledger, trades, events, runs, configuration, cost model, evaluation and truth types, the trading calendar and `CoreError`. No I/O, no wall clock.

## Public surface

See [CODEMAP.md](../../CODEMAP.md) for every item. Modules:

| Module | Holds |
|---|---|
| `ids`, `time`, `money` | `SymbolId`, `RunId`, sequence ids; `Ts`, `TradingDay`, `Session`, `Timeframe`, `BucketId`; `Money`, tick rules |
| `calendar` | `Calendar`, `Clock`, `UsEquityCalendar` (NYSE 2024–2027), `SessionBounds`, `et_instant` |
| `market`, `features` | `SymbolInfo`, `Universe`, `Bar` + `validate`, `Quote`, `Halt`, `CatalystItem`; `FeatureSet`, `FEATURE_SCHEMA` |
| `screener`, `inference` | `Evidence`, `ScreenerCandidate`; `MarketRegime`, `Prob`, `DayTypePosterior`, `VolForecast`, `OutcomeEstimate` |
| `plan`, `risk`, `order`, `ledger`, `trade` | `TradePlan`, `AllocationDecision`, `RiskDecision`, `OrderIntent`, `Fill`, `LedgerEntry`, `PortfolioSnapshot`, `Trade`, `PlanResolution` |
| `events`, `run` | `InputEvent` (+ `order_key`), `Command`, `OutputEvent`/`OutputBody`; `RunConfig` (+ `compute_hash`), `RunInfo` |
| `config`, `cost` | `MarketConfig` (with `drift_scale`), `MarketPreset` (`standard`, `hard`, `null`), `HARD_DRIFT_SCALE`, `market_label`, `Policy`/`BucketWindow`, `StrategiesConfig`, `SiddhiConfig`, `ArthaConfig`; `ExecConfig`, `impact`, `fill_fees`, `estimate_round_trip` |
| `eval`, `truth` | `EvalSummary`, `GroupStats`, `CalibrationReport`, `TruthReport`, `BacktestReport`; `Comparison`, `ComparedMetric`, `SeedValue` (`artha compare`, WP-46a); `SYNTHETIC_NOTICE`, `NULL_MARKET_NOTICE`, `EXERCISE_NOTICE`, `notice_for(exercise, null_market)`; `TruthSession` |
| `rng` | Addressed random streams: `stream_seed`, `stream_rng`, `hash_tag`, tag constants `rng::tag::*` |
| `num`, `prelude`, `samples` | `NaN` guards; one-line import; builders of every type (feature `samples`) |

Features: `openapi` (default) derives `utoipa::ToSchema`; `samples` exposes the builders to other crates' tests (`artha-core = { workspace = true, features = ["samples"] }` under `[dev-dependencies]`).

## Invariants

- WP-47 added `OutcomeEntryModel`, `OutcomeEstimate.p_entry` (omitted when `None`), `DayTypePosterior.type_drift_paths` (not serialised), `SiddhiConfig` keys `regime_label_vol_se`, `regime_prob_floor`, `outcome_entry_model` (version 2), the truth report's climatology and Brier fields (`#[serde(default)]`), and `run::DEFAULT_BURN_IN_SESSIONS = 20`.
- Frozen: changes only through [contract-changes.md](../../docs/plan/contract-changes.md).
- Wire: snake_case; data-carrying enums tagged `"type"`; `Ts` RFC 3339 UTC with milliseconds; `Money` as dollars (≤ 6 decimals); missing is `null`, never `NaN` (use `num::finite`).
- `Money` is integer micro-dollars; operators saturate, `checked_*` report overflow.
- `config/*.toml` equal the `Default` of their types (tested).
- `RunConfig::compute_hash` = SHA-256 of canonical JSON without `id`, `label`, `config_hash`, plus `MARKET_MODEL_VERSION`.
- Truth types never enter the kernel.
- `rng::stream_seed(seed, tag, a, b)` = SHA-256 of `seed u64 ‖ tag u32 ‖ a u64 ‖ b u64` (little-endian); tag values are never renumbered (golden digest in `artha-market/tests/golden.rs`).

## Test

`cargo test -p artha-core` — serde round trips of every type, wire shapes, `Money` properties, calendar (holidays, early close, DST), bucket windows, config files, cost model.
