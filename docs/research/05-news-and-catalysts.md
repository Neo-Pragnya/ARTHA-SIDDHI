# 05 — News and catalysts

How the platform sources news and filings, links them to symbols, classifies them, and produces the two inputs detection needs: the **catalyst gap** and **promotion pressure**.

## 1. What this engine must answer

For a symbol that just moved:

1. Is there a credible, material reason? → catalyst gap `C` (doc 03 §2)
2. Is someone promoting it? → promotion pressure `P`
3. Is supply about to hit the market? → dilution flags for the dump warning
4. What should a human read first? → a ranked timeline and an optional short brief

## 2. Sources

Ordered by value per dollar. Everything in the first table is free.

### Primary sources (authoritative, free)

| Source | What it gives | Access | Why it matters |
|---|---|---|---|
| SEC EDGAR filings | Every company filing with acceptance timestamps | JSON submissions API per company; "latest filings" Atom feed; full-text search (2001 onward) | The ground truth for material events and dilution. Fair-access limit of 10 requests/second; requests must send a User-Agent identifying the caller. |
| SEC ticker–CIK map | Symbol ↔ company identifier | One JSON file, refreshed daily | Entity linking |
| Exchange trading halts | Halt time, resume time, reason code | Nasdaq Trader halts RSS feed (covers all US exchanges) | Volatility halts count toward anomaly; "news pending" explains moves; "additional information requested" is a major red flag |
| SEC trading suspensions | Regulator-ordered suspensions | Published list / feed | The strongest positive label that exists |
| FINRA short-sale volume | Daily short volume per symbol | Daily files | Squeeze versus pump context |
| FINRA short interest | Shares short, twice monthly | Published files | Same |
| SEC fails-to-deliver | Settlement failures, twice monthly | Published files | Persistent fails accompany heavily shorted or manipulated names |
| Reg SHO threshold lists | Securities with persistent fails | Daily, per exchange | Same |

The caller-identifying User-Agent for EDGAR is a configuration value supplied at deploy time; it is never hard-coded.

### Press releases and news (free or bundled)

| Source | What it gives | Access |
|---|---|---|
| Newswire feeds (the major press-release distributors) | Company press releases minutes after issue | Public RSS feeds, filterable by category |
| News endpoint bundled with the market-data vendor | Headlines and summaries tagged by ticker | Included in most data plans, including free ones (doc 09) |
| Finnhub company news | Per-symbol headlines | Free tier, rate-limited |

Press releases matter more than journalism here: small-cap pumps run on company-issued releases, and journalists rarely cover those stocks at all.

### Social and promotion signals (limited at low cost)

| Source | Reality |
|---|---|
| Reddit | Official API with a free tier for personal use; rate-limited; terms restrict commercial use. Usable for mention counts on a short candidate list. |
| StockTwits | Public symbol streams have been readable without a key historically; API registration has been restricted. Treat as best-effort. |
| X | Paid API, priced beyond the low-cost tiers. Excluded from v1. |
| Telegram / Discord groups | Where much of modern promotion happens. No compliant bulk access. Excluded. |
| Stock-promotion newsletters | Emails with legally required paid-promotion disclaimers. A dedicated inbox subscribed to known promoters, parsed for tickers, is a cheap and surprisingly direct signal. Roadmap item. |

**Honest position:** promotion pressure is the weakest-covered feature group at low cost. The design compensates in three ways: mention *velocity* on a small candidate list is cheap even on restricted APIs; promotional *language* in press releases is fully observable; and the score renormalises with reduced confidence when the group is missing (doc 03 §6).

## 3. Pipeline

```
 sources ──▶ fetch ──▶ normalise ──▶ dedupe ──▶ link to symbols ──▶ classify ──▶ score ──▶ store ──▶ publish
            (polite,   (one item    (URL +      (tickers, CIK,      (rules →     (credibility,     (SQLite)   (event bus
             cached,    schema)      title       cashtags)           optional     materiality,                 → detectors,
             ETag)                   simhash)                        LLM)         promo)                        UI)
```

### 3.1 Fetch
- One async task per source with its own rate limiter and schedule (EDGAR latest-filings feed every 60 s in market hours; newswire feeds every 60–120 s; per-symbol lookups only for candidates).
- Conditional requests (`ETag`, `If-Modified-Since`) and a response cache, so polling costs little.
- **Two modes:** *broad* feeds are always on (filings, halts, newswires); *targeted* lookups run when a symbol becomes a candidate, and backfill its last 10 days.

### 3.2 Normalise

```
NewsItem {
  id, source, source_kind: filing | press_release | news | social | halt,
  url, title, body_text (if licensed to store), published_at, fetched_at,
  symbols: [{symbol, confidence}], category, credibility, materiality,
  promo_score, sentiment, llm: {label, rationale}?  }
```

Store publication time *and* fetch time. Backtests must use the time the platform could have known, not the time printed on the item.

### 3.3 Dedupe
The same release appears on several wires and aggregators. Canonicalise the URL, then compare a 64-bit simhash of the normalised title; Hamming distance ≤ 3 within 24 hours is a duplicate. Keep the earliest; record the others as additional sources (wide syndication is itself a promotion signal).

### 3.4 Link to symbols
1. Structured tags from the source (vendor news, EDGAR CIK) — confidence 1.0.
2. Exchange-prefixed tickers in release text, e.g. `(NASDAQ: ABCD)` — 0.95.
3. Cashtags `$ABCD` — 0.8.
4. Company-name match against the ticker map — 0.6, and only for names longer than one common word.

Bare uppercase words are never treated as tickers; too many are English words.

### 3.5 Classify — rules first

**Filings** classify deterministically by form type:

| Form | Meaning for this platform | Flag |
|---|---|---|
| 8-K item 2.02 | Earnings results | Catalyst: material |
| 8-K item 1.01 | Material agreement | Catalyst: material if counterparty and terms are named |
| 8-K item 3.02 | Unregistered sale of shares | **Dilution** |
| 8-K item 3.01 | Delisting or listing-deficiency notice | Susceptibility |
| 8-K item 5.03 | Charter amendment — often a reverse split | Susceptibility |
| 8-K items 4.01, 4.02 | Auditor change; prior financials unreliable | Red flag |
| 8-K items 7.01, 8.01 | Disclosure / other events | Needs text classification |
| S-1, S-3, F-1, F-3 | Registration of shares for sale | **Dilution (pending)** |
| 424B prospectus supplements | Shares actually being sold | **Dilution (active)** |
| EFFECT | Registration became effective | **Dilution (armed)** |
| Form 4 | Insider transaction | Insider sell during a spike → dump signal |
| Form 144 | Notice of proposed sale of restricted shares | Dump signal |
| Schedule 13D / 13G | Large holder position change | Context |
| NT 10-K / NT 10-Q | Late filing notice | Red flag |
| 10-K with going-concern language | Auditor doubts survival | Susceptibility |
| 6-K | Foreign issuer current report | Needs text classification |

**Text items** go through a keyword and pattern classifier into this taxonomy:

`earnings` · `guidance` · `merger_acquisition` · `regulatory_decision` (drug approvals, trial data) · `contract_partnership` · `offering_dilution` · `reverse_split` · `listing_compliance` · `insider` · `analyst` · `legal` · `theme_pivot` · `paid_promotion` · `halt` · `other`

### 3.6 Score

| Score | How |
|---|---|
| **Credibility** (0–1) | By source kind: filing 1.0; established news outlet 0.8; company press release 0.5; aggregator blog 0.3; social post 0.1 |
| **Materiality** (0–1) | Category base (earnings 0.9, acquisition 0.9, regulatory decision 0.9, contract 0.5, theme pivot 0.2) adjusted by specificity: named counterparty, dollar figures, dates and a matching filing raise it; "exploring", "letter of intent", "up to", "potential" lower it |
| **Promotion score** (0–1) | Lexicon and pattern features, below |

**Promotion features:**

- Paid-promotion disclaimer patterns ("has been compensated", "paid advertisement", "investor awareness").
- Urgency and upside language ("explosive", "next big", "don't miss", price targets many multiples above the market).
- Theme stuffing: several fashionable themes in one release from a company with no history in them.
- No numbers: a release with no revenue, contract value, or date.
- Cadence: releases in the last 10 days versus the company's own 90-day rate.
- Syndication breadth: the same text across many low-quality sites.

**Catalyst gap for a move at time `t`:**

```
best = max over items in [t − 48h, t] of ( credibility × materiality × link confidence )
C    = 1 − best            then mapped to the four bands in doc 03 §2
```

If every item in the window has promotion score above 0.7, `C` is floored at 0.9: the only "news" is promotion.

## 4. Language model: where, and how little

Rules handle filings completely and most text adequately. A language model is used for two narrow jobs, only on symbols already flagged:

| Job | When | Model | Volume |
|---|---|---|---|
| **Label** an ambiguous text item: category, materiality, promotional or not, one-sentence rationale | Item is linked to a candidate symbol and the rule classifier's confidence is low | Small, fast model — Claude Haiku 5.5 (`claude-haiku-5-5`) | Tens to low hundreds per day |
| **Brief**: summarise the evidence for a flagged symbol in five lines | On demand, when the user clicks "Explain" on a signal | Strong model — Claude Opus 5.5 (`claude-opus-5-5`) | A few per day |

Rules of use:

- **The model never produces or adjusts the numeric score.** It returns labels that feed the same scoring formulas as rule output. The pipeline stays deterministic and testable; with the model switched off, everything still works with rule labels.
- **Structured output only.** The labelling call returns JSON constrained to a fixed schema (category enum, materiality 0–1, promo boolean, rationale string).
- **News text is untrusted input.** A promotional release can contain text addressed to an AI reader. The labelling call has no tools, cannot take actions, and its output is validated against the schema; item text is passed as data, clearly delimited from instructions.
- **Cost controls:** identical system prompt on every call so it can be prompt-cached once it is long enough to qualify; non-urgent labels go through the batch interface at half price; a daily spend cap in configuration; results cached by content hash so a syndicated release is labelled once.
- **Integration:** there is no official Rust SDK, so the backend calls the HTTP Messages API directly with `reqwest`, behind a `TextLabeler` trait whose other implementations are `RuleLabeler` and `MockLabeler`.

**Cost estimate** (list prices at the time of writing: Haiku 5.5 $0.10 in / $0.50 out per million tokens; Opus 5.5 $4 / $20):

| Job | Daily volume | Tokens per call (in / out) | Daily | Monthly |
|---|---|---|---|---|
| Labels | 300 | 1,500 / 200 | about $0.08 | about $2 |
| Briefs, on demand | 5 | 6,000 / 800 | about $0.20 | about $4 |

Generating a brief automatically for every alert instead of on demand would be several times the brief cost for little benefit. On-demand is the default. Running the brief on the small model as well cuts that line to cents; that is a quality-versus-cost choice to make after seeing both outputs side by side.

A local sentiment model (a finance-tuned BERT run through ONNX Runtime) is a zero-marginal-cost alternative for sentiment only. It does not replace the labelling job, which needs category and materiality judgement.

## 5. Outputs to the rest of the system

| Output | Consumer |
|---|---|
| `CatalystAssessment { symbol, window, best_item, C, band }` | Pump score |
| `PromotionAssessment { symbol, mention_z, promo_score, pr_cadence_ratio, disclosures }` | Pump score |
| `DilutionEvent { symbol, form, stage: pending | armed | active }` | Dump warning, susceptibility |
| `HaltEvent { symbol, code, halted_at, resumed_at }` | Anomaly features, phase tracker |
| Symbol timeline | UI |
| Short-interest and short-volume series | UI context; squeeze-versus-pump discrimination |

## 6. Storage and licensing notes

- Store headline, URL, timestamps, classification and scores for everything. Store full body text only where the source's terms allow it (filings: yes, public domain; vendor news: usually summary only).
- Retain raw fetched payloads for 30 days in compressed files for replay and debugging, then keep only the normalised rows.
- Vendor news is licensed for personal display, like market data. Do not republish.

## 7. Mock mode

The mock news provider emits items from templates tied to the scenario timeline (doc 10): a pump scenario generates a burst of promotional releases and social mentions before the price move and a dilution filing near the peak; a benign-catalyst scenario generates one credible earnings item. Because the scenario knows the truth, the classifier and the catalyst-gap logic are tested against labelled data without any external call.
