# 02 — Volatility indicators

The reference for every indicator the platform computes: what it measures, the formula, default parameters, how to read it, where the platform uses it, and where it misleads.

Contents: [conventions](#1-conventions) · [quick reference](#2-quick-reference) · [realised volatility](#3-realised-volatility-estimators) · [range and band indicators](#4-range-and-band-indicators) · [normalisation tools](#5-normalisation-tools) · [volume and liquidity companions](#6-volume-and-liquidity-companions) · [implied volatility](#7-implied-volatility-indicators) · [market regime](#8-market-regime) · [recipes](#9-recipes-combining-indicators) · [pitfalls](#10-pitfalls)

---

## 1. Conventions

| Topic | Convention |
|---|---|
| Bar | `O, H, L, C, V` plus `vwap` and trade count when the vendor provides them |
| Return | Log return `r_t = ln(C_t / C_{t-1})` unless stated |
| Annualisation | Multiply a per-bar standard deviation by `sqrt(N)`, where `N` = bars per year. Daily: 252. One-minute regular session: 252 × 390. |
| Volatility units | Annualised, as a decimal (0.45 = 45%) in the API; shown as a percentage in the UI |
| Sessions (US Eastern) | Pre-market 04:00–09:30, regular 09:30–16:00, after-hours 16:00–20:00. Indicators default to regular session; pre-market gets its own volume baseline because pumps often start there. |
| Adjustments | Prices are split-adjusted before any calculation. Reverse splits are common in pump-prone names; an unadjusted series produces a fake 10× "spike". |
| Warm-up | Each indicator declares how many bars it needs. Until then it emits nothing rather than a misleading partial value. |
| Missing bars | Illiquid names skip minutes. A missing minute is treated as zero volume at the previous close for volume baselines, and skipped for return-based estimators. |

---

## 2. Quick reference

| Indicator | Question it answers | Used by |
|---|---|---|
| Close-to-close HV | How volatile has it been, in the standard definition? | Vol Desk (compare with IV) |
| Yang–Zhang HV | Same, using the whole bar and overnight gaps — the default realised-vol number | Vol Desk, Pump Radar |
| Parkinson / Garman–Klass / Rogers–Satchell | Same, cheaper estimators using the bar's range | Building blocks, intraday |
| EWMA volatility | How volatile is it *right now*, weighting recent bars? | Regime change detection |
| ATR / NATR | How far does it move per bar, in price and in percent? | Stops, distance normalisation |
| Bollinger Bands, %B, BandWidth | Is price stretched relative to its own recent volatility? Is volatility compressed or expanding? | Pump Radar, squeeze |
| Keltner Channels | Same idea with ATR instead of standard deviation | Squeeze |
| Squeeze | Is volatility compressed and likely to expand? | Vol Desk (long-vol setups), Pump Radar (watch phase) |
| Donchian width, NR7 | Is the range contracting? | Watch phase |
| Chaikin Volatility | Is the bar range growing quickly? | Expansion confirmation |
| Ulcer Index | How deep and persistent are drawdowns? | Aftermath phase |
| Volatility ratio (short/long HV) | Is volatility expanding relative to its own baseline? | Core anomaly feature |
| Return z-score (and robust z) | How unusual is this move for this stock? | Core anomaly feature |
| HV percentile, volatility cone | Where is realised vol in its own history, by horizon? | Vol Desk |
| RVOL, time-of-day RVOL | Is volume unusual, for this time of day? | Core anomaly feature |
| Float rotation | Has the whole tradeable supply changed hands today? | Pump Radar |
| VWAP distance (in ATRs) | How extended is price from the day's average cost? | Pump and dump phases |
| Amihud illiquidity | How much does price move per dollar traded? | Susceptibility |
| IV, IV Rank, IV Percentile | Is option-implied volatility high or low versus its history? | Vol Desk |
| VRP (IV − HV) | Are options expensive relative to what the stock actually does? | Vol Desk |
| Skew, term structure | Where on the surface is the fear or speculation? | Vol Desk |
| VIX family | What is the market-wide volatility regime? | Context for everything |

---

## 3. Realised volatility estimators

All answer "how volatile has this been over the last `n` bars". They differ in which parts of the bar they use, and therefore in efficiency (how few bars you need for a stable estimate) and in what biases them.

### 3.1 Close-to-close historical volatility (HV)

```
r_i  = ln(C_i / C_{i-1})
σ_cc = sqrt( (1/(n-1)) · Σ (r_i − r̄)² ) · sqrt(N)
```

- **Defaults:** n = 20 (HV20) and n = 60 (HV60), daily.
- **Read:** the textbook number, and the one option traders mean by "historical vol".
- **Weakness:** ignores everything between closes. A stock that swings 30% intraday and closes flat shows zero volatility.

### 3.2 Parkinson (high–low)

```
σ²_P = (1 / (4·ln 2)) · (1/n) · Σ ln(H_i / L_i)²
```

- About 5× more efficient than close-to-close. Assumes no drift and no gaps, so it **understates** volatility when overnight gaps are large.

### 3.3 Garman–Klass

```
σ²_GK = (1/n) · Σ [ 0.5·ln(H_i/L_i)² − (2·ln 2 − 1)·ln(C_i/O_i)² ]
```

- Adds open and close. More efficient again; still blind to overnight gaps and biased by trends.

### 3.4 Rogers–Satchell

```
σ²_RS = (1/n) · Σ [ ln(H_i/C_i)·ln(H_i/O_i) + ln(L_i/C_i)·ln(L_i/O_i) ]
```

- Handles drift (trending prices) correctly. Still blind to gaps. It is the intraday component of Yang–Zhang.

### 3.5 Yang–Zhang — the platform default

```
σ²_o  = variance of overnight returns   ln(O_i / C_{i-1})
σ²_c  = variance of open-to-close returns ln(C_i / O_i)
k     = 0.34 / (1.34 + (n+1)/(n−1))
σ²_YZ = σ²_o + k·σ²_c + (1−k)·σ²_RS
```

- **Defaults:** n = 20 and n = 60, daily.
- **Why default:** it accounts for overnight gaps *and* intraday range *and* drift, and needs the fewest bars for a stable estimate. Pump-prone stocks gap constantly, so the gap term matters.
- **Read:** compare `YZ20` against `YZ60` (volatility ratio, §5.3) and against implied volatility (VRP, §7).

### 3.6 EWMA volatility

```
σ²_t = λ·σ²_{t-1} + (1−λ)·r²_t          λ = 0.94 (daily)
```

- Reacts within a few bars instead of waiting for a window to fill. Use it to detect regime change; use Yang–Zhang for the level.
- No window, so no "ghost effect" when a big day drops out of the window `n` days later.

### 3.7 Intraday realised volatility

```
RV_day = sqrt( Σ r²_j ) over the session's 5-minute returns, annualised by sqrt(252)
```

- The most accurate same-day estimate when minute data is available. Use 5-minute bars, not 1-minute: at very short intervals bid-ask bounce inflates the number, badly so in wide-spread small caps.

### Choosing

| Situation | Use |
|---|---|
| Comparing with implied volatility | Yang–Zhang 20-day, and close-to-close 20-day alongside it because that is the industry convention |
| Detecting a sudden change | EWMA, or the short/long ratio |
| Today's volatility while the session is open | Intraday realised volatility |
| Daily data only, many symbols, cheap | Yang–Zhang |

---

## 4. Range and band indicators

### 4.1 True Range and ATR

```
TR_t  = max( H_t − L_t, |H_t − C_{t-1}|, |L_t − C_{t-1}| )
ATR_t = ( ATR_{t-1}·(n−1) + TR_t ) / n          (Wilder smoothing, seeded with a simple mean)
NATR  = 100 · ATR / C
```

- **Default:** n = 14.
- **Read:** the typical bar movement in price units. NATR makes it comparable across symbols.
- **Platform use:** the unit of distance. "Price is 3.1 ATRs above VWAP" means the same thing for a $2 stock and a $200 stock. Also `TR / ATR` (range expansion): a value above 3 is an unusually wide bar.

### 4.2 Bollinger Bands, %B, BandWidth

```
mid   = SMA(C, 20)
upper = mid + 2·σ          lower = mid − 2·σ        (σ = population std dev of C over 20)
%B        = (C − lower) / (upper − lower)
BandWidth = (upper − lower) / mid
```

- **%B** above 1: price is outside the upper band. One bar outside means little. Several consecutive bars "walking the band" on rising volume is momentum; in a tiny-float stock with no catalyst it is the signature of the pump phase.
- **BandWidth** at a 6-month low: compression. Expansion from compression is the earliest volatility signal the platform has.
- **Pitfall:** bands widen *because* of the spike, so %B falls back toward 1 during a sustained pump even as price keeps rising. Always read with volume.

### 4.3 Keltner Channels

```
mid = EMA(C, 20)        upper/lower = mid ± 1.5 · ATR(20)
```

- Smoother than Bollinger because ATR reacts more slowly than standard deviation.

### 4.4 Squeeze

```
squeeze_on  = BB_upper < KC_upper  AND  BB_lower > KC_lower
squeeze_off = first bar where that stops being true
momentum    = linear-regression slope of ( C − midpoint of (Donchian mid, SMA) ) over 20 bars
```

- **Read:** standard deviation has shrunk inside ATR — volatility is unusually compressed. The release (`squeeze_off`) often precedes a directional expansion; momentum sign suggests direction.
- **Platform use:** in Vol Desk, a squeeze combined with a low IV Rank is the classic long-volatility setup. In Pump Radar, a squeeze release with RVOL > 2 in a susceptible name promotes it to the watch phase.

### 4.5 Donchian width and NR7

```
Donchian width = ( max(H, n) − min(L, n) ) / C          n = 20
NR7            = today's (H − L) is the smallest of the last 7 bars
```

- Simple contraction measures. NR7 followed by a wide bar is a common breakout trigger.

### 4.6 Chaikin Volatility

```
E   = EMA(H − L, 10)
CV  = 100 · (E_t − E_{t-10}) / E_{t-10}
```

- Rate of change of the bar range. A fast rise confirms expansion; a spike followed by decline while price is still high often marks the top.

### 4.7 Ulcer Index

```
D_i = 100 · (C_i − max(C over n)) / max(C over n)
UI  = sqrt( mean(D_i²) )                              n = 14
```

- Measures downside only: depth and duration of drawdown. High and rising after a spike confirms the dump is under way and persistent, rather than a one-bar shakeout.

### 4.8 Relative Volatility Index (RVI)

Like RSI, but applied to a 10-bar standard deviation instead of price change: standard deviation on up-closes versus down-closes, Wilder-smoothed over 14 bars, scaled 0–100.

- **Read:** above 50, volatility is concentrated in up-moves. Used as a confirmation filter, not a trigger.

---

## 5. Normalisation tools

Raw values are not comparable across stocks. These turn "moved a lot" into "moved a lot *for this stock*".

### 5.1 Return z-score

```
z_t = ( r_t − mean(r, 60) ) / std(r, 60)         window excludes bar t
```

- A 6% day is routine for a biotech and a 5-sigma event for a utility. The window must exclude the current bar or the spike dilutes itself.

### 5.2 Robust z-score

```
z_robust = 0.6745 · ( x − median(x, n) ) / MAD(x, n)
```

- Median and median-absolute-deviation instead of mean and standard deviation. Small-cap returns are fat-tailed; one earlier spike inflates the standard deviation and hides the next one. **The platform uses the robust form for anomaly features.**

### 5.3 Volatility ratio

```
VR = σ_YZ(5) / σ_YZ(60)        (or EWMA / σ_YZ(60) for a faster signal)
```

- Above 2: short-term volatility has doubled against the baseline. This is the cleanest single "volatility expansion" number.

### 5.4 HV percentile and the volatility cone

```
HV percentile = share of the last 252 days on which HV20 was below today's HV20
Cone          = for each horizon (10, 20, 60, 120 days): min, 25th, median, 75th, max of HV over 2 years
```

- The cone shows what "normal" realised volatility is at each horizon. Plotting the current implied term structure over the cone shows at a glance whether options price in more or less than the stock has historically delivered.

### 5.5 Volatility of volatility

```
VoV = std( daily change in HV20 or IV30, 20 days )
```

- High when the volatility level itself is unstable. Short-volatility structures are most dangerous when this is high.

---

## 6. Volume and liquidity companions

Volatility without volume is noise in thin stocks. These are not volatility indicators, but no volatility signal on the platform fires without them.

### 6.1 Relative volume (RVOL)

```
RVOL_daily = V_today / mean(V, 20 prior days)

RVOL_tod(t) = cumulative volume today up to time t
              ÷ mean over 20 prior days of cumulative volume up to the same time t
```

- **Time-of-day RVOL is the one that matters intraday.** Volume follows a U-shape through the day; comparing 10:00 volume against a full-day average is meaningless.
- Keep a separate baseline for pre-market.
- Read: > 2 notable, > 5 strong, > 10 extreme.

### 6.2 Dollar volume

`price × volume`. A 20× RVOL on $40,000 of trading is not tradeable and barely meaningful; require a minimum dollar volume (default $500k on the day) before a symbol can become a candidate.

### 6.3 Float rotation

```
rotation = cumulative day volume / free float
```

- Above 1: every freely tradeable share has, on average, changed hands today. Above 2–3 in a micro-cap with no real news is an extreme speculation marker.
- Needs free float, which comes from reference data and is often stale (see doc 09).

### 6.4 VWAP and VWAP distance

```
VWAP = Σ(typical price × volume) / Σ volume      typical = (H + L + C)/3, reset each session
VWAP distance = (C − VWAP) / ATR(14, intraday)
```

- VWAP is the average price paid today. Above it, the average buyer today is in profit; below it, underwater.
- Distance > 3 ATRs: stretched. **Loss of VWAP on heavy volume after a stretched run is the primary dump trigger.**

### 6.5 Amihud illiquidity

```
ILLIQ = mean( |r_d| / dollar_volume_d ) over 20 days
```

- Price impact per dollar. High values mean small money moves the price — a precondition for manipulation.

### 6.6 Spread

`(ask − bid) / mid` when quotes are available. Wide spreads inflate short-interval volatility estimates and make any implied edge untradeable.

---

## 7. Implied volatility indicators

Summarised here; derivations and implementation are in [doc 04](04-options-volatility-analysis.md).

| Indicator | Definition | Read |
|---|---|---|
| IV30 | At-the-money implied volatility interpolated to a constant 30 days | The headline option-implied volatility |
| IV Rank | `(IV − 52w low) / (52w high − 52w low) × 100` | Where IV sits in its one-year range. Distorted by a single past spike. |
| IV Percentile | Share of the last 252 days with IV below today's | Robust alternative to rank. Show both. |
| VRP | `IV30 − HV20` | Positive and large: options are pricing more movement than the stock has delivered |
| Term slope | `IV30 / IV90` | Above 1 (backwardation): near-term event or stress priced in |
| 25-delta skew | `IV(25Δ put) − IV(25Δ call)` | Positive is normal for equities. Negative means calls are bid — speculative demand |
| Expected move | `S · IV · sqrt(DTE/365)` | One-standard-deviation price range by expiry |

---

## 8. Market regime

Single-stock signals mean different things in different market regimes.

| Measure | Read |
|---|---|
| VIX | 30-day implied volatility of the S&P 500. Roughly: below 15 calm, 15–25 normal, above 25 stressed, above 35 crisis. |
| VIX / VIX3M | Above 1: the market's own term structure is inverted — stress. |
| VVIX | Volatility of VIX. High values mean the volatility level is unstable. |
| Breadth of expansion | Share of the universe with volatility ratio > 1.5. A market-wide expansion is a regime; an isolated one is a story. |

The platform stores a daily regime tag (`calm`, `normal`, `stressed`, `crisis`) and attaches it to every signal. Daily VIX values are free from FRED and from Cboe's published history.

---

## 9. Recipes: combining indicators

Each recipe is a rule the detectors implement. Thresholds are defaults, tuned by backtest.

### A. Compression → expansion (earliest warning)
```
BandWidth in lowest 10% of 126 days   OR   squeeze_on for ≥ 6 bars
THEN  volatility ratio > 1.5  AND  RVOL > 2
```
Meaning: quiet stock waking up. In a susceptible name this starts the watch phase.

### B. Abnormal spike
```
robust z(return) > 3   AND   RVOL_tod > 5   AND   TR/ATR > 3   AND   dollar volume > $500k
```
Meaning: a statistically unusual move with real participation.

### C. Overextension
```
%B > 1 for ≥ 3 consecutive bars   AND   VWAP distance > 3 ATR   AND   float rotation > 1
```
Meaning: late-stage, crowded, far from average cost.

### D. Exhaustion / reversal
```
new session high  AND  close in lowest third of bar range  AND  bar volume = session max
THEN  close < VWAP
```
Meaning: buyers absorbed at the top, then average buyer underwater. The dump trigger.

### E. Options: volatility is rich
```
IV Percentile > 80   AND   VRP > 10 vol points   AND   term slope < 1   AND   no earnings within the expiry
```
Meaning: elevated implied volatility without a scheduled reason. Candidate for defined-risk premium selling.

### F. Options: volatility is cheap ahead of expansion
```
IV Percentile < 20   AND   squeeze_on (daily)   AND   VRP ≤ 0
```
Meaning: options underprice a likely expansion. Candidate for long-volatility structures.

---

## 10. Pitfalls

1. **Look-ahead in the window.** Any baseline (mean, standard deviation, average volume) must exclude the bar being evaluated.
2. **Unadjusted reverse splits.** Verify adjustment before trusting any spike in a low-priced stock.
3. **Stale or missing float.** Float rotation is only as good as the float figure. Carry the float's "as-of" date and discount the feature when it is old.
4. **Zero-volume bars.** Ranges of zero break ratio indicators. Guard every division.
5. **One-minute noise.** Bid-ask bounce dominates one-minute returns in wide-spread names. Use 5-minute bars for volatility, 1-minute for volume.
6. **Session mixing.** Pre-market volume is a fraction of regular volume. Separate baselines, or every pre-market print looks like a 50× RVOL.
7. **IV Rank after a spike.** One extreme day sets the 52-week high and compresses every later reading. Always show percentile next to rank.
8. **Annualisation of short samples.** An annualised volatility from 30 minutes of data is a very noisy number. Show it with its sample size.
9. **Survivorship in baselines.** Calibrating thresholds only on stocks that still trade ignores the ones that were delisted after a dump — exactly the cases that matter.
