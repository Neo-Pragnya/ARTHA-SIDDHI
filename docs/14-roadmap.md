# 14 — Roadmap

Each phase ends with something usable and an exit criterion that can be checked. A later phase does not start by weakening an earlier gate.

## Phase 1 — synthetic market, paper trading, backtest *(this build)*

Scope in [01 §1](01-vision-and-scope.md); packages in [plan/work-packages.md](plan/work-packages.md); exit = the acceptance list in [13 §6](13-testing-and-gates.md).

**Status (2026-12-20, closing pass [wp-45](plan/reports/wp-45.md)).** Built and merged. A1–A12 and A14 pass; A13 fails on one criterion (null-market check 1, C2: mean R after costs +0.214 on 33 trades, interval containing 0), open for the architect. The open defects and the owner's pending decisions are on the [status board](plan/progress.md).

## Phase 2 — real data and a vendor paper account

| Build | Exit criterion |
|---|---|
| Provider adapters behind `MarketProvider`: free delayed bars first; a recording decorator that writes raw payloads; a replay provider | A recorded real session replays to identical output events |
| Columnar storage for recorded bars | A year of daily bars for the chosen universe loads in seconds |
| Corporate actions, real calendar feed, symbol reference data | A split produces no spike in any feature |
| A broker adapter for a vendor's **paper** account behind `Broker`, in the shell | Orders, fills and balances reconcile after a full session; unknown order states fail closed |
| Usage and cost ledger for providers | No rate-limit violation over a session |
| Fee and settlement rules checked against the broker's current documents | Signed off by the owner |

Decisions to take first: data vendor and tier (see [research/09](research/09-data-sources-and-cost.md); prices there must be re-verified), whether over-the-counter names are in scope, where the process runs when the development machine is off.

## Phase 3 — options analytics and the full pump-pattern radar

Designs exist in [research/03](research/03-pump-and-dump-detection.md) and [research/04](research/04-options-volatility-analysis.md).

| Build | Exit criterion |
|---|---|
| Pricers, implied-volatility solver, surface metrics, IV history | Exact recovery of a synthetic surface's parameters |
| Volatility desk in the console | Payoff, break-evens and maximum loss match hand calculations per structure |
| Promotion and catalyst-gap groups, phase tracker | Every scripted pump flagged before its peak; no negative control above the block level |

## Phase 4 — catalysts and language/vision agents, as evidence only

Design in [research/05](research/05-news-and-catalysts.md) and the agent table of [research/00 §8](research/00-identity.md).

| Build | Exit criterion |
|---|---|
| News pipeline: normalise, dedupe, link, rule classification | Category accuracy ≥ 90% on labelled mock items |
| Agents with schema-constrained outputs, evidence identifiers, token budgets, versioned prompts; no agent holds credentials or can create an order | Ablation on identical cut-offs: numeric only against numeric plus text against numeric plus charts |
| Prompt-injection and cut-off-leak tests | Pass |

## Phase 5 — stronger models and adaptive allocation

The list in [07 §10](07-siddhi-inference.md). Each challenger replaces its baseline only after winning on held-out seeds and on recorded real data, with the number of trials recorded.

## Phase 6 — operations

Deployment to a small server, notifications, monitoring, backup and restore drills, recovery after a restart mid-session.

## Phase 7 — optional live readiness

Outside the present scope. It needs separate authorisation, a compliance and operational review, and its own risk policy. The engine's refusal of the live environment is removed only then, by an explicit and reviewed change.

## Open questions for the owner

1. **Bucket weights.** The source weights sum to 110%. The build uses the normalised fractions and marks them illustrative. Which weights should be approved?
2. **Risk thresholds.** Every default in [09 §6](09-portfolio-and-risk.md) is a starting value. Which should change before results are read seriously?
3. **Overnight and pre-market.** Both are off. Are they wanted in Phase 2, and under which limits?
4. **Short side.** The pattern registry has bearish playbooks. Is simulated shorting wanted, and with what borrow assumptions?
5. **Universe.** Should micro and nano caps stay out of the tradable set permanently (they are generated only so the filters have something to reject)?
6. **Data vendor and broker for Phase 2.**
