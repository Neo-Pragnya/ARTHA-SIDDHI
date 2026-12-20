# 05 — Synthetic market

`artha-market` generates a US-equity market from a seed: minute bars, quotes, halts and catalyst items for a universe of symbols, driven by hidden states at three time scales. The hidden states are written out as **truth labels** so that inference can be scored, and are never passed to the kernel.

The generator is the test bed of Phase 1, not a market model to trust. Its purpose is to produce paths with the statistical features that make the pipeline work hard — fat tails, volatility clustering, intraday seasonality, cross-sectional correlation, trends that begin and end, gaps, halts — and to attach the truth.

## 1. Structure

```mermaid
flowchart TD
    R[Market regime M_d<br/>Bull · Chop · Bear · Stress<br/>daily Markov chain] --> F[Market and sector factors<br/>minute returns]
    R --> E[Episode E_i,d per symbol<br/>Neutral · Rally · Selloff · BlowOff · Bottom · Consolidation<br/>semi-Markov, days]
    E --> T[Day type T_i,d<br/>SpikeFade · TrendUp · PlungeRecover · TrendDown · Range]
    C[Catalyst items] --> T
    C --> G[Overnight gap]
    T --> D[Intraday drift profile m_i,d τ]
    F --> X[Minute log returns]
    D --> X
    V[Volatility: daily log-vol AR 1 × seasonal U × intraday GARCH] --> X
    X --> B[Bars from 15-second sub-steps · quotes · volume · halts]
```

Per minute *t* of day *d*, for symbol *i* in sector *k*:

```
r_i,t = β_i · f_t + γ_i · s_k,t + μ_i,t + σ_i,t · ε_i,t + J_i,t
```

`f` and `s_k` are the market and sector factor returns, `μ` the drift increment from the day type and episode, `σ·ε` the idiosyncratic shock and `J` a jump.

## 2. Market regime

A daily Markov chain with transition matrix (rows = from):

| | Bull | Chop | Bear | Stress |
|---|---|---|---|---|
| **Bull** | 0.970 | 0.022 | 0.007 | 0.001 |
| **Chop** | 0.030 | 0.950 | 0.018 | 0.002 |
| **Bear** | 0.010 | 0.035 | 0.940 | 0.015 |
| **Stress** | 0.005 | 0.045 | 0.100 | 0.850 |

`regime.speed` (default 1) scales every off-diagonal entry (diagonals absorb the change) so tests can ask for faster switching.

| Regime | Factor drift (annual) | Factor volatility (annual) | Loading multiplier `c_M` | Trend-up tilt | Trend-down tilt | Range tilt |
|---|---|---|---|---|---|---|
| Bull | +18% | 11% | 1.70 | 1.3 | 0.7 | 1.0 |
| Chop | 0% | 14% | 1.00 | 1.0 | 1.0 | 1.2 |
| Bear | −20% | 22% | 1.15 | 0.7 | 1.4 | 0.9 |
| Stress | −60% | 42% | 1.45 | 0.5 | 1.8 | 0.6 |

The loading multiplier scales `β_i` so that cross-sectional correlation rises in Bear and Stress. Bull's 1.70 compensates for its low factor volatility: with 1.00 the mean pairwise daily correlation in Bull was 0.107, below the 0.15 floor of §11; with 1.70 it is near 0.20 (model version 2).

**Factor returns.** With `u_t` the seasonal variance share of minute *t* (§5), `z` a unit-variance Student-t(6) draw and `h_d` a daily log-volatility state:

```
h_d   = 0.95 · h_{d−1} + 0.12 · ξ_d                      ξ ~ N(0,1)
σ_M,d = σ_M(regime) / √252 · exp(h_d − 0.5·Var[h])       Var[h] = 0.12² / (1 − 0.95²)
f_t   = μ_M(regime) / (252·390) + m_M,t + σ_M,d · √u_t · z_t
```

The factor has its own day type and drift profile `m_M` (§4), drawn from the Neutral row with the regime's tilts. Each of the 11 sector factors is generated the same way with zero drift, volatility 40% of the market factor's, no day type.

The regime chain and the benchmark are generated for `regime_history_days` (default 500) sessions before the run so the regime model has history; the rest of the universe starts `warmup_days` (default 80) sessions before the run.

## 3. Episodes

Each symbol carries a multi-day episode, a semi-Markov chain: on entry a duration is drawn, and at its end the next episode is drawn.

| Episode | Duration (sessions) | Daily drift (× daily idiosyncratic σ) | Volatility × | Volume × | Next |
|---|---|---|---|---|---|
| Neutral | geometric, mean 12 | 0 | 1.00 | 1.0 | Rally 0.28, Selloff 0.22, Consolidation 0.35, Bottom 0.15 — Rally weight × trend-up tilt, Selloff × trend-down tilt, then renormalised |
| Rally | uniform 3–9 | +0.35 | 1.15 | 1.4 | BlowOff 0.25, Consolidation 0.35, Neutral 0.40 |
| BlowOff | 1 | −1.2, after a gap up of 0.8–2.0 σ | 2.00 | 3.0 | Selloff 1.0 |
| Selloff | uniform 2–7 | −0.40 | 1.30 | 1.5 | Bottom 0.40, Neutral 0.60 |
| Bottom | uniform 3–8 | +0.05 | 0.85 | 0.9 | Rally 0.50, Neutral 0.50 |
| Consolidation | uniform 5–15 | 0 | from 1.0 falling linearly to 0.55 | 0.7 | Rally 0.45 (first day is a breakout: volume × 2.5, gap or TrendUp forced with probability 0.7), Selloff 0.20, Neutral 0.35 |

## 4. Day types and drift profiles

The day type is drawn from the episode's row, tilted by the regime (TrendUp × trend-up tilt, TrendDown × trend-down tilt, Range × range tilt, renormalised):

| Episode | SpikeFade | TrendUp | PlungeRecover | TrendDown | Range |
|---|---|---|---|---|---|
| Neutral | 0.10 | 0.15 | 0.10 | 0.15 | 0.50 |
| Rally | 0.12 | 0.40 | 0.13 | 0.05 | 0.30 |
| Selloff | 0.10 | 0.06 | 0.14 | 0.40 | 0.30 |
| BlowOff | 0.65 | 0.02 | 0.03 | 0.25 | 0.05 |
| Bottom | 0.05 | 0.20 | 0.30 | 0.10 | 0.35 |
| Consolidation | 0.05 | 0.08 | 0.05 | 0.07 | 0.75 |

A catalyst on the day overrides the row: credible and positive → TrendUp 0.45, SpikeFade 0.25, Range 0.15, PlungeRecover 0.10, TrendDown 0.05; credible and negative → the mirror; low credibility (promotion) → SpikeFade 0.70, TrendUp 0.10, Range 0.10, TrendDown 0.10.

Each day type has a **drift profile** `m(τ)`: the expected cumulative idiosyncratic log return at session fraction `τ ∈ [0,1]`, in units of the day's idiosyncratic standard deviation `σ_i,d`. Profiles are piecewise linear between knots drawn per day; `μ_i,t = σ_i,d · (m(τ_t) − m(τ_{t−1}))`.

| Day type | Knots | Noise scale `ν` |
|---|---|---|
| TrendUp | `(0,0) → (1, A)`, `A ~ U(1.0, 2.2)`; with probability 0.6, one pullback: a segment retracing `U(0.25, 0.40)` of the progress so far, starting at `τ ~ U(0.25, 0.70)`, lasting `U(0.04, 0.10)` | 0.80 |
| TrendDown | The mirror of TrendUp | 0.80 |
| SpikeFade | `(0,0) → (τ_p, A) → (τ_f, ρA) → (1, ρA)`; `A ~ U(1.2, 2.5)`, `τ_p ~ U(0.04, 0.20)`, `τ_f ~ U(0.45, 0.85)`, `ρ ~ U(−0.30, 0.35)` | 0.90 |
| PlungeRecover | The mirror of SpikeFade | 0.90 |
| Range | `m ≡ 0`; a pull `−κ·(x − x̄)` per minute toward the running session mean, half-life 45 minutes, where `x` is the cumulative idiosyncratic return plus half of the cumulative market and sector move (`0.5·Σ(c_M·β_i·f + γ_i·s)`) | 0.70 |

The idiosyncratic shock is scaled by `ν` so that drift and noise together give a realistic open-to-close dispersion. Signal-to-noise is deliberately moderate: a day type is not identifiable in the first minutes.

### 4.1 Drift scale and the null market (WP-44, [ADR 017](adr/README.md))

`market.drift_scale` (default 1, range 0–2, refused outside it, part of the config hash) multiplies every directional term of the generator, and nothing else:

- the drift profile `m(τ)` of every symbol's day type and of the market factor's day (the drawn knots are multiplied, so the truth's profile knots are the scaled ones);
- the regime's factor drift per minute and the episode's daily drift (`row.drift · σ_day`);
- the Range pull `κ` (predictable reversion is a directional term too);
- the catalyst gap and the BlowOff and breakout gaps.

Volatility, regime switching, the day-type and episode draws, volume, jumps, halts, spreads and correlation are untouched, and every random draw is made exactly as on the standard market, so a null-market day has the volatility, volume and timing of the standard day with the same seed; only the direction is gone. The unscripted overnight gap is symmetric noise and is not scaled; a `stress_gap` script's forced gap and a script's `planned_move` total are scripted shocks and keep their size. `drift_scale = 1` changes no bit of any output. At 0 every log-price is a martingale within the session: no rule can have an edge, which is what the null-market check ([13 §5](13-testing-and-gates.md) rule 9) uses: 80 seeds of the exercise preset there give 383 trades, enough to see a leak of 0.2 R a trade at three standard errors (WP-44 amendment, 2026-12-20). Presets: `standard` 1, `hard` 0.35, `null` 0 ([11 §8](11-evaluation-and-backtest.md)).

Generator test (`crates/artha-market/tests/null_market.rs`, ignored, run by `make market-stats`; development seeds 21–23 × 50 sessions × 200 symbols, standard errors clustered by day): on the null market, for each day type, the mean open-to-close log return and the mean 30-minute return after a new 30-minute high are each within 3 SE of zero, over at least 2,000 symbol-sessions. Measured: TrendUp 5,632 symbol-sessions, z −0.22 (open-to-close) and −0.33 (after a high); TrendDown 3,854, +0.97 and +0.56; SpikeFade 2,736, +0.59 and +0.25; PlungeRecover 3,239, +0.30 and −0.29; Range 14,389, +0.45 and −0.38. The standard market as a control gives TrendUp z +13.7 and TrendDown −15.2, so the test has power. Two fast tests check that `drift_scale` outside 0–2 is refused and that the null market draws the same regimes, day types and volatility as the standard one.

## 5. Volatility and seasonality

**Seasonal shape.** For session fraction `τ`:

```
w(τ) = 0.55 + 2.2·exp(−τ/0.06) + 0.9·exp(−(1−τ)/0.05)          u_t = w(τ_t) / Σ_s w(τ_s)
```

**Daily idiosyncratic volatility.** `σ_i` is the symbol's baseline daily idiosyncratic standard deviation (annual figure from its archetype ÷ √252).

```
h_i,d  = 0.92·h_i,{d−1} + 0.15·(0.5·ξ_d + √0.75·ξ_i,d)          (half of the innovation is common with the market's ξ_d)
σ_i,d  = σ_i · V_episode · V_catalyst · exp(h_i,d − 0.5·Var[h_i])       V_catalyst = 1.8 on a catalyst day, else 1
```

**Intraday clustering.** A unit-mean GARCH(1,1) multiplier on the standardised shock:

```
g²_t = 0.04 + 0.06·ε²_{t−1} + 0.90·g²_{t−1}        g²_0 = 1
σ_i,t = ν · σ_i,d · √u_t · g_t                     ε ~ unit-variance Student-t(5)
```

**Jumps.** Poisson arrivals at `λ_J` per session (archetype), size `N(0, (0.5·σ_i,d)²)`, applied within one minute.

**Overnight gap.** `gap_i,d = β_i·c_M·gap_M,d + 0.45·σ_i,d·z + catalyst gap`, with `gap_M,d = 0.45·σ_M,d·z`. A catalyst gap is `sign(sentiment) · U(2, 6) · σ_i`. The gap is applied between the previous close and the first pre-market price; pre-market minutes then carry 15% of the day's variance budget spread evenly.

## 6. Universe

| Archetype | Count (of 200) | Price | Float (shares) | ADV (shares) | Idiosyncratic vol (annual) | Spread (bps) | `λ_J` | No-trade minute probability |
|---|---|---|---|---|---|---|---|---|
| IndexEtf (benchmark `ZMKT`) | 1 | 400 | — | 60M | 0 (β = 1 exactly) | 0.5 | 0 | 0 |
| LargeCap | 60 | 50–500 | 1–5B | 8–30M | 14–26% | 1.5 | 0.15 | 0 |
| MidCap | 70 | 20–120 | 100–500M | 2–10M | 22–40% | 3 | 0.25 | 0 |
| SmallCap | 45 | 8–40 | 20–100M | 0.5–3M | 35–65% | 8 | 0.35 | 0.03 |
| MicroCap | 18 | 2–10 | 8–40M | 0.2–2M | 55–95% | 30 | 0.50 | 0.15 |
| NanoCap | 6 | 0.5–3 | 2–10M | 0.1–1M | 90–150% | 120 | 0.80 | 0.35 |

Counts scale proportionally for other universe sizes (benchmark always 1). Per symbol: `β_i ~ N(1.0, 0.3²)` clipped to `[0.3, 2.0]`, `γ_i ~ U(0.3, 0.8)`, sector uniform over 11, ranges drawn log-uniformly. Tickers are `Z` plus three letters derived from the symbol index; names are `"Synthetic <Sector> <n>"`.

Micro and nano caps are in the universe so that eligibility rules, the pump-pattern flag and the liquidity limits have something to reject.

## 7. Bars, volume, quotes, halts

**Sub-steps.** Each minute is simulated as four 15-second steps (the minute's drift and variance split evenly; the GARCH state advances per minute). Open, high, low and close are taken from the sub-step prices, then rounded to the tick; `vwap` is the volume-weighted mean of the sub-step prices.

**Volume.** With `v_t` the volume seasonal share (`w_v(τ) = 0.6 + 2.6·exp(−τ/0.05) + 1.6·exp(−(1−τ)/0.04)`, normalised):

```
V_i,t = ADV_i · V_episode · V_catalyst(=3) · exp(d_i,d) · v_t · exp(0.5·ζ − 0.125) · max(0.2, 1 + 0.6·(|ε_i,t| − 0.8))
```

`d_i,d ~ N(0, 0.25²)` is a day-level volume shock and `ζ ~ N(0,1)`. Volume is rounded to whole shares; trade count `n = max(1, round(V / 180))`. With the archetype's no-trade probability a minute has `n = 0`, `v = 0` and a flat bar at the previous close; the latent price keeps moving. Pre-market volume totals 3% of the day's, weighted to the last 30 minutes.

**Quotes.** One per minute close, from the latent mid `P`:

```
half = max(tick/2, P · spread_bps/2e4 · (1 + 1.5·exp(−τ/0.03)) · (1 + 0.5·max(0, g_t − 1)))
bid  = floor_to_tick(P − half)        ask = ceil_to_tick(P + half)        (ask − bid ≥ tick)
sizes ~ lognormal around 0.2 · ADV/390
```

**Halts.** If the latent price moves more than the band (10% for prices ≥ $3, 20% below) within any five minutes of the regular session, the symbol halts for five minutes: a `HaltChange` event, flat `n = 0` bars, then a reopening bar that gaps to the latent price, and a `HaltChange` with the end time. No halts in the first or last five minutes.

## 8. Catalysts

A catalyst arrives for a symbol with probability 0.015 per session. Kind is drawn from {Earnings 0.30, Guidance 0.10, Regulatory 0.10, Contract 0.15, Analyst 0.15, Offering 0.08, Promotion 0.12}. Credibility: Promotion `U(0.05, 0.30)`, others `U(0.6, 0.95)`. Sentiment: Offering `U(−1, −0.3)`, Promotion `U(0.4, 1)`, others symmetric `U(−1, 1)`. Publication time: 60% the previous evening (16:05–20:00), 40% that morning (07:00–09:00). Headlines come from a small template table per kind and are plainly synthetic ("Synthetic Tech 12 reports quarterly results above its guidance").

## 9. Determinism, addressing and the provider

Random streams are addressed, not sequential: `rng(seed, stream, a, b)` is a `ChaCha8Rng` keyed by `SHA-256(seed ‖ stream ‖ a ‖ b)` (`seed`, `a`, `b` as `u64`, the stream tag as `u32`, all little-endian; implemented once in `artha_core::rng` and shared with siddhi-models).

| Stream | Key | Draws |
|---|---|---|
| `Universe` | — | Symbol attributes |
| `Regime` | day | Regime transition, factor day type and profile, `ξ_d`, market gap |
| `Factor` | day, factor index | Factor minute shocks |
| `Skeleton` | symbol, day | Episode transition, day type, profile knots, `ξ_i,d`, gap, volume shock, catalyst |
| `Path` | symbol, day | Minute shocks, jumps, volume noise, no-trade draws, quote sizes |

State that carries across days (price, `h`, episode and its remaining duration) is advanced in order, so sessions are generated one after another.

```rust
pub trait MarketProvider {
    fn universe(&self) -> &Universe;
    fn warmup(&mut self) -> WarmupData;
    /// The next trading session: its input events in kernel order, and its truth (kept by the shell).
    fn next_session(&mut self) -> Option<SessionData>;
}
pub struct WarmupData {
    pub daily: Vec<Vec<Bar>>,                 // per symbol, all warm-up sessions
    pub daily_rv: Vec<Vec<f64>>,              // per symbol, realised variance per warm-up session
    pub minute: Vec<Vec<Vec<Bar>>>,           // per symbol, last `intraday_history_days` sessions
    pub benchmark_history: Vec<(Bar, f64)>,   // `regime_history_days` sessions of benchmark daily bar and realised variance
    pub first_day: TradingDay,
}
pub struct SessionData { pub day: TradingDay, pub events: Vec<InputEvent>, pub truth: TruthSession }
pub struct SyntheticMarket { /* … */ }
impl SyntheticMarket { pub fn new(cfg: &MarketConfig, seed: u64, start_day: TradingDay, sessions: u32, cal: &dyn Calendar) -> Result<Self, CoreError>; }
```

**Future splice.** `MarketConfig.future_splice = Some { day, minute, seed }` makes every draw for times at or after that point come from the alternate seed: for the day in question the alternate path (new day type, profile, shocks) is generated in full and its returns from `minute` onward are applied to the original price at `minute`. Everything released before the splice point is bit-identical. This exists only for the shifted-future test ([13 §3](13-testing-and-gates.md)).

**Scripts.** `MarketConfig.scripts` overlays fixed choices on the stochastic model:

| Script | Effect | Used by |
|---|---|---|
| `regime_tour` | Regime sequence 15 Bull, 10 Chop, 10 Bear, 5 Stress, repeating | Regime model tests, demos |
| `day_type_gallery` | Symbols 1–5 take SpikeFade, TrendUp, PlungeRecover, TrendDown, Range every session; amplitude at the upper third of the range | Strategy tests, console demos |
| `force { symbol, day_offset, episode?, day_type? }` | One symbol-day fixed | Scenario tests |
| `pump_classic { symbol }` | On a nano cap: Consolidation → promotion catalysts → three TrendUp sessions with volume × 8–25 and gaps → BlowOff with a halt → Selloff of 55–80% | Pump-pattern flag test |
| `data_faults { rate }` | At the provider boundary: drop, duplicate or reorder bars; emit an invalid bar | Fault-handling tests |
| `stress_gap { day_offset }` | Market gap of −4 σ, regime forced to Stress, halts likely | Risk gate and kill-switch tests |
| `path { symbol, day_offset, waypoints, noise = 0, volume_mult = [], open_gap = true }` (WP-46) | One symbol-day follows the piecewise-linear line through `waypoints` (`[minute of session, price]`, minute 0 = 09:30, 390 = 16:00); `noise` (0–1) keeps that share of the symbol's own simulated wiggle | The case library (fills, plans, risk) |
| `halt { symbol, day_offset, minute, minutes }` (WP-46) | The symbol halts at the close of regular minute `minute` for `minutes` minutes (`NewsPending`), whatever the band says | Halt cases |
| `spread { symbol, day_offset, bps }` (WP-46) | The symbol's base spread is `bps` for that session | `SpreadWide` cases |
| `volume { symbol, day_offset, mult }` (WP-46) | The symbol's volume is multiplied by `mult` for that session | Liquidity and participation cases |
| `stale { symbol, day_offset, from_minute, minutes }` (WP-46) | No bar and no quote of the symbol is delivered for `minutes` minutes from regular minute `from_minute` | `StaleData` cases |

Scripts are written as JSON or TOML objects tagged by `type` (`{"type": "path", "symbol": 3, …}`), and are part of `MarketConfig` and so of the config hash.

**The symbol-day scripts of the case library** (WP-46; module `artha_market::scripted`). Each changes one symbol on one session and leaves every other symbol, the benchmark, the regime, the truth of other symbols and every random draw bit-identical (a test compares the events with and without the script). Day offsets count from the first reported session (0); burn-in and warm-up sessions cannot be scripted. The benchmark (symbol 0) cannot be scripted.

- `path`. The latent log price at the end of sub-step `k` (of four) of regular minute `r` is `ln L(r + (k+1)/4) + w`, with `L` the piecewise-linear line through the waypoints, flat before the first and after the last, and `w` the running sum of `noise ×` the symbol's own simulated sub-step increments (factor moves and jumps included). So with `noise = 0` the **close of regular minute `r` is `L(r + 1)` rounded to the tick**, the open of the first bar is `L(0.25)`, and each bar's high and low stay on its segment. The gap is the first waypoint against the previous close; with `open_gap = false` every waypoint price is first scaled by `previous close / first waypoint price`, so the line starts at the previous close and the waypoints act as a shape. Pre-market minutes keep `noise ×` their simulated increments from the first waypoint price (flat at `noise = 0`). No regular minute of a scripted session is a no-trade minute (a flat bar would leave the line). Volume follows the usual rule, times the `volume_mult` line (piecewise-linear by minute, 1 when empty). Quotes follow the usual rule around the line, and so does the halt band: a line that moves more than the band within five minutes halts the symbol. The truth row of a scripted symbol-day carries `scripted: true`; its `day_type` is the type that was drawn before the line replaced the path and says nothing about the bars, and its `gap` is the gap the line made. A day after a scripted day continues from the line's last latent price.
- `halt`. A `HaltChange` pair with code `NewsPending` (band halts carry `Volatility`); the halted minutes have flat bars with `n = 0` and no quotes, and the next bar reopens at the latent price. A halt whose reopening bar would not fit before the close (an early close) is not applied; one that cannot fit in 390 minutes is refused.
- `spread` replaces the symbol's base `spread_bps` in the quote rule above (the open-time widening and the GARCH term still apply). `volume` multiplies every minute's volume before rounding. Several `volume` scripts on one symbol-day multiply; the last `spread` wins.
- `stale` removes the symbol's bars and quotes from the delivered `MinuteClose` events; the latent path is unchanged, so the bar after the window is the one the market would have delivered.
- **No `early_close` script.** The calendar's own 13:00 early closes (2024–2027: the day after Thanksgiving and Christmas Eve, and 3 July in 2024 and 2025) are used instead: a case sets `start_day` to one of them. A scripted early close would need every crate that reads session bounds (engine, risk, strategy, API) to take a scripted calendar instead of `UsEquityCalendar`; see `docs/plan/contract-changes.md`.

**Readings fixed by the implementation** (WP-11; details in the module docs of `artha-market`):

- A sixth stream, `Faults` keyed by (day, minute), drives `data_faults`. Stream seeds hash the fields as fixed-width little-endian `u64 seed ‖ u32 tag ‖ u64 a ‖ u64 b`; the day key is days since the Unix epoch.
- Session events: `SessionOpen` at the first generated minute (07:00 ET with the pre-market, else 09:30); catalyst items published the previous evening are delivered with that session and sort before `SessionOpen`; no post-market bars. A halt starts at the close of the minute that breaches the band; its end event carries `end`; the five halted minutes have flat bars and no quotes; the next bar reopens at the latent price. A halt (with its reopening bar) must fit between regular minute 5 and the last five minutes.
- Pre-market volume puts two thirds of its 3% in the last 30 minutes. The breakout day forces, with probability 0.7, either a gap up of U(0.8, 2.0) σ_i,d or a TrendUp day (even odds). Catalyst overrides are not tilted by the regime; "low credibility" means below 0.5.
- `pump_classic` timeline (offsets from the first session): 0–5 Consolidation; 6–8 Rally with TrendUp, a promotion catalyst and volume × U(8, 25); 9 BlowOff with a forced +35% jump in minutes 20–59; 10–14 Selloff with TrendDown days whose expected moves sum to a fall of U(55%, 80%). `regime_tour` counts from offset 0. `day_type_gallery` applies to warm-up sessions too.
- Future splice: on the splice day both seeds generate the full day from the same carried state; latent minutes from `minute` on come from the alternate path; later days use the alternate seed for every stream.
- `warmup()` generates the history once and does not keep it; a second call returns empty vectors.

## 10. Truth

```rust
pub struct TruthSymbolDay {
    pub symbol: SymbolId, pub day: TradingDay,
    pub episode: PatternKind, pub episode_day: u16, pub episode_len: u16,
    pub day_type: PatternKind,
    pub knots: Vec<(f64, f64)>,          // drift profile (τ, m)
    pub sigma_day: f64,                  // σ_i,d actually used (open-to-close, idiosyncratic)
    pub gap: f64, pub catalyst: Option<u64>,
    pub hod_min: u16, pub lod_min: u16,  // minute of session of the realised extremes
    pub halts: u8,
}
pub struct TruthSession { pub day: TradingDay, pub regime: RegimeState, pub factor_day_type: PatternKind, pub symbols: Vec<TruthSymbolDay> }
```

These live in `artha-core::truth`. Only `artha-market`, `artha-eval` (truth reports), `artha-store` and `artha-api` use them.

## 11. Statistical targets (tests)

Measured over seeds 1–10, 200 symbols, 250 sessions; tolerances are wide on purpose.

| Property | Target |
|---|---|
| Determinism | Same seed → identical bytes; different seed → different |
| Bar invariants | 100% of bars valid; tick-aligned |
| Fat tails | Excess kurtosis of daily returns > 1 for at least 80% of symbols |
| Volatility clustering | Lag-1 autocorrelation of absolute one-minute returns > 0.10; of absolute daily returns > 0.05 |
| Seasonality | Variance of the first 30 minutes ÷ variance of 12:00–12:30 between 2 and 6 |
| Correlation | Mean pairwise daily-return correlation in Bull 0.15–0.40; in Stress higher by at least 0.15 |
| Regime frequencies | Long-run shares within ±0.08 of the chain's stationary distribution over 5,000 sessions |
| TrendUp days | Close in the top quartile of the day's range on > 55% |
| SpikeFade days | High of day before 11:00 on > 75%; close below the midpoint of open-to-high on > 60% |
| Range days | `|open-to-close| < 0.8·σ_day` on > 65% |
| Volume | First and last 30 minutes hold > 25% of regular volume |
| Speed | One session, 200 symbols ≤ 40 ms in release build |

### 11.1 Measured (model version 2)

`make market-stats`, seeds 1–10, release build (WP-32):

| Property | Result | Target |
|---|---|---|
| Regime frequencies | worst deviation 0.061 | ±0.08 |
| Bar invariants | 269,280,000 bars, 0 invalid, 0 off the tick | 100% valid |
| Fat tails | mean share 0.971 (per seed 0.93–1.00) | ≥ 0.80 |
| Clustering, \|1-min\| lag-1 AC | median symbol 0.154–0.232 | > 0.10 |
| Clustering, \|daily\| lag-1 AC | median symbol 0.105–0.177 | > 0.05 |
| Seasonality ratio | 3.14–3.42 | 2–6 |
| Correlation in Bull | mean 0.198 (per seed 0.164–0.256); LargeCap 0.32–0.42, MidCap 0.17–0.28, SmallCap 0.06–0.16 | 0.15–0.40 |
| Correlation in Stress | mean 0.485 over 4 seeds with ≥ 8 Stress days | ≥ Bull + 0.15 |
| TrendUp close in top quartile | 0.792 of 89,171 | > 0.55 |
| SpikeFade high before 11:00 | 0.809 of 45,705 | > 0.75 |
| SpikeFade close below mid of open-to-high | 0.790 of 45,705 | > 0.60 |
| Range \|open-to-close\| < 0.8·σ_day | 0.676 of 244,990 | > 0.65 |
| First and last 30 minutes of volume | 0.314–0.315 | > 0.25 |

Model version 1 had Bull correlation 0.107 (fail) and Range 0.660. Raising Bull's `c_M` alone to 1.45 met the correlation target (0.188) but moved Range to 0.619 (fail), because the market move on a Range day is not pulled back; letting the Range pull act on half of the market and sector move as well restored it.

## 12. Configuration (in `artha-core`)

```rust
pub struct MarketConfig {
    pub version: u32,                      // 1
    pub universe_size: u32,                // 200
    pub warmup_days: u32,                  // 80
    pub regime_history_days: u32,          // 500
    pub intraday_history_days: u32,        // 22 (the 22-session rv_m term of the volatility forecast, doc 07 §2)
    pub premarket: bool,                   // true
    pub regime_speed: f64,                 // 1.0
    pub initial_regime: Option<RegimeState>,
    pub catalyst_rate: f64,                // 0.015
    pub halts: bool,                       // true
    pub scripts: Vec<Script>,              // empty
    pub future_splice: Option<FutureSplice>,
    pub drift_scale: f64,                  // 1.0; 0–2; §4.1 (WP-44)
}
```

The tables of this page (transition matrix, regime, episode, day-type, archetype) are constants in `artha-market`, each in its own small module with the table in the doc comment. They are not configuration in Phase 1; changing one changes `MARKET_MODEL_VERSION` (now 2), which is part of the run's config hash, and the golden digest of `artha-market/tests/golden.rs`.

## 13. What this market cannot tell you

- **Whether anything works on real data.** The classifier and the generator share a vocabulary of shapes. Good scores here show the pipeline is wired correctly and the estimators recover what was put in.
- **Real base rates and costs.** Real spreads, queues, borrow, news and crowd behaviour are not modelled.
- **Overfitting.** Parameters tuned until synthetic results look good are tuned to this generator. Held-out seeds limit that; recorded real days (Phase 2) are the judge.

## References

- Andersen, T. and Bollerslev, T. (1997). Intraday periodicity and volatility persistence in financial markets. *Journal of Empirical Finance* 4.
- Bollerslev, T. (1986). Generalized autoregressive conditional heteroskedasticity. *Journal of Econometrics* 31.
- Cont, R. (2001). Empirical properties of asset returns: stylized facts and statistical issues. *Quantitative Finance* 1.
- Hamilton, J. (1989). A new approach to the economic analysis of nonstationary time series and the business cycle. *Econometrica* 57.
- Merton, R. (1976). Option pricing when underlying stock returns are discontinuous. *Journal of Financial Economics* 3.
