# Glossary

Terms a newcomer meets in the console, the reports and the specification, in alphabetical order. Links point to the page with the exact definition.

**Abstention.** A recorded decision by a strategy not to propose a plan although its setup was forming, with a code such as `NegativeEdge` or `NoSetup` and the evidence. See [Concepts](concepts.md#abstentions) and [08 §1](../08-strategies-and-plans.md#1-contract).

**ADV (average daily volume).** The average number of shares, or of dollars (`dollar_adv20`), traded per day over the last 20 sessions. Used by the screener's liquidity rule and the sizing bounds.

**ATR (average true range).** The average size of a bar's range including gaps, a common measure of how much a price moves. `atr_pct` is ATR as a fraction of price. Stops and entry offsets in the playbooks are expressed in ATR. See [06 §2](../06-features-and-screener.md#2-indicator-library).

**Backtest.** The engine run headless and unpaced over many seeds, producing a stored report. See [11 §8](../11-evaluation-and-backtest.md#8-backtest).

**Binding bound.** The smallest of the sizing limits (risk, cash, position cap, liquidity, bucket) that set a plan's quantity. The console shows it in the Plans table. See [09 §4.1](../09-portfolio-and-risk.md#41-size-of-one-plan).

**Bracket order.** An entry order with two children, a stop loss and a take profit, that cancel each other when one fills (one-cancels-other, OCO). See [10 §2](../10-paper-execution.md#2-order-life-cycle).

**Brier score.** The mean squared difference between stated probabilities and outcomes (1 or 0). Lower is better; it is compared with the score of always stating the base rate. See [07 §7.3](../07-siddhi-inference.md#73-scores).

**Bucket.** A time-of-day window with a capital envelope, such as Open (09:30–10:30 ET) or PowerHour (15:00–16:00 ET). A position uses the envelope of the bucket in which its plan was created. See [08 §2](../08-strategies-and-plans.md#2-time-buckets).

**Burn-in.** Sessions at the start of a run that only learn: the pipeline runs and calibration is fitted from shadow plans, but nothing is allocated, gated or filled and equity stays at the starting cash. Default 5 sessions, before the first reported session, and excluded from every trading statistic. Set with `burn_in_sessions` in `POST /runs` or `artha backtest --burn-in-sessions N`; the run's `burn_in` field summarises it ([WP-32](../plan/wp-32-33-follow-ups.md)).

**Calibration status.** The label carried by every probability: `Uncalibrated` (fewer than 20 resolved cases), `Shrunk` (20 to 99) or `Calibrated` (100 or more). See [Concepts](concepts.md#probabilities-and-calibration) and [07 §7.2](../07-siddhi-inference.md#72-map-for-ptarget).

**Candidate.** A symbol that passed the screener's eligibility rules and ranked in the top `max_candidates` of a scan. See [06 §6](../06-features-and-screener.md#6-screener).

**Catalyst item.** A news-like event attached to a symbol in the synthetic market (for example an earnings item or an offering), with a hidden true label. Phase 1 has no real news. See [05 §8](../05-mock-market.md#8-catalysts).

**Configuration hash.** A hash of the full resolved configuration of a run. Results from different hashes are never merged. See [Configuration](configuration.md#how-configuration-is-resolved).

**Day type.** The shape of one symbol's day: TrendUp, TrendDown, SpikeFade, PlungeRecover or Range. The synthetic market draws it as a hidden state; SIDDHI estimates it during the day as a probability for each type. See [05 §4](../05-mock-market.md#4-day-types-and-drift-profiles) and [07 §4](../07-siddhi-inference.md#4-intraday-day-type-hypotheses).

**Deflated Sharpe ratio (DSR).** The probabilistic Sharpe ratio measured against the best Sharpe ratio you would expect by chance after trying `N` configurations. It corrects for picking the best of many attempts. See [11 §4.3](../11-evaluation-and-backtest.md#43-deflated-sharpe-ratio).

**Determinism.** The same configuration and seed produce the same run, byte for byte, at any speed and with any pauses. Checked by hashing the full output stream of two runs. See [02 §3](../02-architecture.md#3-the-kernel).

**Episode.** A multi-day state of one symbol in the synthetic market: Neutral, Rally, Selloff, BlowOff, Bottom or Consolidation. See [05 §3](../05-mock-market.md#3-episodes).

**Evidence.** The inputs, time and versions attached to a candidate, hypothesis, plan or decision, so that it can be inspected afterwards.

**Expectancy.** The average result per trade, in R. Reported with a bootstrap interval. See [11 §4.1](../11-evaluation-and-backtest.md#41-interval-for-expectancy).

**Kernel.** The deterministic core that turns market events into decisions and orders. It has no clock, no input or output and no unseeded randomness. See [02 §3](../02-architecture.md#3-the-kernel).

**Kill switch.** A state that cancels working entry orders, exits positions at market when `flatten_on_kill` is set, and blocks new entries until disarmed. It engages on the drawdown limit, on a broken ledger invariant, or by command. See [09 §5](../09-portfolio-and-risk.md#kill-switch-and-loss-limits).

**MAE and MFE.** Maximum adverse and maximum favourable excursion: the worst and best price a trade reached while open, in R.

**Paper trading.** Trading against a simulated broker with simulated money. In Phase 1 the broker is built in and the market is synthetic.

**Plan.** A conditional trade proposal: entry trigger, stop, target, expiry, time stop and evidence. A plan becomes orders only after sizing and the risk gate. See [08](../08-strategies-and-plans.md).

**Point in time.** A value computed at time *t* uses only data released at or before *t*. A minute bar stamped 09:30 becomes available at 09:31.

**PSR (probabilistic Sharpe ratio).** The probability that the true Sharpe ratio is above a benchmark (zero here), given the sample's length, skewness and kurtosis. See [11 §4.2](../11-evaluation-and-backtest.md#42-probabilistic-sharpe-ratio).

**Pump-pattern risk.** A 0–100 score for price and volume behaviour that resembles a promotion-driven spike. It blocks a symbol at 60 and tags it at 40. It describes a pattern; it is never an accusation. See [06 §6.4](../06-features-and-screener.md#64-pump-pattern-flag-phase-1-subset).

**R and R multiple.** R is a plan's planned loss per share: entry minus stop. A result of +2R means the trade made twice what it risked; −1R means it lost the planned amount. Results are quoted in R so that trades of different sizes compare.

**Regime.** The state of the whole market on a day: Bull, Chop, Bear or Stress. SIDDHI estimates it with a four-state hidden Markov model and reports a probability for each. See [07 §3](../07-siddhi-inference.md#3-market-regime).

**Risk gate.** The 27 deterministic checks between a sized plan (or a manual order) and an order. All checks run every time; one failure rejects. See [09 §5](../09-portfolio-and-risk.md#5-risk-gate).

**Run.** One isolated execution of the engine, paper or backtest, with its own seed, configuration, ledger and results.

**RVOL (relative volume).** Volume so far compared with the usual volume at this time of day. The baseline excludes the current bar.

**Seed.** The number from which the synthetic market is generated. Seeds 1–100 are for development; 1001–1100 are held out for reports.

**Shadow plan.** A well-formed setup that failed only the edge rule or the per-scan cap. It is tracked to an outcome and feeds calibration, but it is never sized, sent to the risk gate or turned into an order, and it reserves no cash. Listed with `GET …/plans?shadow=only`; each carries `shadow_reason` ([WP-32](../plan/wp-32-33-follow-ups.md)).

**Shadow resolution.** Following every proposed plan, funded or not, to its outcome with the same fill rules for one share: `Target`, `Stop`, `Timeout` or `NotEntered`. These outcomes are the cases calibration learns from. See [10 §6](../10-paper-execution.md#6-shadow-resolution).

**Sharpe ratio.** Mean return divided by its standard deviation. Not reported below 30 trades, and always with its sample size.

**Slippage.** The difference between a fill price and the reference price, in basis points; positive when the fill was worse.

**Synthetic market.** The seeded, generated market of Phase 1. It has hidden truth labels and makes no claim to resemble any real market. See [Concepts](concepts.md#what-synthetic-means).

**T+1 settlement.** Sale proceeds settle on the next trading session and cannot be spent before then. The platform models a cash account and always takes this stricter reading. See [09 §1](../09-portfolio-and-risk.md#1-account-model).

**Time stop.** The time at which an open position is closed if neither stop nor target has been reached.

**Truth labels.** The hidden states of the synthetic market (regime, episode, day type and more), written out for scoring and never visible to the kernel. See [05 §10](../05-mock-market.md#10-truth).

**Truth report.** Inference scored against the truth labels: regime accuracy, day-type log loss, lead time. Available only for sessions that have passed. See [11 §5](../11-evaluation-and-backtest.md#5-truth-report-synthetic-runs-only).

**VWAP (volume-weighted average price).** The average price of the session weighted by volume. Several playbooks use the distance from VWAP.

**Warm.** A feature or model is warm once it has the history it needs. Before that, strategies abstain with `NotWarm`.
