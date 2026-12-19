# 01 — Vision and scope

ARTHA SIDDHI (अर्थसिद्धि) is a research and paper-trading platform for US equities. It observes a market, screens it, infers what state each candidate is in, proposes conditional trade plans, sizes them against a capital plan, passes them through a deterministic risk gate, executes the approved ones against a simulated broker, and measures the outcome. Every step leaves evidence that can be inspected afterwards.

- **ARTHA** — Algorithmic Research, Trading and Hybrid Analytics: the application (market, screener, strategies, portfolio, risk, execution, evaluation, API, console).
- **SIDDHI** — Stochastic Inference for Dynamic Discovery and Heuristic Intelligence: the reusable intelligence (features, stochastic models, pattern hypotheses, calibration).

The name states an aim, not a promise. Nothing in this project is financial advice, and no result measured on synthetic data says anything about profit in a real market.

## 1. What Phase 1 delivers

A single Rust binary plus a browser console that together run the whole loop on a **synthetic market**:

| Capability | Phase 1 content |
|---|---|
| Market | A seeded synthetic US-equity market with market regimes, multi-day episodes and intraday day types, minute bars, quotes, halts and catalyst items — each with hidden ground-truth labels ([05](05-mock-market.md)) |
| Features | Streaming indicators and a per-symbol feature set, one implementation for every mode ([06](06-features-and-screener.md)) |
| Screener | Eligibility filters, ranking, candidates with rejection reasons ([06](06-features-and-screener.md)) |
| Inference | Volatility forecasts, market-regime probabilities, intraday and multi-day pattern hypotheses, outcome distributions for a plan, calibration ([07](07-siddhi-inference.md)) |
| Strategies | A versioned registry of long-only playbooks that turn evidence into conditional trade plans, tied to time-of-day capital buckets ([08](08-strategies-and-plans.md)) |
| Portfolio and risk | Cash ledger with settlement, bucket envelopes, position sizing, allocation, and a deterministic risk gate with reason codes and a kill switch ([09](09-portfolio-and-risk.md)) |
| Paper execution | A broker simulator: order life cycle, bracket orders, a conservative fill model with spread, impact, partial fills and halts ([10](10-paper-execution.md)) |
| Evaluation | Trade-level and aggregate metrics, attribution, calibration reports, scoring of inference against ground truth, statistical honesty checks ([11](11-evaluation-and-backtest.md)) |
| Backtest | The same engine run headless at full speed over many seeds, with walk-forward calibration ([11](11-evaluation-and-backtest.md)) |
| Console | A dense, keyboard-friendly web console for watching a paper session, inspecting every decision, and comparing runs ([12](12-frontend.md)) |

"Ready" for Phase 1 means: start the binary, open the console, start a paper session on a seeded market, watch candidates → plans → risk decisions → orders → fills → evaluation update in virtual time, pause and step it, then run a multi-seed backtest and read its report.

## 2. What Phase 1 deliberately leaves out

| Left out | Where it goes |
|---|---|
| Any real market data, any broker connection | Phase 2 (adapters behind the provider and broker traits) |
| Live trading | Not in scope. Phase 8, behind separate authorisation |
| Options analytics (implied volatility, surface, structures) | Phase 3; design kept in [research/04](research/04-options-volatility-analysis.md) |
| Full pump-pattern radar with promotion and catalyst-gap groups | Phase 3; Phase 1 ships only the price-and-volume part as an eligibility flag |
| News classification, language-model and vision-model agents | Phase 4; Phase 1 has mock catalyst items with true labels only |
| Short selling, leverage, margin | Later, each behind an explicit policy switch |
| Multi-user accounts, authentication | Later; Phase 1 binds to localhost |
| Cloud deployment | Later; Phase 1 is one local process |

## 3. Decisions

These reconcile the two source documents (the identity document and the earlier volatility-platform design set, kept under [research/](research/README.md)) with the owner's direction for this build. Each is recorded in [adr/README.md](adr/README.md).

| # | Decision | Reason |
|---|---|---|
| D1 | Back end in Rust, one binary, modular workspace | Speed, one deployable file, analytical code that is pure and testable |
| D2 | Front end in the JavaScript ecosystem, served by the binary | One origin, no separate web host; see [12](12-frontend.md) for the stack |
| D3 | The decision engine is a **synchronous, deterministic kernel**; async code exists only at the edges | Backtest, paper and (later) live run the same code path; a run is reproducible byte for byte |
| D4 | Mock first: every outside dependency sits behind a trait with a synthetic implementation | The whole product is buildable and testable at zero cost |
| D5 | Paper broker is built in, not a vendor's paper account | Phase 1 needs no account; the fill model is ours to make conservative and to inspect |
| D6 | SQLite for state; bars are regenerated from the seed, not stored | No database server; columnar files arrive with recorded real data in Phase 2 |
| D7 | Ledger amounts are integers (micro-dollars); analytics are `f64` | Cash invariants can be proved exactly; analytics do not need decimals |
| D8 | Long-only, no overnight holding, minimum price $5 by default | The identity document requires separate approval for the rest; each is a policy switch |
| D9 | Capital buckets use the normalised weights, marked illustrative | The source weights sum to 110%; see [08 §2](08-strategies-and-plans.md) |
| D10 | Interpretable baselines first; a trained model may replace a baseline only after it wins out of sample | Identity document, principle 7 |
| D11 | No model output can place an order; every order passes the risk gate | Identity document, principle 4 |
| D12 | Run environments are isolated by `run_id` and by `Environment`; the engine refuses a live environment | Identity document, principle 5 |

## 4. Principles the code must keep

1. **Evidence before action.** Every candidate, hypothesis, plan and decision carries its inputs, its time and its version.
2. **Point in time only.** A value computed at time *t* uses only data released at or before *t*. Completed bars only for confirmed signals.
3. **Uncertainty is an output.** Probabilities are reported with their calibration status and interval. Abstaining is a valid result and is recorded with a reason.
4. **Separation.** Observation, inference, decision, risk approval and execution are separate components with one-way data flow.
5. **Fail closed.** Stale data, an inconsistent balance or an unknown order state stops new orders.
6. **One implementation.** A formula exists once and is used by every mode.
7. **Determinism.** The same configuration and seed produce the same run.
8. **Honest wording.** Results on synthetic data are labelled as such everywhere they appear.

## 5. Phases

| Phase | Deliverable | Exit criterion |
|---|---|---|
| 1 | Everything in §1 on the synthetic market | The Phase 1 acceptance list in [13 §6](13-testing-and-gates.md) passes |
| 2 | Real data: free delayed bars, recorded replay, a vendor paper-broker adapter | A recorded real day replays to identical signals; paper orders reconcile |
| 3 | Options analytics and the full pump-pattern radar | Surface parameters recovered on synthetic chains; negative controls stay unflagged |
| 4 | Catalyst engine and language/vision agents, as evidence only | Ablation: numeric-only against numeric plus agents on identical cut-offs |
| 5 | Advanced stochastic models and adaptive allocation | Each beats its baseline out of sample before promotion |
| 6 | Deployment, monitoring, recovery drills | Alerts arrive with the development machine off |
| 7 | Optional live readiness | Separate authorisation and review |

Detail is in [14](14-roadmap.md).

## 6. Words used throughout

| Term | Meaning |
|---|---|
| Run | One isolated execution of the engine: a paper session or a backtest, with its own seed, policy, ledger and results |
| Kernel | The deterministic core that turns market events into decisions and orders |
| Bucket | A time-of-day window with a capital envelope |
| Plan | A conditional trade proposal: entry trigger, stop, targets, expiry, evidence |
| Intent | A request to place an order, carrying an idempotency key |
| Gate | The deterministic risk check between a sized plan and an intent |
| Truth | The hidden labels of the synthetic market, never visible to the kernel |
| R | The planned loss per share of a plan; results are often quoted in multiples of R |
