# 03 — Pump-and-dump detection

How the platform recognises pump-pattern behaviour, scores it, tracks its phase and warns of the dump. Indicator definitions are in [doc 02](02-volatility-indicators.md).

## 1. What is being detected

A pump-and-dump is a scheme in which promoters who hold cheap shares create buying interest through misleading promotion, sell into the resulting demand, and leave later buyers holding a collapsing stock. It is securities fraud.

The platform cannot observe intent. It detects **the observable footprint**: a susceptible stock, an abnormal price-and-volume expansion, promotion pressure, and no credible fundamental reason. The output is labelled "pump-pattern risk", never an accusation.

### The lifecycle and its footprint

| Phase | What is happening | Observable footprint |
|---|---|---|
| 1. Accumulation | Insiders and promoters build positions quietly | Mostly invisible. Sometimes a slow volume rise, tight range, share issuance filings. |
| 2. Promotion | Paid newsletters, social posts, chat groups, a stream of upbeat press releases | Mention velocity rises before price; promotional language; press-release cadence jumps |
| 3. Pump | Demand meets a small float | Return z-score and RVOL extreme, band expansion, gaps, volatility halts, float rotates |
| 4. Distribution | Promoters sell into strength | Record volume with upper wicks, failed highs, closes in the low of the range, dilution filings |
| 5. Dump | Supply overwhelms demand | Loss of VWAP on volume, lower highs, −30% to −80% from peak within days |
| 6. Aftermath | Trapped holders, often more dilution | Elevated Ulcer Index, declining volume, offering and reverse-split filings |

The useful warnings are in phases 2–4. By phase 5 the information is no longer worth much.

## 2. Feature groups

Four groups feed the pump score; a fifth feeds the dump warning.

`norm(x; lo, hi) = clamp((x − lo) / (hi − lo), 0, 1)` maps a raw value to 0–1. `lo` is where the feature starts to matter, `hi` where it saturates. All thresholds below are starting defaults to be calibrated by backtest (§7).

### S — Susceptibility (could this stock be pumped?)

Base features (weighted mean; price, float and cap count double):

| Feature | Normalisation | Why |
|---|---|---|
| Price | `1 − norm(price; $1, $10)` | Below $5 is the SEC penny-stock range; low prices attract "it could 10×" buying |
| Free float | `1 − norm(float; 5M, 50M shares)` | Small supply moves on small money |
| Market cap | `1 − norm(cap; $50M, $500M)` | Micro- and nano-caps |
| Illiquidity | `norm(Amihud percentile; 70, 99)` | High price impact per dollar |
| Listing venue | OTC = 1.0; exchange-listed = 0.3 | Lower disclosure and listing standards over the counter |

Aggravators (each adds to the base; their absence does not reduce it):

| Aggravator | Adds | Why |
|---|---|---|
| Listed less than 18 months | up to +0.10, scaled by `1 − norm(days; 30, 540)` | Recently listed small issuers with concentrated holders |
| Reverse split in last 12 months | +0.10 | Common in serial diluters |
| Dilution history | up to +0.10, scaled by `norm(offering filings in 12 months; 1, 5)` | Shelf registrations and at-the-market programmes mean ready supply to sell into a spike |
| Going-concern or delisting notice | +0.10 | Distressed issuers |

`S = min(1, base + aggravators)`.

### A — Price and volume anomaly (is something abnormal happening?)

| Feature | Normalisation |
|---|---|
| Time-of-day RVOL | `norm(RVOL; 2, 10)` |
| Robust return z-score (daily or session) | `norm(z; 2, 6)` |
| 5-day cumulative return | `norm(ret; 30%, 200%)` |
| Volatility ratio (short / 60-day) | `norm(VR; 1.5, 4)` |
| Range expansion `TR / ATR` | `norm(x; 2, 6)` |
| VWAP distance in ATRs | `norm(d; 1, 4)` |
| Float rotation | `norm(rot; 0.5, 3)` |
| Gap from prior close | `norm(gap; 10%, 50%)` |
| Volatility halts today (limit-up) | `norm(count; 1, 3)` |
| Consecutive bars with %B > 1 | `norm(n; 2, 6)` |

`A` = mean of the top 5 available features. Using the top few rather than all avoids diluting a strong signal with features that do not apply (a stock that ramps smoothly has no gap).

### C — Catalyst gap (is there a reason?)

| Situation in the 48 hours before the move | C |
|---|---|
| Credible, material catalyst (earnings, regulatory decision, acquisition, filing with substance) | 0.0 |
| Catalyst exists but is thin (vague partnership, letter of intent, "exploring" a hot theme, no numbers) | 0.6 |
| Only promotional material (paid-promotion disclaimers, investor-awareness releases) | 0.9 |
| Nothing found | 1.0 |

Catalyst classification is described in [doc 05](05-news-and-catalysts.md). A move *with* a thin catalyst is still suspicious: a press release announcing a pivot to whatever theme is fashionable is a classic pump vehicle.

### P — Promotion pressure (is someone pushing it?)

| Feature | Normalisation |
|---|---|
| Mention velocity z-score (posts per hour versus the symbol's own baseline) | `norm(z; 2, 8)` |
| Promotional-language score of recent items (0–1) | direct |
| Press releases in the last 10 days versus the prior 90-day rate | `norm(ratio; 2, 6)` |
| Paid-promotion disclosure detected | 0 or 1 |
| Exchange "additional information requested" halt, or regulator suspension | 1 (and forces score to at least 90) |

`P` = mean of available features. This group has the weakest data coverage at low cost; see §6 on missing inputs.

### D — Distribution and dump signals

| Signal | Condition |
|---|---|
| Exhaustion bar | New session high, close in lowest third of the bar's range, bar volume is the session maximum |
| Upper-wick dominance | `(H − max(O, C)) / (H − L) > 0.6` on a daily bar with RVOL > 5 |
| VWAP loss | Close below VWAP on a 5-minute bar with above-average volume, after VWAP distance had exceeded 3 ATRs |
| Lower high | A failed retest of the session high followed by a break of the prior swing low |
| Failed halt resumption | Price reopens after a volatility halt and breaks the pre-halt low |
| Dilution filing | Prospectus supplement, registration going effective, or an offering announcement during phases 3–4 |
| Insider selling notice | Proposed-sale or insider-transaction filing during phases 3–4 |
| Momentum divergence | Price makes a new high while RVOL and Chaikin Volatility decline |

## 3. The pump score

```
G(S)      = 0.25 + 0.75·S                       susceptibility gate
core      = 0.45·A + 0.30·P + 0.25·C
PumpScore = 100 · G(S) · core
```

- **Why a gate and not a sum:** a large, liquid company spiking on earnings has a high anomaly score and must not be flagged. Multiplying by susceptibility suppresses it; adding would not.
- **Bands:** 0–39 none · 40–59 watch · 60–79 elevated · 80–100 high.
- **Output always includes the decomposition:** each group value, each feature's raw and normalised value, and which inputs were missing.

### Worked example — flagged

Nasdaq-listed stock at $1.80, 6M float, $14M market cap, three offering filings in the past year. Up 140% in five days.

| Group | Inputs | Value |
|---|---|---|
| S | base: price 0.91, float 0.98, cap 1.00 (each ×2), illiquidity 0.90, venue 0.30 → 0.87; dilution aggravator +0.05 | 0.92 |
| A | RVOL 14 → 1.00; z 5.2 → 0.80; 5-day +140% → 0.65; VWAP dist 3.1 → 0.70; rotation 2.2 → 0.68 | 0.77 |
| P | mention z 6 → 0.67; promo language 0.80 | 0.73 |
| C | no filing, no credible news in 48 h | 1.00 |

```
G(S)  = 0.25 + 0.75·0.92 = 0.94
core  = 0.45·0.77 + 0.30·0.73 + 0.25·1.00 = 0.82
Score = 100 · 0.94 · 0.82 ≈ 77   → elevated
```

### Worked example — correctly ignored

$90B company, up 14% on earnings with RVOL 6.

```
S = 0.05 → G = 0.29      A = 0.50      P = 0.20      C = 0.00
core  = 0.225 + 0.06 + 0 = 0.285
Score = 100 · 0.29 · 0.285 ≈ 8   → none
```

## 4. The dump warning

```
DumpRisk = 100 · min(1, (weighted count of active D signals) / 3) · norm(peak PumpScore; 40, 80)
```

Weights: dilution filing 1.5, VWAP loss 1.0, exhaustion bar 1.0, failed halt resumption 1.0, others 0.5. The second factor means dump signals only count for a symbol that was actually in a pump pattern — a normal stock losing VWAP is not a dump.

## 5. Phase tracker

A per-symbol state machine. Phases give the UI a stable label and stop alerts from re-firing on every bar.

```
            S ≥ 0.5 and recipe A (compression → expansion) or PumpScore ≥ 40
 DORMANT ───────────────────────────────────────────────────────────────────▶ WATCH
    ▲                                                                           │
    │ 20 trading days, score < 30                        PumpScore ≥ 60 and    │
    │                                                    price above VWAP       ▼
 AFTERMATH ◀────────────── DUMP ◀────────────── DISTRIBUTION ◀────────────── PUMP
              3 sessions     DumpRisk ≥ 60 and       2+ D signals while
              no new low     −30% from peak          price within 15% of peak
```

| Transition | Rule |
|---|---|
| Watch → Dormant | Score below 30 for 5 sessions |
| Pump → Watch | Score falls below 50 without any D signal (the move faded quietly) |
| Any → Pump | Regulator suspension or "information requested" halt forces Pump with score ≥ 90 |
| Hysteresis | Entry threshold is 10 points above exit threshold for every phase, to stop flapping |

Each transition emits a signal event with the evidence that caused it; alerts subscribe to transitions, not to raw scores.

## 6. Missing inputs and confidence

Low-cost data means some inputs are often absent (float unknown, no social data, options not listed).

- A missing feature is **excluded and the remaining weights are renormalised**. It is never treated as zero.
- Each score carries `confidence = (weight of features present) / (total weight)`.
- If the whole P group is missing, the UI shows "promotion data unavailable" and the score is capped at 85 — without promotion evidence, "high" needs corroboration.
- Below confidence 0.5 the score is shown greyed and cannot trigger alerts.

## 7. Evaluation

A detector that has not been measured is an opinion.

### Labels

| Source | Use |
|---|---|
| Synthetic scenarios with known phase boundaries ([doc 10](10-mock-data.md)) | Unit-level correctness, lead-time measurement, regression tests |
| Regulator trading suspensions and enforcement releases naming manipulated tickers | High-quality positive labels, few in number |
| Heuristic labels on history: rise ≥ 100% within 5 sessions, then fall ≥ 50% from peak within 10, in a stock under $10 with float under 50M | Many labels, noisy; includes genuine failed catalysts |
| Negative controls: large moves with confirmed material catalysts that held | Measures false positives |

### Metrics

| Metric | Why |
|---|---|
| Precision at top 10 per day | You will only look at the top of the list |
| Recall on labelled pumps | What is being missed |
| Lead time: bars between first "elevated" flag and the peak | A flag after the peak is useless |
| Dump-warning lead: time between warning and −30% | Same, for the exit signal |
| Precision–recall curve across thresholds | Chooses the alert threshold deliberately |

### Hygiene
- Walk-forward: tune on one period, measure on a later one.
- Point-in-time data: a filing counts from its acceptance timestamp, a float figure from its publication date.
- Include delisted symbols.
- Report results per market regime.

### From rules to a model

The weighted score is version 1. Once a few hundred labelled cases exist, train a gradient-boosted classifier on the same normalised features and compare it with the rule score on held-out data. Keep the rule score as the explanation layer and as a fallback; ship the model only if it clearly wins. Feature attributions from the model must be shown the same way the rule decomposition is.

## 8. Known false positives

| Looks like a pump | How to tell it apart |
|---|---|
| Genuine binary catalyst in a small biotech | Credible catalyst present (C = 0); regulatory or trial source verifiable |
| Short squeeze | High short interest and borrow cost beforehand; often has listed options with call-heavy flow |
| Buyout or tender offer | Price pins near the offer price with *falling* volatility after the first bar |
| Index inclusion or uplisting | Dated, verifiable event; volume concentrated near the close |
| Sympathy move | Sector peers move together; breadth is the tell |
| Legitimate small company winning a real contract | Named counterparty, figures, a filing rather than only a press release |

The score will still flag some of these. That is acceptable: the purpose is to make you look, and the decomposition tells you why.

## 9. Scan cadence and cost

| Cadence | Scope | Data | Work |
|---|---|---|---|
| Daily, after close | Whole market (about 10,000 symbols) | One grouped daily-bars call | Susceptibility, daily anomaly features, candidate list of 100–300 symbols |
| Every minute, market hours | Candidates only | Minute bars for candidates | Intraday anomaly, phase transitions, dump signals |
| On candidate promotion | Each new candidate | News, filings, halts, mention counts | Catalyst and promotion groups |
| On "elevated" or higher | A handful per day | Language model call on collected text | Catalyst credibility label and a short brief |

This funnel is why whole-market coverage is affordable: the expensive lookups happen for perhaps 20–50 symbols a day.

## 10. Using the output responsibly

- The intended use is **avoidance**: do not chase a stock in an elevated pump pattern, and exit if you are in one when distribution signals appear.
- Shorting pumps is hazardous: shares are hard or impossible to borrow, borrow fees are extreme, and a stock that is up 200% can go up 600% before it collapses. Losses on a short are unbounded.
- Most pump targets have no listed options. Where they do, puts are priced for the collapse (see [doc 04 §8](04-options-volatility-analysis.md)).
- Never use the platform's output to promote a stock in either direction.
