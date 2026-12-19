# 01 — Product vision

## Problem

A retail trader who watches volatility has three recurring questions and no single tool that answers them together:

1. *This small stock is up 80% on huge volume. Is it a real move or a pump?*
2. *Options on this name look expensive. Expensive relative to what, and what do I do about it?*
3. *Is there news behind this, and is the news credible?*

Charting tools such as TradingView answer "what is price doing". They do not join price behaviour to float, filings, promotion activity and options pricing, and they do not score the combination.

## Users

| User | Needs | Uses |
|---|---|---|
| Solo trader (primary, v1) | Fast triage of unusual movers; avoid getting trapped in pumps; options ideas that match the volatility regime | Scanner, symbol page, alerts |
| Researcher / system builder | Reproducible backtests of detection rules on labelled history | Replay lab, exported features |
| Small private group (later) | Shared watchlists and alerts | Same, with accounts — triggers data-licensing changes (doc 09) |

## What the product does

### Pump Radar
- Scans the whole US listed market daily and a candidate list intraday.
- Gives every candidate a **pump-pattern score (0–100)** with the contributing factors listed.
- Tracks the **phase**: watch → pump → distribution → dump → aftermath.
- Raises **dump warnings** when the reversal pattern or a dilution filing appears.

### Vol Desk
- For optionable symbols: implied volatility level, rank and percentile, realised-versus-implied gap, skew, term structure, expected move.
- A screener over those metrics.
- A regime-to-structure mapping: given the volatility picture and your directional view, which option structures are consistent with it, and what the risks are.

### Catalyst Engine
- Unified timeline per symbol: news, press releases, SEC filings, trading halts, short-interest data.
- Each item classified by catalyst type and credibility.
- A **catalyst gap** flag when a large move has no credible explanation — the single most useful input to pump detection.

### Shared
- Alerts (in-app, plus webhook/email/Telegram later) from user-defined rules over any signal.
- A replay lab that plays a recorded or synthetic day through the full pipeline at any speed.

## What it deliberately does not do (v1)

| Not doing | Reason |
|---|---|
| Place or route orders | Adds broker integration, account risk and compliance work. The signal layer is useful on its own. |
| Tick-by-tick or order-book analysis | Requires expensive feeds. Minute bars and snapshots cover the patterns in scope. |
| Predict price targets | The platform measures regimes and anomalies. It does not forecast prices. |
| Scrape social platforms against their terms | Only sources with usable APIs or feeds are included. |
| Serve data to the public | Market data redistribution needs exchange agreements. |

## Design principles

1. **Explainable before clever.** Every score decomposes into named features with their values. A model nobody can interrogate is not acceptable for a tool whose job is to warn you.
2. **Mock-first.** Every feature works on synthetic data with known ground truth before it touches a paid API.
3. **Same code path live and historical.** Indicators and detectors are pure functions of an event stream; the stream source is the only difference.
4. **Spend narrows with the funnel.** Whole-market work uses the cheapest data; per-symbol expensive work happens only for candidates.
5. **Degrade honestly.** When a data source is missing, the score carries a lower confidence and says which inputs were absent. It does not silently treat missing as zero.

## Success measures

| Measure | Target for v1 |
|---|---|
| Pump detection precision at top 10 daily flags | ≥ 60% on labelled replay scenarios; measured, not assumed, on live history |
| Detection lead time | Flag raised before the peak in ≥ 70% of labelled pumps |
| Indicator correctness | Matches reference values to 1e-8 on golden fixtures |
| Latency, bar arrival to UI update | under 250 ms on a laptop for a 300-symbol watch set |
| Running cost | $0 for build and test; under $40/month for delayed live operation |

## Where TradingView fits

You already use TradingView. VolRadar complements it, it does not replace it:

- **Discretionary charting stays there.** Every symbol page in VolRadar deep-links to the TradingView chart.
- **Its open-source chart library is the chart in this UI** (Lightweight Charts, Apache-2.0, attribution required).
- **Pine Script is the sketchpad.** Prototype an indicator idea there in minutes; implement it in Rust once it earns a place. Built-in TradingView indicator values are a cross-check for the Rust implementations.
- **TradingView alerts can feed VolRadar** through a webhook endpoint, as one more signal source (webhooks need a paid TradingView plan).
- **TradingView is not the data source.** It has no general market-data API and its data cannot be scraped. Data comes from a market-data vendor (doc 09).
