# 06 — Features and screener

`siddhi-features` turns bars into a `FeatureSet` per symbol. `artha-screener` turns feature sets into ranked candidates. Both are pure. Formulas and reading guidance for the volatility family are in [research/02](research/02-volatility-indicators.md); where this page and that one differ, this page wins.

## 1. Rules for every indicator

1. **Streaming.** Each indicator is a small state machine with O(1) update (rolling sums, ring buffer, monotonic deque, exponential state).
2. **One implementation.** Batch is defined as folding the stream. There is no second formula.
3. **Completed bars only.** An indicator is updated when a bar closes. Nothing reads a bar in progress.
4. **Warm-up.** `update` returns `None` until the indicator has its full window. A seeded exponential average starts from the simple average of its first window.
5. **No peeking baselines.** A rolling baseline used to normalise the current bar (z-score, relative volume) excludes the current bar.
6. **Bad input.** A non-finite or invalid bar is not fed; the symbol's `quality.bars_missing_today` increments. A zero-volume bar (`n = 0`) is fed to price indicators as a flat bar and contributes zero to volume indicators.
7. **Units.** Volatility is annualised with 252 sessions for daily estimators; intraday realised volatility is annualised with `252 × 390` one-minute steps and always labelled intraday. Returns are log returns.

```rust
pub trait Indicator {
    type Input;
    type Output;
    fn update(&mut self, x: &Self::Input) -> Option<Self::Output>;
    fn warmup(&self) -> usize;
    fn reset(&mut self);
}
pub fn batch<I: Indicator>(ind: I, xs: &[I::Input]) -> Vec<Option<I::Output>>;
```

## 2. Indicator library

| Indicator | Definition (short) | Default |
|---|---|---|
| `Sma(n)`, `Ema(n)` | Simple and exponential averages; EMA `α = 2/(n+1)`, seeded by SMA | — |
| `Wilder(n)` | Wilder smoothing, `α = 1/n`, seeded by SMA | — |
| `RollingStd(n)`, `RollingMinMax(n)`, `RollingMedian(n)` | Sample standard deviation; monotonic deque; order-statistic buffer | — |
| `TrueRange`, `Atr(n)` | `TR = max(h−l, |h−c₋₁|, |l−c₋₁|)`; ATR is Wilder of TR | 14 |
| `Rsi(n)` | Wilder RSI | 14 |
| `Macd(f,s,g)` | EMA difference, signal, histogram | 12, 26, 9 |
| `Adx(n)` | Wilder ADX with `+DI`, `−DI` | 14 |
| `Bollinger(n,k)` | Mid, upper, lower, `%B`, bandwidth | 20, 2 |
| `Keltner(n,m)` | EMA(n) ± m·ATR(n) | 20, 1.5 |
| `Squeeze` | Bollinger inside Keltner | — |
| `Donchian(n)` | Highest high, lowest low | 20 |
| `HvCloseClose(n)` | Std of daily log returns × √252 | 20 |
| `HvParkinson(n)`, `HvGarmanKlass(n)`, `HvRogersSatchell(n)`, `HvYangZhang(n)` | Range estimators, research/02 §3 | 20 |
| `EwmaVar(λ)` | `σ²ₜ = λσ²ₜ₋₁ + (1−λ)r²ₜ` | 0.94 |
| `RealizedVar` | Sum of squared 5-minute log returns of the regular session (the daily input for the HAR model, [07 §2](07-siddhi-inference.md)) | — |
| `SessionVwap` | Cumulative `Σ(vwapᵢ·vᵢ)/Σvᵢ`, reset at the regular open; pre-market kept separately | — |
| `RvolTod(d)` | Cumulative session volume at this minute ÷ mean cumulative volume at the same minute over the previous `d` sessions | 10 |
| `EfficiencyRatio(n)` | Kaufman: `|cₜ − cₜ₋ₙ| / Σ|Δc|` | 30 |
| `Pivots(k)` | Confirmed swing highs and lows: a bar is a pivot high when its high exceeds the highs of the `k` bars on each side; confirmed `k` bars later | 3 on 5-minute bars |
| `OpeningRange(m)` | High and low of the first `m` minutes; fixed afterwards | 15 |
| `ZScore(n)`, `RobustZ(n)` | Against the previous `n` values; robust uses median and `1.4826·MAD` | 60 |
| `Aggregator(tf)` | Builds 5-minute, 15-minute and daily bars from one-minute bars; emits on the boundary | — |

Each indicator has a golden test against independently computed values (tolerance `1e-9` relative), a property test that streaming equals naive recomputation on random input, and edge tests (zero volume, zero range, gap, constant price). An existing technical-analysis crate may be a dev-dependency for cross-checks of the standard ones.

Conventions fixed by the implementation: `TrueRange` of the first bar (no previous close) is `h − l`; `Rsi` is 100 with no losses and 50 with no movement at all; `Adx` gives `DI = 0` on a zero smoothed range and `DX = 0` when both DIs are 0, first value after `2n` bars; `Bollinger` uses the population standard deviation (research/02 §4.2), `%B` is `None` on zero width; `ZScore` is `None` when the standard deviation is below `1e-12·|mean|` (a constant window), `RobustZ` when the MAD is 0; `EfficiencyRatio` is `None` when the price did not move; `HvYangZhang` and `HvCloseClose` need `n + 1` bars; `EwmaVar` is seeded with the sample variance of its first 20 returns ([07 §2](07-siddhi-inference.md)); `RealizedVar` measures the first 5-minute return from the session open; `Aggregator` aligns intraday buckets to epoch multiples of the timeframe, never mixes sessions, emits a bucket missing its last minute when a later bar arrives (or at the session close), and stamps `D1` bars with the first regular bar's open time.

## 3. Intraday features

Updated at every one-minute close during the regular session; indicators marked 5m are updated on five-minute boundaries and hold their value between them. All `Option<f64>` unless typed otherwise.

| Field | Meaning |
|---|---|
| `last` | Last completed close |
| `session_open`, `prev_close` | Regular open; previous regular close |
| `gap_pct` | `session_open / prev_close − 1` |
| `ret_open` | `ln(last / session_open)` |
| `ret_5m`, `ret_15m`, `ret_30m` | Log returns over the last 5, 15, 30 minutes |
| `day_high`, `day_low` | Regular-session extremes so far |
| `range_pos` | `(last − day_low) / (day_high − day_low)`; `None` when the range is zero |
| `hod_age_min`, `lod_age_min` | Minutes since the high and low of day were set |
| `premkt_high`, `premkt_low`, `premkt_volume` | From pre-market bars |
| `or_high`, `or_low` | Opening range, available after its window |
| `or_break` | `+1` closed above `or_high`, `−1` below `or_low`, `0` inside |
| `vwap` | Session VWAP |
| `vwap_dist_atr` | `(last − vwap) / atr_5m` |
| `vwap_slope` | Change of VWAP over 15 minutes, in basis points per minute |
| `above_vwap_frac` | Fraction of session minutes that closed above VWAP |
| `vwap_cross_count` | Number of times the close crossed VWAP today |
| `atr_5m` | ATR(14) on 5-minute bars |
| `rv_intraday` | Annualised realised volatility of today's one-minute returns so far |
| `rv_pace` | Today's realised variance so far ÷ forecast variance for the elapsed part of the session ([07 §2](07-siddhi-inference.md)) |
| `rvol_tod` | Time-of-day relative volume |
| `dollar_volume` | `Σ vwapᵢ·vᵢ` today |
| `ema9_5m`, `ema20_5m` | On 5-minute closes |
| `ema_trend` | `(ema9_5m − ema20_5m) / atr_5m` |
| `rsi_5m`, `adx_5m`, `macd_hist_5m` | On 5-minute bars |
| `efficiency_30m` | Kaufman efficiency ratio on one-minute closes |
| `higher_lows`, `lower_highs` | Count of consecutive confirmed higher pivot lows / lower pivot highs today |
| `last_pivot_high`, `last_pivot_low` | Most recent confirmed pivots |
| `pullback_depth` | `(day_high − last) / (day_high − session_open)` when the day is up; mirrored when down |
| `high_30m`, `low_30m` | Highest high and lowest low of the last 30 completed minutes |
| `range_30m_atr` | `(high_30m − low_30m)` ÷ `atr_5m` |
| `spread_bps` | `(ask − bid) / mid × 1e4` from the latest quote |
| `minute_of_session` (`u16`), `frac_session` | Position in the regular session; `frac_session = (minute + 1) / session length` (210 on early closes) |

`ret_5m`…`ret_30m`, `high_30m`/`low_30m`, `efficiency_30m` and `rv_intraday` use today's regular-session bars only (`None` until their window has filled today; the first one-minute return is measured from the session open). The 5-minute indicators (`atr_5m`, EMAs, RSI, ADX, MACD) carry across sessions, so they are warm at the open after warm-up; pivots and their counts restart each day.

## 4. Daily features

Computed at session close from completed sessions; during a session they are the values as of the previous close.

| Field | Meaning |
|---|---|
| `close`, `prev_close` | Last two completed closes |
| `ret_1d`, `ret_5d`, `ret_20d` | Log returns |
| `atr14`, `atr_pct` | Daily ATR and ATR ÷ close |
| `hv20_cc`, `hv20_yz` | Close-to-close and Yang–Zhang volatility |
| `ewma_vol` | Annualised √EWMA variance |
| `rv_d1`, `rv_w`, `rv_m` | Realised variance yesterday, and its 5- and 22-session means |
| `sma20`, `sma50`, `ema20` | Averages of close |
| `sma20_slope` | Five-session change of SMA20 ÷ ATR |
| `adx14`, `rsi14` | Daily |
| `bb_pctb`, `bb_width`, `bb_width_pctile` | Bollinger position, width, and width's percentile over 120 sessions |
| `squeeze_on` (`bool`), `squeeze_days` | Squeeze state and its length |
| `donchian_high20`, `donchian_low20`, `dist_high20` | 20-session extremes; `close / donchian_high20 − 1` |
| `nr7` (`bool`) | Narrowest range of seven sessions |
| `range10_pct` | `(max high − min low) / close` over 10 sessions |
| `up_streak`, `down_streak` | Consecutive up / down closes |
| `adv20`, `dollar_adv20` | Mean daily volume and dollar volume |
| `rs20` | `ret_20d − benchmark ret_20d` |
| `beta60` | Slope of daily returns on benchmark returns, 60 sessions |
| `ret_z` | Yesterday's return against the previous 60 sessions' standard deviation |
| `float_rotation_5d` | Five-session volume ÷ float |
| `sessions` (`u32`) | Completed sessions available |

`quality.warm` is true when `sessions ≥ 60` and at least 10 sessions of minute history exist.

`bb_width_pctile` is the fraction (0–1) of the stored bandwidths (up to 120, the current one included) at or below the current one, given once 60 are stored. `rv_d1`, `rv_w`, `rv_m` come from sessions with minute bars only, so `rv_m` needs 22 such sessions. `beta60` and `rs20` need the benchmark's daily log returns (paired by session); `rs20` subtracts the sum of the last 20 paired benchmark returns.

## 5. Symbol state

```rust
pub struct SymbolState { /* indicators, aggregators, time-of-day volume profile, pivots */ }
impl SymbolState {
    pub fn new(info: &SymbolInfo, cfg: &FeatureConfig) -> Self;
    pub fn warm_up(&mut self, daily: &[Bar], minute_sessions: &[Vec<Bar>], benchmark_daily: &[Bar]);
    pub fn on_session_open(&mut self, day: TradingDay);
    pub fn set_vol_context(&mut self, sigma_day: f64, cum_share: &[f64]);   // for rv_pace; cleared at each open
    pub fn set_halted(&mut self, halted: bool);
    pub fn on_minute(&mut self, bar: &Bar, quote: Option<&Quote>, min_of_session: Option<u16>) -> &FeatureSet;
    pub fn on_session_close(&mut self, day: TradingDay, benchmark_ret: Option<f64>) -> &FeatureSet;
    pub fn features(&self) -> &FeatureSet;
    pub fn bars(&self, tf: Timeframe) -> &[Bar];           // retained history, oldest first
    pub fn indicator_series(&self, tf: Timeframe, set: IndicatorSet) -> IndicatorSeries;   // for the chart API
}
```

`FeatureConfig`, `IndicatorSet` and `IndicatorSeries` are defined in this crate (not in core). The benchmark's daily returns, which `beta60` and `rs20` need, come in at warm-up (`benchmark_daily`, matched by trading day) and at each close (`benchmark_ret`: close the benchmark first and pass its `daily.ret_1d`; the benchmark itself uses its own return). `rv_pace` needs the day's forecast, which `siddhi-models` owns: the engine passes `sigma_day` (forecast session standard deviation at the open, a fraction) and `cum_share[t] = U_t` (cumulative seasonal share through minute `t`); until then `rv_pace` is `None`. Call `on_session_open` before the day's first bar (pre-market included).

Retention: one-minute and five-minute bars for `intraday_history_days` sessions (default 10; at most the market's `intraday_history_days`, which may deliver more at warm-up for the volatility model — 22 by default), fifteen-minute for 20, daily for all.

## 6. Screener

### 6.1 Eligibility

Evaluated in this order; every failing rule is recorded.

| Rule | Default | Code |
|---|---|---|
| Not the benchmark | — | `Benchmark` |
| Warm | `quality.warm` | `NotWarm` |
| Not stale, not halted | — | `StaleData`, `Halted` |
| `last ≥ min_price` | 5.00 | `PriceBelowMin` |
| `last ≤ max_price` | 1000 | `PriceAboveMax` |
| `dollar_adv20 ≥ min_dollar_adv` | 5,000,000 | `DollarVolumeLow` |
| `min_atr_pct ≤ atr_pct ≤ max_atr_pct` | 0.012 – 0.15 | `AtrPctLow`, `AtrPctHigh` |
| `spread_bps ≤ max_spread_bps` | 25 | `SpreadWide` |
| Pump-pattern risk below the block level | `pump_risk.score < 60` | `PumpRisk` |

### 6.2 Score

A weighted sum of components, each mapped to 0–1 by a clamped linear ramp `ramp(x; lo, hi)`. Missing components drop out and the weights are renormalised; `Evidence.missing` records it.

| Component | Input | Ramp | Weight |
|---|---|---|---|
| Activity | `rvol_tod` | 1.0 → 4.0 | 0.25 |
| Movement | `|ret_open| / sigma_day` | 0.5 → 2.5 | 0.20 |
| Range | `atr_pct` | 0.015 → 0.06 | 0.15 |
| Liquidity | `log10(dollar_adv20)` | 6.7 → 8.5 | 0.15 |
| Gap | `|gap_pct| / sigma_day` | 0.5 → 3.0 | 0.10 |
| Structure | `efficiency_30m` | 0.2 → 0.7 | 0.10 |
| Catalyst | a credible catalyst item in the last session (`credibility ≥ 0.6`) | 0 or 1 | 0.05 |

`score = 100 × Σ wᵢ·normᵢ / Σ wᵢ(present)`. Eligible symbols are ranked by score, ties by `SymbolId`. The scan keeps the top `max_candidates` (default 20) plus every symbol with an open position or working order.

Before 09:45 the Movement and Structure components use pre-market and gap information only (`ret_open` is replaced by `gap_pct`), so the first scan of the day does not rank on five minutes of noise.

### 6.3 Tags

`GapUp`/`GapDown` (`|gap_pct| ≥ 1.5·sigma_day`), `HighRvol` (`rvol_tod ≥ 2`), `Squeeze`, `TrendDay` (`efficiency_30m ≥ 0.5` and `|ret_open| ≥ sigma_day`), `NearHigh` (`dist_high20 ≥ −0.02`), `Catalyst`, `Illiquid` (spread above half the limit), `PumpRisk` (score ≥ 40).

### 6.4 Pump-pattern flag (Phase 1 subset)

The full detector is designed in [research/03](research/03-pump-and-dump-detection.md). Phase 1 computes two of its groups from price and volume and uses the result only to keep such symbols out of the candidate list.

- **Susceptibility** `S` = mean of: `ramp(price; 10 → 1)`, `ramp(log10 float; 8.0 → 6.7)`, `ramp(log10 dollar_adv20; 7.5 → 5.5)`.
- **Anomaly** `A` = mean of: `ramp(rvol_tod; 3 → 12)`, `ramp(ret_z; 2.5 → 6)`, `ramp(ret_5d; 0.3 → 1.2)`, `ramp(vwap_dist_atr; 2 → 5)`, `ramp(float_rotation_5d; 0.5 → 3)`.
- `score = 100 × S × A^0.5`; `confidence = 0.5` (the promotion and catalyst-gap groups are absent in Phase 1).

The wording everywhere is "pump-pattern risk". The platform never asserts that anyone is committing fraud.

```rust
// defined in artha_core::config (config/screener.toml, part of RunConfig); re-exported by artha-screener
pub struct ScreenerConfig { /* version, the §6.1 thresholds, pump_block, pump_tag, max_candidates, max_rejected,
                               early_session_min, tag levels, excluded tickers, weights */ }
pub struct ScanInput<'a> {
    pub features: &'a FeatureSet,
    pub vol: Option<&'a VolForecast>,
    pub pump: Option<&'a PumpRisk>,      // from siddhi-patterns::pump_risk; the screener may not depend on it
    pub recent_catalyst: bool,
    pub held: bool,
}
pub fn scan(cfg: &ScreenerConfig, inputs: &[ScanInput<'_>], universe: &Universe) -> Vec<ScreenerCandidate>;
pub fn evaluate(cfg: &ScreenerConfig, input: &ScanInput<'_>, universe: &Universe) -> ScreenerCandidate;
```

### 6.5 Implementation notes (WP-18)

- One `ScanInput` per symbol replaces the parallel slices; pump-pattern risk is an input because `artha-screener` may not depend on `siddhi-patterns` (02 §2). `ScreenerCandidate.as_of` is the features' `as_of`.
- Output order: eligible symbols by rank (rank is 1-based among **all** eligible), the top `max_candidates` plus every held one; then rejected symbols by score, the best `max_rejected` (default 30) plus every held one. Benchmark and excluded symbols appear among the rejected.
- A rule whose input is missing fails with its low-side code (`PriceBelowMin`, `DollarVolumeLow`, `AtrPctLow`, `SpreadWide`); a missing pump estimate does not reject. `Excluded` is set for tickers in `excluded` and for a symbol absent from the universe; it is evaluated right after `Benchmark`.
- `sigma_day` is the forecast's; without one, `daily.ewma_vol / √252` (noted in the evidence).
- Early session (`minute_of_session < 15` or outside the session): Movement uses `|gap_pct|`, and Structure drops out (it has no pre-market equivalent) and is renormalised away.
