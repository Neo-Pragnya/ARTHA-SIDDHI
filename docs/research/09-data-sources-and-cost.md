# 09 — Data sources and cost

Which data the platform needs, where it comes from, and what it costs.

> **Prices and limits below were checked in November 2026, mostly through third-party summaries rather than the vendors' own pricing pages. Several figures disagree between sources. Treat every number as approximate and confirm on the vendor's pricing page before subscribing.** The design does not depend on any one vendor: each is an adapter behind a trait (doc 07 §6).

## 1. What the platform needs

| Need | Used for | Minimum quality |
|---|---|---|
| Daily bars, whole market, one request | Daily scan, susceptibility, baselines | End of day |
| Minute bars for candidates, including pre-market | Intraday anomaly, phase tracking | Full-market volume (consolidated tape); delay acceptable at tier 1 |
| Reference data: float, shares outstanding, market cap, venue, listing date, splits | Susceptibility, float rotation, adjustment | Float is the hard one — often stale or missing |
| Option chain snapshots: bid, ask, volume, open interest | Vol Desk | Delayed or indicative quotes acceptable below tier 2 |
| News headlines tagged by symbol | Catalyst gap | Bundled vendor news is enough |
| Filings, halts, short data | Catalyst, dilution, red flags | Free primary sources |
| Risk-free rate, VIX | Option pricing, regime | Free, daily |

**The one requirement that drives cost: full-market volume.** Relative volume is the core anomaly feature, and it is only meaningful on the consolidated tape. A single-exchange feed sees a few percent of total volume, unevenly, and cannot support RVOL in thin stocks. Free real-time feeds are single-exchange; full-market data is either delayed (cheap or free) or real time (paid).

## 2. Free sources

| Source | Data | Limits and notes |
|---|---|---|
| SEC EDGAR | Filings, company facts, ticker map, full-text search | 10 requests/second fair-access limit; identifying User-Agent required |
| Nasdaq Trader | Trading halts for all US exchanges (RSS) | Poll once a minute |
| FINRA | Daily short-sale volume files; twice-monthly short interest | Files, not an API |
| SEC | Fails-to-deliver data, trading suspensions | Twice-monthly files; list |
| Exchanges | Reg SHO threshold lists | Daily files |
| FRED / US Treasury | Treasury bill yields; daily VIX close | Free API key for FRED |
| Cboe | VIX index history | Published files |
| Newswire RSS feeds | Press releases | Poll politely; respect each feed's terms |

These alone cover the catalyst engine's filings, halts, dilution and red-flag inputs completely.

## 3. Market-data vendors

### Alpaca

| Plan | Price | Includes |
|---|---|---|
| Free (Basic) | $0 | Real-time single-exchange (IEX) data; full-market (SIP) data delayed 15 minutes; indicative options feed; news API. Reported limits: about 200 requests/minute and 30 streaming symbols. |
| Algo Trader Plus | about $99/month | Real-time full-market data, real-time options (OPRA), higher limits (reported up to 10,000 requests/minute, unlimited streaming symbols) |

Notes: free accounts get an error when requesting the most recent 15 minutes of full-market data; requesting the delayed full-market feed explicitly is the documented way to get 15-minute-delayed consolidated data for free. A brokerage account is required but need not be funded.

**Role in this design:** the best-value single vendor. Tier 0 uses the free plan for delayed minute bars, indicative options and news. Tier 2 upgrades the same adapter to real time.

### Massive (formerly Polygon.io — rebranded October 2025; old endpoints still served)

| Plan (stocks) | Price | Includes |
|---|---|---|
| Basic | $0 | End-of-day data, about 5 requests/minute |
| Starter | about $29/month | 15-minute-delayed data, unlimited requests, longer history |
| Developer | about $79–99/month (sources disagree) | Adds trade-level data and more history |
| Advanced | about $199/month | Real time |

Options, indices and currencies are separate subscriptions at similar tiers.

**Role in this design:** the whole-market daily scan. Its grouped-daily endpoint returns every symbol's daily bar for a date in one request — one request a day fits inside the free plan. Starter is the tier-1 choice when unlimited delayed requests and deeper history for backtests are wanted.

### Finnhub

Free tier reported at about 60 requests/minute with US company news, basic fundamentals and an earnings calendar. **Role:** secondary news source and earnings calendar; fallback for reference data.

### Tradier

Brokerage API with option chains; Greeks and implied volatility are supplied through a third party and are not real time. Real-time data terms depend on account type; reports of the pricing vary. **Role:** an alternative options adapter if the primary's options coverage is insufficient. Not required, because the platform computes its own implied volatility and Greeks from quotes.

### Others worth knowing

| Vendor | Note |
|---|---|
| Databento | Usage-based pricing for high-quality historical data. Good for a one-off backtest dataset rather than a subscription. |
| Tiingo, Twelve Data, Alpha Vantage | Low-cost end-of-day and fundamentals APIs. Possible fallbacks for reference data. Free tiers are tight. |
| Dedicated options-analytics vendors | Sell implied-volatility history and flow data. Only needed if you do not want to wait for your own IV history to accumulate. |

### TradingView

Not a data vendor for this purpose (doc 01). Costs: the chart library is free with attribution; webhook alerts require a paid TradingView plan and reportedly two-factor authentication on the account. Optional.

## 4. Data gaps to plan for

| Gap | Impact | Mitigation |
|---|---|---|
| **Over-the-counter stocks** | Many classic penny-stock schemes trade over the counter. Coverage of that market varies by vendor and plan and is often excluded from the cheap tiers. | Version 1 targets exchange-listed micro-caps, where a large share of recent retail-facing schemes have run. Check OTC coverage on the chosen plan; treat OTC as a later, separately costed addition. |
| **Free float** | Needed for float rotation and susceptibility; frequently stale or absent | Take shares outstanding from filings (free, reliable) and float from the vendor's reference endpoint; store the as-of date; fall back to shares outstanding with a penalty; mark the feature stale after 120 days |
| **Historical implied volatility** | IV Rank and Percentile need a year | Record daily from day one (doc 04 §4.2); optional one-off backfill |
| **Pre-market data** | Pumps often start before the open | Confirm the plan includes extended-hours bars; otherwise pre-market features are marked missing |
| **Social data** | Promotion pressure | Limited sources (doc 05 §2); score degrades gracefully |
| **Indicative versus real options quotes** | Indicative quotes are derived and can lag | Acceptable for surface metrics and daily IV history; label structure candidates "indicative pricing" below tier 2 |

## 5. Cost tiers

### Tier 0 — Build and learn: $0/month

| Item | Cost |
|---|---|
| Mock and replay modes | $0 |
| Free primary sources (filings, halts, short data, rates) | $0 |
| Alpaca free plan: delayed full-market bars, indicative options, news | $0 |
| Massive free plan: one grouped-daily request per day | $0 |
| Language model | $0 (rule labeler) |
| Hosting | $0 (local) |

Capability: the complete product on mock data; live end-of-day scanning of the whole market; 15-minute-delayed intraday tracking on a small candidate list within free rate limits; live filings and halts in real time. This is enough to build everything and to validate detection on real history.

### Tier 1 — Delayed live operation: about $35/month

| Item | Cost |
|---|---|
| Massive Stocks Starter (unlimited delayed requests, deeper history) | about $29 |
| Small virtual server, so alerts run when your machine is off | about $5–8 |
| Language model: labels, plus on-demand briefs | about $2–6 |
| Everything in tier 0 | $0 |

Capability: comfortable candidate-list sizes without rate-limit juggling; history for backtests; daily IV history accumulating. Intraday signals are 15 minutes late — fine for end-of-day review and next-day watchlists, too late to act during a fast pump.

### Tier 2 — Real time: about $105–140/month

| Item | Cost |
|---|---|
| Alpaca Algo Trader Plus (real-time full-market stocks and options) | about $99 |
| Server, language model | about $7–14 |
| Optionally keep Massive Starter for history | about $29 |

Capability: phase transitions and dump warnings in real time; real options quotes for the structure explorer.

### Beyond

Trade-level options flow, over-the-counter coverage, or redistribution to other users each move the budget to several hundred dollars a month or more and should be justified by measured value at tier 2.

### Recommended path

Start at tier 0 and stay there until the detectors are built and measured on replay and on free delayed data. Move to tier 1 when you want backtest history and unattended alerts. Move to tier 2 only if delayed signals have proved useful enough that the 15 minutes is the limiting factor.

## 6. How the design keeps cost down

| Technique | Effect |
|---|---|
| Funnel (doc 06 §4) | Paid or rate-limited calls scale with tens of symbols, not thousands |
| One grouped request for the whole market each day | Whole-market coverage for one API call |
| Compute implied volatility and Greeks in-house | No analytics subscription |
| Record IV history from day one | No historical-IV purchase |
| Record live payloads for replay | Every day of operation becomes free test data |
| Embedded storage, single binary | No database or broker hosting |
| Conditional requests and caching on polled feeds | Stays far below fair-access limits |
| Rule labeler first; small model for labels; strong model on demand only | Language-model spend in single dollars |
| Usage ledger with caps | Spend is visible and bounded |
| Vendor-neutral adapters | Free to move when prices change |

## 7. Licensing limits

- **Individual plans are for personal, non-professional use.** Exchanges define "professional" broadly (for example, anyone registered with a securities regulator, or using the data on behalf of a business). Check your status before subscribing.
- **Display and redistribution.** Showing vendor market data to other people — even a few friends through a shared login — is redistribution and generally requires a commercial agreement with per-user exchange fees. This is the largest cost cliff in the whole product. Sharing *derived* values (your scores and signals) is treated more leniently by some agreements but not all; read the terms.
- **Storage.** Vendors generally allow caching for your own use while subscribed. Keep recorded raw payloads private.
- **News.** Display-only for personal use; do not republish text.
- **Free public sources** (filings, regulator data) are public-domain or openly licensed and can be stored and displayed freely.

## 8. Sources consulted

Checked November 2026; the vendor pricing pages themselves are the authority.

- Alpaca market data documentation — https://docs.alpaca.markets/docs/about-market-data-api
- Alpaca data plans — https://alpaca.markets/data
- Massive compared with Alpaca (vendor page) — https://massive.com/compare/massive-vs-alpaca
- Polygon / Massive plans summary — https://apis.io/plans/polygon/polygon-plans-pricing/
- Polygon to Massive rebrand and pricing notes — https://apicostcalc.com/blog/polygon-massive-rebrand-api-pricing.html
- Finnhub cost summary — https://apicostcalc.com/finnhub.html
- Tradier market data documentation — https://docs.tradier.com/docs/market-data
- SEC, accessing EDGAR data — https://www.sec.gov/os/accessing-edgar-data
- Lightweight Charts documentation and licence terms — https://tradingview.github.io/lightweight-charts/docs
