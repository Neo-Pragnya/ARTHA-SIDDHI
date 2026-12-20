# Configuration

All default settings live in TOML files in the repository's `config/` folder. This page says what each file is for and what its main settings do. The values quoted are the defaults in the files; the specification pages linked from each section have the exact rules.

> [!NOTE]
> Every threshold here is a starting value for research on a synthetic market. None is a recommendation, and none says anything about how to trade a real market.

## How configuration is resolved

| File | Holds | Part of a run's configuration hash |
|---|---|---|
| [`artha.toml`](#arthatoml-the-server-process) | the server process: bind address, data folder, logging | no |
| [`market.toml`](#markettoml-the-synthetic-market) | the synthetic market | yes |
| [`screener.toml`](#screenertoml-eligibility-and-ranking) | eligibility thresholds, score weights, tags, list sizes | yes |
| [`siddhi.toml`](#siddhitoml-models-and-calibration) | model parameters and calibration | yes |
| [`strategies.toml`](#strategiestoml-playbooks) | which playbooks run and their parameters | yes |
| [`policy.toml`](#policytoml-risk-capital-and-costs) | risk limits, buckets, sizing, execution costs | yes |

- **Environment overrides.** Any key can be overridden with an environment variable named `ARTHA__SECTION__KEY`, for example `ARTHA__SERVER__BIND=127.0.0.1:9000` ([02 §9](../02-architecture.md#9-configuration)).
- **Per run.** A new run takes the defaults; the console's *New paper run* form, and the body of `POST /api/v1/runs` or `POST /api/v1/backtests` can override sections or single values for that run only. The `artha backtest` command has flags for the seed, session, universe, start-day, burn-in, preset and market-preset values, and `--set key=value` (repeatable) for any other key of the run configuration, for example `--set policy.risk_per_trade=0.0025` (`GET /api/v1/config/keys` lists every settable key with its default; a misspelt key is refused with the nearest names). `POST /api/v1/backtests` takes the same as `"set": {…}`. A whole changed file can still be passed as a copy of `config/` with `--config <dir>`, or one value through an `ARTHA__SECTION__KEY` variable.
- **The configuration hash.** The full resolved configuration is stored with each run and hashed into `config_hash`. Changing any value gives a new hash, and results from different hashes are never merged silently. The console shows the hash in Lab and Settings.
- **Versions.** Each file has a `version` key. It is reported with every output (for example `policy_version`, `model_version`) so a result can be traced to the settings that made it.

## `artha.toml`: the server process

| Key | Default | Meaning |
|---|---|---|
| `data_dir` | `"data"` | where the database, run artefacts and logs are written |
| `server.bind` | `"127.0.0.1:8787"` | the address the server listens on |
| `server.allow_remote` | `false` | the server refuses a non-loopback address unless this is `true` **and** `access_token` is set |
| `server.access_token` | `""` | required for remote access |
| `log.level` | `"info"` | log level |
| `log.json_file` | `true` | write structured JSON logs under `data/logs/` |

## `market.toml`: the synthetic market

Detail: [05 §12](../05-mock-market.md#12-configuration-in-artha-core).

| Key | Default | Meaning |
|---|---|---|
| `universe_size` | 200 | number of synthetic symbols |
| `warmup_days` | 80 | daily history generated before the first session, so features and models start warm |
| `regime_history_days` | 500 | benchmark history available to the regime model |
| `intraday_history_days` | 22 | minute-level history generated before the first session (streamed through the models one session at a time, so it does not stay in memory) |
| `premarket` | `true` | generate pre-market bars from 07:00 ET |
| `regime_speed` | 1.0 | scales how quickly the market regime changes |
| `catalyst_rate` | 0.015 | rate of news-like catalyst items |
| `halts` | `true` | generate trading halts |
| `scripts` | `[]` | scripted scenarios, for example `{ type = "regime_tour" }` or `{ type = "pump_classic", symbol = 7 }` |
| `drift_scale` | 1.0 | multiplier on every directional term of the generator (day-type drift, factor and episode drift, the Range pull, catalyst and blow-off gaps), 0–2; 0 is the null market, on which nothing should find an edge ([05 §4.1](../05-mock-market.md)) |

Optional keys left unset by default: `initial_regime` (`bull`, `chop`, `bear` or `stress`) and `future_splice`, which replaces the market from a given day and minute with a different seed (used to test that nothing looks ahead). The generator's internal tables are constants, not configuration; changing one changes the market model version, which is part of the hash.

## `screener.toml`: eligibility and ranking

Detail: [06 §6](../06-features-and-screener.md#6-screener).

| Key | Default | Meaning |
|---|---|---|
| `min_price`, `max_price` | 5.0, 1000.0 | price range in dollars |
| `min_dollar_adv` | 5,000,000 | minimum 20-day average dollar volume |
| `min_atr_pct`, `max_atr_pct` | 0.012, 0.15 | allowed average true range as a fraction of price |
| `max_spread_bps` | 25 | widest allowed bid-ask spread, in basis points |
| `pump_block`, `pump_tag` | 60, 40 | pump-pattern risk score (0–100) at which a symbol is blocked, or only tagged |
| `max_candidates` | 20 | candidates kept per scan (symbols with a position or working order are always kept as well) |
| `max_rejected` | 30 | rejected symbols listed per scan |
| `[weights]` | activity 0.25, movement 0.2, range 0.15, liquidity 0.15, gap 0.1, structure 0.1, catalyst 0.05 | weights of the score components |

The remaining keys set the levels for tags such as gap, high relative volume, trend day and near high.

## `siddhi.toml`: models and calibration

Detail: [07 §9](../07-siddhi-inference.md#9-configuration-in-artha-core). `version` is reported as `model_version`.

| Key | Default | Meaning |
|---|---|---|
| `ewma_lambda` | 0.94 | decay of the exponentially weighted volatility estimate |
| `har_weight`, `har_refit_every` | 0.7, 5 | weight of the HAR volatility model in the blend, and how often (sessions) it is refitted |
| `regime_refit_every`, `regime_window` | 5, 750 | the regime model is refitted every 5 sessions on up to 750 sessions of history |
| `regime_stress_vol`, `regime_drift_band` | 0.30, 0.08 | annualised volatility and drift levels used to name regime states Stress, Bear, Bull or Chop |
| `regime_label_vol_se`, `regime_prob_floor` | 0.10, 0.04 | soft labels (WP-47): the standard error, in log units, of a state's volatility when it is named, and the share of the uniform distribution mixed into the regime probabilities, so no regime is stated below 0.01 |
| `day_temperature`, `day_prior_sessions` | 1.5, 60 | the default temperature that flattens the day-type posterior until it is fitted, and the number of past sessions whose labels form its prior |
| `outcome_method`, `outcome_pairs`, `outcome_t_dof` | `monte_carlo`, 2048, 5.0 | how a plan's outcome is estimated: simulated paths (antithetic pairs) with Student-t shocks |
| `outcome_entry_model` | `immediate` | `immediate` simulates from the entry price at plan time; `conditional` starts from the last price, gives each pair of paths one day type and scores only the paths that reach the entry (adds `p_entry`). WP-47 measured both and kept `immediate` ([07 §6.2](../07-siddhi-inference.md)) |
| `drift_shrink`, `drift_cap` | 0.5, 0.75 | how much of the day-type drift the outcome simulation trusts |
| `cal_min_cases`, `cal_full_cases` | 20, 100 | resolved cases needed for the `Shrunk` and `Calibrated` statuses |
| `cal_shrink_k` | 50 | strength of the pull towards the overall frequency while `Shrunk` |

A playbook with fewer than `cal_full_cases` cases of its own uses the pooled map moved by its own offset, weighted `n / (n + 50)`; the 50 is a constant (`OFFSET_PRIOR_CASES`), not configuration ([07 §7.2](../07-siddhi-inference.md)). Below `cal_min_cases` pooled cases the raw probability is moved towards the observed rate by `n / (n + 20)` of the gap (the level correction; the 20 is the constant `LEVEL_PRIOR_CASES`); the status stays `Uncalibrated` and the plan's evidence shows `calibration.level_delta`, `level_weight` and `level_n`.

`version` is 2 since WP-47 added the three keys above; a configuration file without them takes the defaults.

## `strategies.toml`: playbooks

Detail: [08 §3, §4 and §6](../08-strategies-and-plans.md#4-playbooks). Times are minutes of the regular session (0 = 09:30 ET).

| Key | Default | Meaning |
|---|---|---|
| `min_rr` | 1.2 | minimum reward to risk of a plan |
| `min_edge_r` | 0.05 | minimum expected result in R after costs, at the low end of the probability interval |
| `max_plans_per_scan` | 6 | new plans per scan; the rest abstain with `LowConfidence` |
| `cooldown_after_stop_min` | 30 | minutes before a symbol can be traded again after a stop-out |
| `stress_block` | 0.5 | no plans while the probability of a Stress regime is at or above this |

Each `[[strategies]]` entry has an `id`, an `enabled` flag and a `[strategies.params]` table. The six playbooks:

| `id` | Idea | Enabled |
|---|---|---|
| `orb_long` | opening-range breakout | yes |
| `vwap_pullback_long` | pullback to VWAP in an up-trend | yes |
| `plunge_reclaim_long` | reversal after a morning plunge | yes |
| `range_revert_long` | range reversion at midday | **no** |
| `range_break_long` | afternoon range break | yes |
| `power_hour_long` | late continuation in the last hour | yes |

Parameters such as `target_r`, `stop_atr` and `expiry_min` set each plan's target in R, stop distance in ATR and lifetime in minutes; `min_p_*` keys are the minimum probability of the matching day type.

## `policy.toml`: risk, capital and costs

Detail: [09 §6](../09-portfolio-and-risk.md#6-policy-in-artha-core), buckets [08 §2](../08-strategies-and-plans.md#2-time-buckets), costs [10 §4 and §7](../10-paper-execution.md#4-costs).

**Account rules**

| Key | Default | Meaning |
|---|---|---|
| `allow_short`, `allow_overnight`, `allow_premarket` | `false` | long only, flat every night, no pre-market entries |
| `flat_by` | `[15, 50]` | every position is closed by 15:50 ET |
| `min_price` | 5.0 | no entries below this price |

**Sizing**

| Key | Default | Meaning |
|---|---|---|
| `risk_per_trade` | 0.005 | at most 0.5% of equity at risk on one plan |
| `kelly_fraction` | 0.25 | the plan risks at most a quarter of the Kelly fraction (and never more than `risk_per_trade`) |
| `max_position_frac`, `max_symbol_frac`, `max_sector_frac` | 0.1, 0.1, 0.3 | caps on one position, one symbol and one sector, as fractions of equity |
| `max_gross_frac` | 0.7 | cap on gross exposure |
| `max_open_positions`, `max_open_risk` | 8, 0.02 | at most 8 positions and 2% of equity at risk at once |
| `max_adv_frac`, `max_participation`, `fill_minutes` | 0.005, 0.1, 10 | liquidity bounds: 0.5% of average daily volume, and 10% of minute volume over 10 minutes |
| `min_notional` | 500 | smaller orders are dropped |

**Loss limits and the gate**

| Key | Default | Meaning |
|---|---|---|
| `max_daily_loss` | 0.015 | at a 1.5% loss on the day, no new entries for the rest of the session |
| `max_drawdown` | 0.06 | at a 6% drawdown the kill switch engages |
| `flatten_on_kill` | `true` | when the kill switch engages, exit every position at market |
| `max_spread_bps`, `max_data_age_s` | 25, 120 | the gate rejects a wide spread or data older than 120 s |
| `max_orders_per_min` | 30 | order-rate limit |
| `pump_block`, `restricted_catalysts` | 60, `["offering", "promotion"]` | the gate rejects a high pump-pattern score or a restricted catalyst in the last session |

**Buckets.** Each `[[buckets]]` entry has an `id`, a window (`start`, `end` in ET), a weight as a fraction (`weight_num / weight_den`, out of 110), `enabled`, whether it allows new `entries`, and an `entry_cutoff_min` before its end. `illustrative_buckets = true` marks the weights as not yet approved by the owner.

**Execution costs (`[exec]`).** `max_participation` (0.1 of a bar's volume per fill), `impact_coeff` (0.7, the square-root impact model), `stop_slippage_bps` (5), `commission_per_share` (0), the illustrative regulatory fees `sec_fee_per_million`, `taf_per_share` and `taf_cap`, and `same_bar_stop` (`true`: when an entry fills in a bar whose low reaches the plan's stop, the stop is taken to have been hit in that same bar; separately, when one bar reaches both stop and target, the stop always wins, [10 §3.5](../10-paper-execution.md#35-same-bar-ambiguity)).

## Shadow plans, burn-in, the exercise preset and the market presets

**Shadow plans (`strategies.toml`).** `shadow_enabled` (`true`) keeps a well-formed setup that fails only the edge rule or the per-scan cap as a shadow plan: tracked to its outcome for calibration, never sized, gated or filled. `shadow_cooldown_min` (30) is how long after a shadow plan for a (strategy, symbol) resolves before another may be made; `max_shadow_per_scan` (12) caps new shadow plans per scan, highest `p_raw` first; `max_live_shadow` (400) caps live shadow plans in total. Shadow plans are listed with `GET /api/v1/runs/{id}/plans?shadow=only` (or `shadow=include`); each carries `shadow_reason`.

**Burn-in sessions (per run, not in a file).** `burn_in_sessions` (default 20 since WP-47; 0 = none) is part of the run configuration: the `burn_in_sessions` field of `POST /api/v1/runs`, or `artha backtest --burn-in-sessions N`. Burn-in sessions come before the first reported session; the pipeline runs and calibration learns from shadow plans, but nothing is allocated, gated or filled.

**The `exercise` preset (per run).** `"preset": "exercise"` in `POST /api/v1/runs`, `artha serve --preset exercise` (the default for new runs that name none) or `artha backtest --preset exercise`. It sets `strategies.min_edge_r = -1`, `policy.kelly_enabled = false` and `policy.risk_per_trade = 0.0025`, and changes nothing else. Its run labels start `exercise: ` and its reports say the results are not about a strategy. `GET /api/v1/config/defaults` shows `burn_in_sessions` and `preset`; `GET /api/v1/meta` shows `exercise`.

**Market presets (per run).** `"market_preset": "standard" | "hard" | "null"` in `POST /api/v1/runs` and `POST /api/v1/backtests`, `artha serve --market-preset …` (the default for new runs that name none) or `artha backtest --market-preset …`. They set `market.drift_scale` to 1, 0.35 or 0 before the request's own `market` values, which win. A null-market run's label starts `null market: `, its notice says no rule has an edge there, and the console shows `NULL`. `GET /api/v1/config/defaults` shows `market_preset`.
