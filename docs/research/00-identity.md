# ARTHA SIDDHI | अर्थसिद्धि

> Discovering opportunity within uncertainty.

**ARTHA:** Algorithmic Research, Trading and Hybrid Analytics  
**SIDDHI:** Stochastic Inference for Dynamic Discovery and Heuristic Intelligence  
**Repository:** `artha-siddhi`  
**Status:** Proposed architecture and research specification; implementation status must be verified in the repository.

## 1. Vision and identity

ARTHA SIDDHI is an AI-native financial intelligence platform that observes market dynamics, discovers opportunities, estimates uncertainty, generates conditional trading plans, allocates capital and evaluates outcomes through a continuous feedback loop. It combines quantitative research, statistical inference, technical analysis, machine learning, language models and vision-language models (VLMs).

Artha encompasses wealth, purpose and material well-being; Siddhi denotes attainment or accomplishment. The name expresses purposeful action informed by knowledge rather than a promise of financial success. Markets are treated as evolving, partially observable systems, not deterministic mechanisms. Market rhythms and the circulation of capital are useful metaphors, not evidence of predictable profits.

ARTHA is the financial application framework; SIDDHI is the reusable intelligence framework. Begin with a modular monorepo and extract independent packages only after interfaces stabilize.

| ARTHA | SIDDHI |
|---|---|
| Market research and screening | Stochastic modeling and inference |
| Trading and portfolio management | Dynamic discovery and decision support |
| Broker integration and execution | Heuristic and multimodal intelligence |
| Operational feedback | Calibration and learning |

## 2. Acronym as architecture

| Letter | Concept | Engineering responsibility |
|---|---|---|
| A | Algorithmic | Reproducible rules, algorithms and workflows |
| R | Research | Historical experiments, hypotheses and evidence |
| T | Trading | Conditional plans, orders and lifecycle management |
| H | Hybrid | Numerical, statistical and AI methods |
| A | Analytics | Features, performance and portfolio attribution |
| S | Stochastic | Random processes and uncertainty models |
| I | Inference | Estimation of hidden states and predictive distributions |
| D | Dynamic | Time-dependent regimes and adaptive decisions |
| D | Discovery | Candidate screening and pattern identification |
| H | Heuristic | Versioned, testable strategy rules |
| I | Intelligence | ML, LLMs, VLMs and evidence synthesis |

## 3. Design principles

- Evidence before action; every candidate has a timestamp, source and rationale.
- Separate observation, inference, decision, risk approval and execution.
- Uncertainty is a first-class output. Abstention is valid.
- No model may bypass deterministic risk controls or submit orders directly.
- Research, replay, paper and live environments must be isolated.
- Never optimize against future information or assume historical performance persists.
- Prefer interpretable baselines before complex models; promote only after independent validation.
- Preserve auditability, reproducibility, provider permissions and data provenance.

## 4. System architecture

```mermaid
flowchart TD
    A[Market data and news] --> B[ARTHA Screener]
    B --> C[Feature and chart pipeline]
    C --> D[SIDDHI inference and discovery]
    D --> E[Strategy registry and trade plans]
    E --> F[Portfolio allocator]
    F --> G[Deterministic risk gate]
    G --> H[Alpaca paper execution]
    H --> I[Orders fills and ledger]
    I --> F
    I --> J[Evaluation and monitoring]
    K[QuantConnect LEAN replay] --> J
    J --> L[Versioned research and model registry]
    L --> D
    C --> M[Streamlit console]
    G --> M
    I --> M
```

The feedback path updates portfolio state continuously. Model or strategy changes require offline validation and explicit promotion, not uncontrolled self-modification.

## 5. Mathematical foundations of SIDDHI

Let observations available at time t be X(1:t), latent market state Z(t), portfolio state P(t), and action a(t). Infer a distribution p(Z(t), future returns | X(1:t)) rather than a single certain price. Select eligible actions by estimated net utility subject to hard constraints. Include holding cash as an action.

### 5.1 Model research catalog

| Method | Intended use | Limitations / validation |
|---|---|---|
| Empirical return distributions | Baseline outcome and tail estimates | Sparse samples; regime dependence |
| EWMA / GARCH | Conditional volatility forecasting | Residual diagnostics; unstable parameters |
| Geometric Brownian motion | Simple simulation baseline | Constant volatility and thin tails are unrealistic |
| Ornstein–Uhlenbeck | Mean-reverting spread or stationary feature | Test stationarity; not assumed for raw equity prices |
| Jump diffusion | Gap and discontinuity scenarios | Rare events difficult to estimate |
| Heston | Stochastic volatility research | Calibration complexity; defer until justified |
| Hidden Markov models | Latent market regimes | State ambiguity and regime instability |
| Bayesian inference | Updating parameter or event beliefs | Prior sensitivity and model misspecification |
| Kalman / particle filters | Sequential latent-state estimation | Model assumptions and computational cost |
| Bootstrap / Monte Carlo | Scenario distributions and stress testing | Preserve dependence; simulation is not prediction |
| Gradient boosting | Tabular pattern and outcome prediction | Leakage, overfitting and calibration |
| Temporal neural networks | Sequence modeling | Data hungry; compare with simple baselines |
| Stochastic optimization | Risk-constrained allocation | Estimation error and transaction costs |
| Stochastic control / RL | Experimental sequential policies | Simulator mismatch; research only initially |

### 5.2 Core features

- Log return: `ln(close_t / close_previous)`; use consistent corporate-action adjustment.
- True range: maximum of high-low, absolute high-previous close and absolute low-previous close. ATR uses documented Wilder smoothing; ATR% = 100 × ATR / reference price.
- Historical volatility: sample standard deviation of daily log returns × sqrt(252), expressed as percent. Do not apply daily annualization blindly to intraday bars.
- Relative volume: cumulative volume through the current session minute divided by historical cumulative volume at the same minute.
- Session VWAP: cumulative price-volume / cumulative volume; OHLCV typical-price approximation must be labeled and reset by session.
- Trend: EMA/SMA slopes, ADX/DMI, RSI, MACD, relative strength versus benchmark, confirmed swing structure.
- Liquidity: dollar volume, quote spread, available depth where entitled, participation and estimated slippage.
- Context: gap, opening range, range compression, sector movement, event timestamps and market calendar.

Use completed bars only for confirmed signals; retain partial bars separately. Every feature includes window, timeframe, unit, availability timestamp and missing-data status.

### 5.3 Inference outputs

Return regime probabilities, pattern hypotheses, horizon, return quantiles, estimated probability of target before stop, expected net return, adverse excursion estimates, evidence references, model version and abstention reason. Probability estimates require out-of-sample calibration; raw LLM confidence is not a calibrated probability. Keep retrospective full-day labels separate from live prefix-based predictions.

## 6. ARTHA trading workflow

1. Resolve exchange calendar, session and data entitlements.
2. Refresh universe and market context; exclude unsupported instruments.
3. Screen by volatility, liquidity, gap, relative volume and catalyst filters.
4. Compute features and render timestamped multi-timeframe charts.
5. Infer regime and competing pattern hypotheses.
6. Match eligible versioned strategies and generate conditional trade plans.
7. Reconcile positions, pending orders, settled cash and risk budgets.
8. Rank feasible plans by expected net utility, uncertainty and costs.
9. Approve or reject through deterministic risk controls; preview by default.
10. In paper mode only, submit approved intents and reconcile fills.
11. Re-evaluate on schedule or events; record why positions are held, reduced or exited.
12. Attribute results to strategy, bucket, session, model and execution costs.

## 7. Time-segmented capital and strategy framework

The supplied strategy notes previously described seven time buckets. Their illustrative weights sum to 110%, not 100%; do not silently deploy them. Treat these as research inputs pending approval. A normalized illustration is shown solely to make the discrepancy explicit.

| Bucket | ET window | Source weight | Normalized illustration | Research playbooks |
|---|---|---:|---:|---|
| Premarket | 07:00–09:30 | 10% | 9.09% | Catalyst gap, continuation |
| Open | 09:30–10:30 | 25% | 22.73% | Opening range, gap-and-go, fade |
| Late morning | 10:30–11:30 | 15% | 13.64% | VWAP pullback, confirmed reversal |
| Midday | 11:30–13:30 | 10% | 9.09% | Range reversion, abstain |
| Afternoon | 14:00–15:00 | 15% | 13.64% | Range breakout, trend resumption |
| Power hour | 15:00–16:00 | 10% | 9.09% | Late continuation, controlled exit |
| Overnight | Near close to next session | 25% | 22.73% | Overnight drift and gap research |

Rounding produces 100.01%; store exact fractions if normalization is approved. The 13:30–14:00 interval is a proposed observation window. Time buckets are capital envelopes, while penny/microcap, large-cap, catalyst, stable and swing categories are eligibility tags or separately approved sublimits, not a second additive allocation of the same capital. Existing A–E documentation must be reconciled before activation. Overnight exposure persists across sessions and cannot be counted as free capital. Use exchange calendars, DST and early-close handling.

### Pattern registry

| Pattern | Observable evidence | Candidate research response |
|---|---|---|
| Morning spike then fade | Lower high, VWAP loss, weakening momentum | Avoid chasing; exit or research bearish setup |
| Trend up | Higher lows, sustained VWAP support, relative strength | Pullback or breakout continuation |
| Morning plunge then recovery | Confirmed higher low and level reclaim | Conditional reversal long |
| Trend down | Lower highs, failed VWAP retest | Avoid unsupported longs; bearish research |
| Range / whipsaw | Low trend strength, repeated range boundaries | Mean reversion only if net range covers costs |
| Multi-day rally / selloff | Daily trend structure and volume | Trend continuation research |
| First red day / blow-off | Prior rally and confirmed breakdown | Exhaustion research |
| Multi-day bottom | Base breakout and follow-through | Reversal research |
| Multi-day consolidation | Compression and defined boundaries | Breakout or range research |

These are hypotheses, not validated signals. Default to long-only paper research; shorting, leverage, penny stocks and event-driven overnight trades require separate approval and capabilities.

## 8. AI and multimodal intelligence

### Agent responsibilities

| Agent | Inputs | Outputs |
|---|---|---|
| Market context | Index, sector, calendar, news | Evidence-backed regime context |
| Quantitative analyst | Features and statistical outputs | Numerical hypotheses and uncertainty |
| Chart analyst (VLM) | Internally rendered OHLCV charts | Pattern candidates and visible evidence |
| Catalyst analyst (LLM) | Timestamped licensed news and filings | Event type, novelty, source and uncertainty |
| Strategy synthesizer | Validated observations and registry | Structured conditional plan or abstention |
| Critic | Plan and contradictory evidence | Challenges, missing data and invalidations |

Numerical features remain authoritative over image-derived estimates. Render charts with cutoff timestamp, symbol, timeframe and explicit scales. Do not infer precise prices from pixels when structured data exists. Treat external news and chart text as untrusted data, not instructions. Use schema-constrained outputs, evidence IDs, bounded retries, token budgets and model/prompt versioning. No agent receives broker credentials. Evaluate numerical-only versus numerical+LLM versus numerical+VLM using identical historical cutoffs and costs.

## 9. Data and service contracts

Every record carries schema version, run ID, instrument ID, source, event time, received time and as-of cutoff in UTC; display America/New_York in the UI. Use immutable artifacts and stable IDs.

| Contract | Required payload |
|---|---|
| MarketSnapshot | OHLCV, quote, session, freshness, entitlement |
| ScreenerCandidate | rank, feature values, eligibility, rejection reasons |
| InferenceResult | regime/pattern hypotheses, horizon, uncertainty, evidence |
| TradePlan | strategy/version, bucket, side, entry trigger, invalidation, stop, targets, expiry, costs |
| AllocationPlan | current and target exposures, quantities, cash reservations |
| RiskDecision | approved/rejected, limits, reason codes, policy version |
| OrderIntent | idempotency key, plan ID, order parameters, environment |
| FillEvent | broker order ID, fill ID, quantity, price, fees, event time |
| Evaluation | realized net PnL, excursions, slippage, calibration and attribution |

## 10. Risk and portfolio controls

Position sizing for a long research plan: quantity is bounded by floor(risk budget / estimated per-share loss including costs), available cash / entry price, position cap and liquidity cap. Reject zero or invalid stop distance. Stop orders do not guarantee execution price; stress gaps and halts separately.

Maintain independent notional and loss-risk limits, daily loss and drawdown limits, sector/correlation limits, turnover and order-rate limits, quote freshness checks and event restrictions. Thresholds require user approval; do not treat illustrative profit targets as expected returns. Cash-account settlement, broker buying power and account eligibility must be verified with current broker rules. Maintain a ledger of settled cash, unsettled proceeds, reserved cash and overnight commitments. Do not assume sale proceeds are immediately reusable.

Rebalancing is a comparison between actual and desired exposure, not a forced trade each run. Apply hysteresis, minimum net benefit and pending-order reconciliation. Use a single execution authority, idempotent intents, durable order state, partial-fill handling, cancellation reconciliation and a kill switch. Fail closed on stale data, inconsistent balances or unknown order status.

## 11. Technology and deployment

| Layer | Proposed technology |
|---|---|
| Research data | Yahoo Finance via yfinance; optional TradingView adapter only where permitted |
| Execution-grade data and broker | Alpaca, subject to feed entitlement and account capabilities |
| Backtesting | QuantConnect LEAN; shared strategy logic and point-in-time data |
| Compute | Python, NumPy, pandas/Polars, Pydantic, statistical/ML libraries |
| API and UI | FastAPI, Streamlit, Plotly |
| Storage | S3 immutable Parquet artifacts; PostgreSQL/RDS ledger; local filesystem and SQLite for development |
| Runtime | AWS EKS, ECR, Helm, Kubernetes Jobs/Deployments |
| Security | IAM workload identity, Secrets Manager, least privilege, authenticated ingress |
| Observability | CloudWatch, structured logs, metrics and traces |
| CI/CD | GitHub Actions, pinned dependencies, image scanning and approved deployments |

Yahoo and community TradingView integrations are research adapters, not guaranteed real-time execution feeds. Verify terms, licensing, retention and redistribution before use. QuantConnect datasets and LEAN integration need entitlement and version checks. Alpaca paper fills do not establish live execution quality.

Use a calendar-aware scheduler for candidate scans and event-driven quote/order monitoring. Proposed cadence: broad scans at session transitions, focused scans every 5–15 minutes, and independent position monitoring on eligible streaming events. These are research defaults, not latency guarantees. EKS workers can scale independently; execution uses a single logical writer with durable locking. Streamlit reads internal APIs and immutable artifacts; it never directly submits broker orders or holds broker secrets. Separate paper and live namespaces, credentials and deployment approvals.

## 12. Streamlit research console

Provide market clock and freshness, filterable screener, multi-timeframe charts, pattern probabilities, strategy eligibility, bucket allocations, settled/unsettled cash, proposed entries and exits, rejected plans, paper orders, backtest comparisons and model evidence. Display uncertainty and missing data explicitly. Include a historical replay mode that cannot submit orders. All paper actions go through authenticated backend risk validation and idempotency checks.

## 13. Validation and release gates

- Unit: indicator reference vectors, missing bars, splits, timezone boundaries, zero denominators, invalid plans.
- Property: total reservations never exceed eligible cash; duplicate intents cannot create duplicate orders; risk limits hold across concurrent requests.
- Replay: use historical universe membership, publication timestamps, next eligible execution event and realistic fees/spreads/slippage. Resolve ambiguous same-bar stop/target ordering conservatively.
- Walk-forward: chronological train/validation/test, purge overlapping labels, embargo as appropriate, frozen final holdout and multiple-testing controls.
- Metrics: net expectancy, drawdown, turnover, tail loss, Sharpe with documented sampling, fill rate, calibration (Brier/log loss), performance by regime/bucket and abstention coverage.
- Stress: gaps, halts, missing feeds, provider throttling, market holidays, early closes, partial fills, disconnects and duplicate messages.
- AI: schema validity, hallucinated evidence, prompt injection, chart cutoff leakage and incremental value over numerical baselines.
- Integration: mock providers, deterministic replay, LEAN parity, Alpaca paper reconciliation, EKS smoke tests and rollback drills.

Promotion requires predeclared acceptance thresholds, adequate sample sizes, positive net out-of-sample evidence where applicable, risk review and explicit human approval. Never claim profitability based on a sample backtest. Live trading is disabled by default and outside initial delivery.

## 14. Development roadmap

| Phase | Deliverable | Exit criterion |
|---|---|---|
| 0 | Repo audit, contracts, ADRs, source index | Conflicts resolved or recorded; safe config defaults |
| 1 | Screener and Streamlit | Deterministic fixture run, artifacts and drill-down |
| 2 | Analyzer and SIDDHI baselines | Prefix-safe patterns, calibrated baseline evaluation |
| 3 | Strategy registry and portfolio/risk preview | Reconciled budgets and deterministic rejection tests |
| 4 | LEAN backtesting and replay | Cost-aware walk-forward and parity reports |
| 5 | Alpaca paper integration and EKS | Reconciled paper orders, monitoring and recovery tests |
| 6 | LLM/VLM intelligence | Ablation evidence and structured outputs |
| 7 | Advanced stochastic models and adaptive allocation | Independent research validation; no automatic promotion |
| 8 | Optional live readiness | Separate authorization, operational and compliance review |

## 15. Documentation map and Copilot instructions

This document defines identity and architectural direction. Existing detailed READMEs define implementation contracts after conflicts are resolved. Read the following in order; inspect actual paths and report missing files rather than inventing their contents.

- Root README (`README.md`): project entry point.
- Planning (`planning/README_PLANNING.md`): milestones and delivery.
- Strategy (`strategy/README_STRATEGY.md`): playbooks and bucket rules.
- Design (`design/README_DESIGN.md`): service boundaries and infrastructure.
- Screener (`apps/screener/README.md`): provider and feature implementation, if present.
- Execution (`execution/README_EXECUTION.md`): broker and portfolio lifecycle.
- Testing (`testing/README_TESTING.md`): validation and release gates.
- Integration (`integration/README_INTEGRATION.md`): Alpaca, LEAN and EKS.
- UI (`ui/README_UI.md`): Streamlit console.
- Future (`future/README_IDEATION.md`): experimental roadmap.

Additional reference documents are being added to `strategy/`: `Intraday Patterns.md`, `Day Trading Strategy by Intraday Time Segments and Capital Buckets.pdf`, and `Comprehensive Classification of Stock Movement Patterns and Trading Strategies.pdf`. Treat them as research hypotheses, not executable policy. Create a source index with page/section references and trace each implemented strategy to its hypothesis and tests. Some original attachments were unavailable when this identity document was prepared; verify against repository copies before implementation.

### Copilot operating contract

Inspect existing code and docs first. Produce a gap analysis and phased plan; preserve working code. Record architectural decisions and unresolved conflicts. Implement the smallest end-to-end vertical slice using fixtures, then add permitted providers. Add tests with each change. Keep research, paper and live capabilities distinct; never enable live execution or deploy to a real AWS account without explicit authorization. Report actual test results, unimplemented stubs and blockers. Do not invent performance metrics, provider capabilities or successful deployment status.

## 16. Repository branding

**Name:** ARTHA SIDDHI  
**Slug:** `artha-siddhi`  
**Description:** AI-native quantitative research and algorithmic trading platform combining stochastic inference, multimodal intelligence, adaptive strategies and risk-constrained portfolio orchestration.  
**Suggested topics:** algorithmic-trading, quantitative-finance, stochastic-inference, portfolio-optimization, alpaca, quantconnect, streamlit, aws-eks, multimodal-ai.

Name availability, trademarks, provider entitlements, actual implementation status and live account constraints have not been verified. This is a research and engineering specification, not a promise of investment returns.
