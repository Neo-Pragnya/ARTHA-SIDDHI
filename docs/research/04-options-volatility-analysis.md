# 04 — Options volatility analysis

How the Vol Desk turns option quotes into volatility measurements, signals, and candidate structures. This is analysis; it does not recommend trades.

## 1. The core idea

An option's price implies a volatility. Comparing that **implied** volatility with what the stock **realises**, and with the option's own history, tells you whether optionality is cheap or expensive. The shape of implied volatility across strikes (skew) and expiries (term structure) tells you where the market's fear or speculation is concentrated.

Every decision in this module follows from four questions:

1. **Level** — is implied volatility high or low versus its own past year?
2. **Premium** — is it high or low versus what the stock actually does?
3. **Shape** — which strikes and expiries are rich?
4. **Reason** — is there a scheduled event that explains it?

## 2. Inputs

| Input | Source | Notes |
|---|---|---|
| Option chain snapshot: bid, ask, last, volume, open interest per contract | Options data provider | Use mid = (bid + ask)/2. Ignore contracts with no bid. |
| Underlying price | Stock feed | Must be time-aligned with the chain snapshot |
| Risk-free rate | Treasury bill yield, daily, free | Interpolate to each expiry |
| Dividends | Reference data | Continuous yield `q` approximation for regular payers |
| Earnings and event dates | Calendar endpoint or filings | Needed for question 4 |

The platform computes implied volatility and Greeks itself rather than trusting vendor values. Reasons: vendor Greeks differ by model and are often delayed or missing on cheap plans; mock mode needs the same code; and a single model keeps history consistent.

## 3. Pricing model and implied volatility

### Black–Scholes–Merton

```
d1 = [ ln(S/K) + (r − q + σ²/2)·T ] / (σ·√T)
d2 = d1 − σ·√T

Call = S·e^(−qT)·N(d1) − K·e^(−rT)·N(d2)
Put  = K·e^(−rT)·N(−d2) − S·e^(−qT)·N(−d1)
```

`T` in years (calendar days / 365), `N` the standard normal CDF, `φ` its density.

### Greeks

| Greek | Call | Put | Meaning |
|---|---|---|---|
| Delta | `e^(−qT)·N(d1)` | `−e^(−qT)·N(−d1)` | Price change per $1 in the stock |
| Gamma | `e^(−qT)·φ(d1) / (S·σ·√T)` | same | Delta change per $1 |
| Vega | `S·e^(−qT)·φ(d1)·√T` | same | Price change per 1.00 of volatility; divide by 100 for one vol point |
| Theta | `−S·e^(−qT)·φ(d1)·σ/(2√T) − r·K·e^(−rT)·N(d2) + q·S·e^(−qT)·N(d1)` | `−S·e^(−qT)·φ(d1)·σ/(2√T) + r·K·e^(−rT)·N(−d2) − q·S·e^(−qT)·N(−d1)` | Per year; divide by 365 for per day |
| Rho | `K·T·e^(−rT)·N(d2)` | `−K·T·e^(−rT)·N(−d2)` | Per 1.00 of rate |

### Solving for implied volatility

1. Reject the quote if mid is below intrinsic value or the spread is wider than 50% of mid.
2. Newton–Raphson from a closed-form starting guess: `σ ← σ − (BS(σ) − mid) / vega`.
3. If vega is tiny or the step leaves `[0.01, 5.0]`, fall back to bisection on that interval.
4. Stop at price error below 1e-6 or 50 iterations; mark the contract "no IV" if it fails.

A later upgrade is a rational-approximation solver, which is faster and more stable for deep out-of-the-money contracts.

### American exercise

US equity options are American-style; Black–Scholes is European. The practical treatment:

- Build the surface from **out-of-the-money options only** (puts below the forward, calls above). Early-exercise premium is negligible there.
- For Greeks on in-the-money contracts and around dividends, use a binomial tree (Cox–Ross–Rubinstein, 100 steps) behind the same `Pricer` trait.

## 4. Surface metrics

### 4.1 At-the-money IV at constant maturity

Listed expiries move one day closer every day, so "front-month IV" is not comparable over time. Interpolate to a fixed horizon in **total variance**:

```
w(T) = σ_ATM(T)² · T
w30  = w(T1) + (w(T2) − w(T1)) · (T30 − T1) / (T2 − T1)       T1 ≤ 30 days ≤ T2
IV30 = sqrt( w30 / T30 )
```

ATM IV per expiry = interpolate IV between the two strikes bracketing the forward price. Compute IV30, IV60, IV90. Skip expiries under 7 days for IV30 (pinning and noise).

### 4.2 IV Rank and IV Percentile

```
IV Rank       = 100 · (IV30 − min(IV30, 252d)) / (max(IV30, 252d) − min(IV30, 252d))
IV Percentile = 100 · (days in last 252 with IV30 < today's IV30) / 252
```

**History problem and its solution.** Both need a year of daily IV30. Cheap data plans rarely include historical implied volatility. So:

- From the first day the platform runs, it stores IV30/60/90, skew and term slope for every optionable symbol on the watch universe, once per day. This table is an asset that grows on its own.
- Until 60 days exist, the UI shows "insufficient history" and substitutes HV percentile as a rough guide, labelled as such.
- If the chosen plan includes historical end-of-day option prices, a one-off backfill job computes the past year.

### 4.3 Volatility risk premium (VRP)

```
VRP        = IV30 − HV20            (Yang–Zhang and close-to-close both shown)
VRP ratio  = IV30 / HV20
```

Implied volatility exceeds subsequent realised volatility most of the time; that is the premium option sellers collect for bearing tail risk. The signal is in the extremes: VRP well above its own history means options are unusually rich; negative VRP means the stock is moving more than options price in.

### 4.4 Skew

```
RR25   = IV(25Δ put) − IV(25Δ call)          risk reversal, same expiry (use ~30 days)
PutSkew = IV(25Δ put) − IV(ATM)
Fly25  = ( IV(25Δ put) + IV(25Δ call) ) / 2 − IV(ATM)      curvature / tail pricing
```

- Positive RR25 is the normal state for equities: downside protection is in demand.
- **Negative RR25 (calls richer than puts)** means speculative call buying. In a small or mid-cap it is a marker of retail frenzy or a squeeze.
- Report each as a z-score against the symbol's own one-year history; absolute levels differ too much between stocks.

### 4.5 Term structure

```
slope = IV30 / IV90
```

- Below 1 (contango): normal; uncertainty grows with time.
- Above 1 (backwardation): a near-term event or stress is priced. Check the calendar.

### 4.6 Expected move

```
1σ move by expiry  = S · IV · sqrt(DTE / 365)
ATM straddle price ≈ 0.8 · S · IV · sqrt(DTE / 365)
```

The straddle price is the market's expected *absolute* move (about 0.8 of one standard deviation). Show both on the chart as bands around the current price.

### 4.7 Earnings-implied move

For the first expiry after an earnings date: `implied move % ≈ ATM straddle / S`. Compare with the average absolute move over the last 8 earnings reactions.

- Implied well above historical average: the event is priced richly.
- Implied below historical: cheap event optionality.
- After the event, front-expiry IV collapses ("IV crush"). Any long-option position held through earnings needs the move to exceed the implied move to profit.

### 4.8 Flow and positioning (secondary)

| Metric | Definition | Caveat |
|---|---|---|
| Put/call volume ratio | Put volume / call volume, today | Direction of trades (bought or sold) is unknown from volume alone |
| Volume / open interest | Contract volume ÷ prior-day open interest; flag > 1 with volume > 5× its 20-day mean | New positioning, but could be opening or closing, hedged or outright |
| Open-interest change | Day-over-day by strike | Only updates overnight |
| Gamma exposure estimate | Σ gamma × open interest × 100 × S, signed by an assumption about who is long | Depends entirely on the assumption that dealers are short calls / long puts. Treat as rough context. |

Trade-level "sweep" detection needs a full options trade feed, which is outside the low-cost tiers. It is listed in the roadmap as optional.

## 5. Liquidity filters

No signal is emitted for a contract or underlying that fails these:

| Filter | Default |
|---|---|
| Bid > 0 | required |
| Spread / mid | ≤ 15% for surface construction; ≤ 10% for any structure shown as a candidate |
| Open interest per leg | ≥ 100 |
| Underlying average option volume | ≥ 500 contracts/day |
| Days to expiry for structure candidates | 14–60 by default |

A structure's theoretical edge is routinely smaller than its bid-ask cost in illiquid chains. The UI shows the round-trip spread cost next to every candidate.

## 6. Signals

Emitted per underlying, with the values that triggered them:

| Signal | Condition (defaults) |
|---|---|
| `IvRich` | IV Percentile > 80 and VRP > max(10 vol points, 80th percentile of own VRP) |
| `IvCheap` | IV Percentile < 20 and VRP ≤ 0 |
| `TermInversion` | slope > 1.05 with no earnings before the 30-day horizon |
| `EventRich` / `EventCheap` | Earnings-implied move > 1.3× or < 0.8× the 8-quarter average absolute move |
| `SkewExtreme` | abs(z-score of RR25) > 2 |
| `CallSkewInversion` | RR25 < 0 for an equity with RVOL > 3 |
| `SqueezeLowIv` | Daily squeeze on (doc 02 §4.4) and IV Percentile < 25 |
| `UnusualVolume` | Volume/OI > 1 and volume > 5× 20-day mean on a contract passing liquidity filters |
| `VolOfVolHigh` | 20-day standard deviation of IV30 changes above its 90th percentile |

## 7. Regime-to-structure map

Given the volatility regime and a directional view, these are the structures consistent with it. The Vol Desk shows this as an explorer with payoff diagrams, breakevens, maximum loss and spread cost. It lists candidates; it does not pick one.

| Volatility regime | View on direction | Consistent structures | Main risk |
|---|---|---|---|
| IV rich, contango, no event | Neutral | Iron condor; short strangle only with strict sizing | Gap through a short strike; short strangle loss is unbounded |
| IV rich | Bullish / bearish | Credit put spread / credit call spread | Full width of the spread if wrong |
| IV rich, front inverted, event ahead | Neutral on the event | Long calendar (short front, long back) | A move larger than implied |
| IV cheap, squeeze on | Expecting a move, direction unknown | Long straddle or strangle | Time decay if expansion is late |
| IV cheap | Bullish / bearish | Long call / put, or debit spread | Premium paid |
| IV cheap, quiet | Neutral | Calendars and diagonals (long vega) | Sharp move away from the strike |
| Steep put skew | Bullish | Put credit spread; risk reversal | Downside gap |
| Call skew inversion (calls rich) | Sceptical of the rally | Call credit spread; put debit spread financed by a short call spread | Squeeze continuation |

Defaults built into the explorer:

- **Defined risk first.** Undefined-risk structures are shown with a warning and never ranked first.
- **Volatility selling carries tail risk by construction.** A high win rate with occasional large losses is the expected profile, not a malfunction.
- **Regime context.** When the market regime tag is `stressed` or `crisis` (doc 02 §8), premium-selling candidates carry an additional warning: single-stock IV is rich because everything is.
- **Position sizing is out of scope**, but maximum loss per contract is always shown.

## 8. Options and pump-pattern stocks

The two modules intersect less often than one would hope, and it matters to say so plainly.

- **Most pump targets have no listed options.** Exchanges list options only on stocks meeting price, float and holder requirements. The symbol page says "not optionable" and the Vol Desk tab is disabled.
- **Where options exist** (larger squeezes and momentum manias), the footprint is distinctive: IV Percentile near 100, call skew inversion, steep backwardation, heavy short-dated call volume. `CallSkewInversion` feeds the pump score's promotion group as a bonus feature.
- **Buying puts into a pump is expensive.** Put prices already include the expected collapse and the cost of borrowing the stock (hard-to-borrow shares push put prices up and call prices down through put–call parity). The stock can fall 40% and a put can still lose money.
- **If the view is bearish**, a put debit spread reduces the volatility paid; maximum loss is the debit. The platform shows the required move to break even next to the implied move.
- **Never short calls naked on a parabolic stock.** The explorer blocks it as a candidate when the pump phase is Pump or Distribution.

## 9. Computation plan

| Step | Cadence | Scope |
|---|---|---|
| Chain snapshot | Every 5–15 min in market hours (plan-dependent); once at close always | Optionable symbols on the watch universe — default cap 100 |
| IV solve and surface metrics | On each snapshot | About 200–1,500 contracts per underlying; microseconds each |
| Daily IV history row | After close | All tracked optionable symbols |
| Signals | On each snapshot | Same scope |
| Structure candidates | On demand, when the user opens the explorer | One underlying |

A full chain solve for 100 underlyings is on the order of 100,000 root-finds — well under a second in Rust on one core. Compute is not the constraint; data access is (doc 09).
