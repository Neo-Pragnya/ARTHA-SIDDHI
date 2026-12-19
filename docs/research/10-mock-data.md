# 10 — Mock data

How the platform runs with full capability and no external data. Mock data is not a development convenience here; it is the test bed where detection is proved, because it is the only data that comes with the truth attached.

## 1. Three kinds

| Kind | What it is | Truth known? | Use |
|---|---|---|---|
| **Synthetic scenarios** | Generated price, volume, options and news with a scripted story | Yes — phase boundaries and event times are labels | Detector development, lead-time measurement, regression tests, demos |
| **Recorded replay** | Raw payloads captured from live providers, played back | No (unless labelled afterwards) | Reproducing real days, adapter tests, realistic UI testing |
| **Golden fixtures** | Small hand-checked series | Yes — expected indicator values | Indicator unit tests |

All three sit behind the same provider traits as live data (doc 07 §6). Nothing above the provider layer can tell which is running.

## 2. Virtual clock

Mock and replay run on a virtual clock that all components read through the `Clock` trait.

- Speed from paused to several hundred times real time; single-step by bar.
- Scheduler jobs (daily scan, IV snapshot) fire on virtual time.
- The clock value is part of every API response's metadata so the UI shows the simulated time.
- Deterministic: same seed, same scenario, same speed-independent event order → byte-identical signal output. This is asserted in tests.

## 3. Synthetic price and volume

### Baseline process (a stock with nothing happening)

Per symbol, one-minute bars are generated from:

| Component | Model | Parameters |
|---|---|---|
| Returns | Log-returns with stochastic variance: `σ²_t = ω + α·r²_{t−1} + β·σ²_{t−1}` (volatility clustering), Student-t shocks for fat tails | Base annual volatility by archetype; α ≈ 0.08, β ≈ 0.90 |
| Jumps | Poisson arrivals with normal jump size | Rate and size by archetype |
| Overnight gap | Separate draw from a wider distribution | Scaled to the day's variance |
| Intraday volatility shape | U-shaped multiplier across the session | Higher at open and close |
| Volume | Log-normal around a U-shaped time-of-day profile, positively correlated with absolute return | Average daily volume by archetype |
| Bar construction | Open = previous close (plus gap at the session open); high and low from a simulated intra-bar path so range estimators behave realistically | — |
| Microstructure | Tick-size rounding; wide-spread names skip minutes with no trades | Spread by archetype |
| Sessions | Thin pre-market and after-hours bars | Fraction of regular volume |

### Archetypes

| Archetype | Price | Float | Daily volume | Base volatility | Optionable |
|---|---|---|---|---|---|
| `nano_cap` | $0.50–3 | 2–10M | 100k–1M shares | 90–150% | No |
| `micro_cap` | $2–10 | 8–40M | 200k–2M | 60–100% | Rarely |
| `small_cap_biotech` | $5–30 | 20–80M | 500k–3M | 60–90% | Yes |
| `mid_cap` | $20–120 | 100–500M | 2–10M | 25–45% | Yes |
| `large_cap` | $50–500 | 1B+ | 10M+ | 15–30% | Yes |
| `index_etf` | — | — | very high | 12–20% | Yes |

A default universe is 500 symbols drawn across archetypes, with correlated market and sector factors so breadth and sympathy moves exist.

## 4. Scenario injectors

A scenario overlays a scripted event on a baseline symbol. Each has parameters with random ranges and writes **ground-truth labels**.

| Scenario | Script | What it tests |
|---|---|---|
| `pump_classic` | Quiet compression → promotion items start → 2–4 day ramp with accelerating volume and gaps → blow-off bar → 50–80% collapse over 2–5 days → dilution filing | The full pump lifecycle and every phase transition |
| `pump_intraday` | Pre-market gap on a thin release → vertical open → volatility halts → VWAP loss by midday → close near the low | Intraday detection, halt handling, dump warning timing |
| `pump_slow_grind` | Three weeks of steady gains on rising volume and a press-release stream, no single extreme bar | Detectors that rely too much on single-bar spikes |
| `dilution_dump` | Spike → prospectus supplement mid-spike → immediate reversal | Dilution-event wiring |
| `benign_catalyst` | Credible earnings or regulatory item → gap up → holds, volatility decays | **Negative control**: must not be flagged |
| `buyout` | Jump to near an offer price → volatility collapses, price pins | Negative control |
| `short_squeeze` | High short interest beforehand → ramp with call-skew inversion in options → sharp unwind | Squeeze versus pump discrimination; options footprint |
| `large_cap_earnings` | Implied volatility builds into the date → move → IV crush | Vol Desk: event-implied move, term inversion, crush |
| `vol_squeeze_release` | Long compression with low IV → expansion | `SqueezeLowIv` signal |
| `market_stress` | Market-wide volatility expansion, correlations rise | Regime tagging; premium-selling warnings |
| `reverse_split_artifact` | A reverse split with an unadjusted feed | Adjustment handling — must not produce a spike |
| `data_faults` | Missing bars, duplicate bars, out-of-order timestamps, a provider outage | Ingest robustness |

### Scenario definition

```yaml
name: pump_classic
seed: 7
symbol: { ticker: MOCKA, archetype: nano_cap, float: 6_000_000, price: 0.75 }
timeline:
  - phase: accumulation   days: 10   volume_mult: [1.2, 1.6]    drift_daily: 0.3%
  - phase: promotion      days: 3    news: { kind: promo_release, count: [3, 6] }
                                     social: { mention_mult: [5, 15] }
  - phase: pump           days: 3    drift_daily: [25%, 60%]    volume_mult: [8, 25]
                                     gaps: true   halts: { prob_per_day: 0.6 }
  - phase: distribution   bars: 90   exhaustion_bar: true       volume_mult: [20, 40]
                                     filing: { form: 424B5, at: peak+30m }
  - phase: dump           days: 4    total_decline: [55%, 80%]
  - phase: aftermath      days: 15   filing: { form: S-1, prob: 0.5 }
labels: { emit: phases, peak, first_promo_item, dilution_time }
```

Ranges are sampled from the seed, so one definition produces a family of variations. A scenario library with fixed seeds forms the regression suite; a larger randomised batch forms the evaluation set.

## 5. Synthetic options

Chains are generated from a parametric implied-volatility surface, then priced with the same pricer the platform uses.

```
ATM term structure:  σ_ATM(T) = σ_long + (σ_short − σ_long)·exp(−T/τ) + event_bump(T)
Smile per expiry:    σ(k, T)  = σ_ATM(T) + skew(T)·k + curvature(T)·k²        k = ln(K / F) / sqrt(T)
```

- `σ_short` follows the underlying's simulated realised volatility with a lag, plus a risk premium — so the IV–HV relationship is realistic and VRP signals have something to detect.
- `event_bump` adds variance to expiries after a scheduled earnings date and removes it the day after (IV crush).
- `skew` is negative in `k` for normal equities (puts richer); the `short_squeeze` scenario flips its sign.
- Quotes: mid from the model; spread widens with distance from the money and with the archetype's illiquidity; bid can be zero for far strikes.
- Volume and open interest: concentrated near the money and at round strikes; scenario injectors add unusual volume on chosen contracts.
- Strike ladders and expiry calendars follow listing conventions (weeklies on liquid names, monthlies elsewhere).

Because the generating surface is known, the IV solver and surface interpolation are tested for exact recovery: solve the generated quotes, compare with the parameters.

## 6. Synthetic news and filings

Template-driven, tied to the scenario timeline:

| Item kind | Templates | Fields set |
|---|---|---|
| Promotional release | Theme pivot, vague partnership, "investor awareness" with disclaimer | Promotion lexicon hits; no numbers; several syndication copies |
| Credible catalyst | Earnings with figures; regulatory decision; named-counterparty contract with value | Matching filing emitted alongside |
| Filings | 8-K by item, prospectus supplement, registration, insider forms | Form type, acceptance time |
| Halts | Volatility pause; news pending; information requested | Codes and resume times |
| Social mentions | Hourly counts per symbol with a baseline and scripted bursts | Counts only, no text |
| Background noise | Unrelated items, mislinked tickers, duplicates | Tests dedupe and entity linking |

Items carry their true category and promotional flag as hidden labels, so the classifier (rules or language model) is scored against truth. The language-model labeler has a `MockLabeler` implementation returning the hidden label with configurable error rate, so the full pipeline runs offline.

## 7. Recorded replay

- `Recording<P>` wraps any live provider and appends each raw response or stream message to compressed files under `data/raw/<date>/<provider>/`, with receive timestamps.
- `ReplayProvider` reads those files and re-emits them through the virtual clock, preserving original inter-arrival timing scaled by speed.
- Replay exercises the real adapters' parsing code, so vendor format changes are caught by replaying a known-good day in tests.
- A recorded day can be labelled afterwards (mark the phases by hand in the Lab) and promoted into the evaluation set.

## 8. Golden fixtures

Small CSV files (20–100 bars) with expected outputs for each indicator, computed independently — by hand for the simple ones, and with a reference implementation in another language for the range estimators. Stored with the test code; never regenerated automatically.

## 9. Mock API surface

Mock mode exposes controls that do not exist in live mode (doc 11 §8): list scenarios, start a run with a seed, control the clock, fetch ground-truth labels for a run. The frontend Lab uses these.

The mock providers serve the **same REST and WebSocket contract** as live, so the frontend needs no mock-specific code beyond the Lab screen.

## 10. What mock data cannot tell you

- **Real-world base rates.** Synthetic scenarios show that the detector *can* recognise the pattern and how early. They cannot tell you how many false positives occur per day in the real market. That number comes only from replay and live history.
- **Unmodelled behaviour.** Real schemes vary in ways no generator anticipates. Promote surprising real days into the scenario library as new archetypes.
- **Overfitting risk.** Thresholds tuned until every synthetic scenario scores perfectly are tuned to the generator. Keep a held-out set of randomised seeds, and treat real labelled history as the final judge.
