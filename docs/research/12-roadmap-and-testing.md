# 12 — Roadmap and testing

Build order, with an exit criterion for each phase, the test strategy, and the questions still open.

## 1. Build phases

Each phase ends with something usable. Phases 0–3 need no paid data.

### Phase 0 — Skeleton on mock data

| Build | Exit criterion |
|---|---|
| Workspace, core types, `Clock`, event definitions | — |
| Baseline synthetic generator for one archetype; mock market provider | Deterministic output for a fixed seed |
| Minimal pipeline: mock bars → storage → REST → one chart in the browser | A candlestick chart of a synthetic symbol updates live at 60× |
| WebSocket with one channel | Reconnect and snapshot recovery work |

### Phase 1 — Indicators and the daily scan

| Build | Exit criterion |
|---|---|
| All indicators in doc 02 with the streaming trait | Golden fixtures pass to 1e-8; streaming equals naive recomputation in property tests |
| `SymbolState`, feature vectors, time-of-day volume profile | Features for 500 mock symbols update within the latency budget |
| Daily scan and funnel stages 0–1 | Scan of a 10,000-symbol synthetic universe in under 10 seconds |
| Scanner table and symbol page with overlays | Usable for browsing volatility across the mock universe |

### Phase 2 — Pump detection

| Build | Exit criterion |
|---|---|
| Scenario injectors: `pump_classic`, `pump_intraday`, `pump_slow_grind`, `benign_catalyst`, `buyout` | Ground-truth labels emitted |
| Susceptibility and anomaly groups, pump score, phase tracker, dump warning | On the fixed-seed scenario suite: every pump flagged "elevated" before its peak; no negative control above 40 |
| Evidence rendering, phase badges, alerts and rule editor | A scripted pump can be watched end to end in the Lab with the truth overlay |
| Backtest harness and metrics | Precision, recall and lead time reported per detector version |

### Phase 3 — Catalysts with free live sources

| Build | Exit criterion |
|---|---|
| News pipeline: normalise, dedupe, link, rule classification, scoring | Mock news classified against hidden labels at ≥ 90% category accuracy |
| Live adapters: EDGAR, halts, newswire feeds, short data | A day of real filings and halts ingested, recorded and replayable |
| Catalyst-gap and promotion groups wired into the score | Score confidence reflects missing groups correctly |
| Timeline UI, global news feed | — |

*First contact with real data, still at $0.*

### Phase 4 — Options

| Build | Exit criterion |
|---|---|
| Pricers, IV solver, surface construction | Exact recovery of the synthetic surface parameters; solver handles deep out-of-the-money and near-expiry contracts without failure |
| Synthetic chains; `large_cap_earnings`, `short_squeeze`, `vol_squeeze_release` scenarios | Event-implied move, IV crush and call-skew inversion are detected |
| Metrics, IV history table, options signals | Daily IV row written for every tracked symbol |
| Vol Desk: screener, underlying view, chain, structure explorer | Payoff, breakevens and maximum loss verified against hand calculations for each structure type |

### Phase 5 — Live market data

| Build | Exit criterion |
|---|---|
| Live market and options adapters; `capabilities()`; rate limiting; usage ledger | A full session on free delayed data with no rate-limit violations |
| Recording and replay of live sessions | A recorded day replays to identical signals |
| Split adjustment, session handling, reference-data refresh | `reverse_split_artifact` produces no spike |
| Failure handling (doc 06 §11) | Provider outage and reconnect tested by fault injection |
| Server deployment, notifications | Alerts arrive while the development machine is off |

*Decision point: is delayed data useful enough to pay for tier 1, then tier 2? Decide from measured results.*

### Phase 6 — Measurement and refinement

| Build | Exit criterion |
|---|---|
| Labelled real history (regulator actions plus heuristic labels) | An evaluation set of real cases with negatives |
| Threshold and weight calibration by walk-forward backtest | Measured precision at top 10 and lead time on held-out real data, published in the Lab |
| Language-model labeler and on-demand brief | Labeler accuracy compared with rules on the labelled set; spend within the cap |
| Gradient-boosted model as challenger to the rule score | Adopted only if it beats rules on held-out data |

### Later, if justified

- Promotion-newsletter inbox parser; additional social sources.
- Over-the-counter market coverage.
- Options trade-level flow.
- Paper-trading journal to track outcomes of flagged names.
- Broker adapter for order entry — a separate project with its own risk review.
- Multi-user accounts — only with the data-licensing question resolved (doc 09 §7).

## 2. Test strategy

| Layer | What is tested | How |
|---|---|---|
| Indicators | Numerical correctness; streaming equals batch; edge cases (zero volume, zero range, gaps, NaN input) | Golden fixtures; property tests on random series; cross-check against an independent library |
| Options | Put–call parity; Greeks against finite differences; IV round-trip (price → IV → price); monotonicity in volatility; surface parameter recovery | Property tests; synthetic surfaces |
| Detectors | Phase transitions on scripted scenarios; negative controls; missing-input behaviour; hysteresis (no flapping) | Scenario suite with fixed seeds; snapshot tests on the emitted signal sequence |
| News | Dedupe, entity linking, form classification, promotion scoring | Labelled mock items; a small hand-labelled set of real releases |
| Providers | Parsing of real payloads; rate limiting; retry and backoff | Recorded payloads replayed; stubbed HTTP server for error cases |
| Pipeline | Determinism; no event loss on persistence; recovery after restart | Run the same scenario twice and compare output byte for byte; kill and restart mid-run |
| API | Contract matches the OpenAPI document | Schema validation in integration tests |
| Frontend | Components; live-update behaviour; critical flows | Unit and component tests; end-to-end tests against mock mode at fixed seed |
| Performance | Indicator update, chain solve, daily scan, WebSocket fan-out | Benchmarks with regression thresholds |

### Rules that prevent self-deception in backtests

1. **Point-in-time only.** A feature may use only data whose arrival timestamp precedes the bar being scored. Filings count from acceptance time; float from publication date.
2. **No peeking in baselines.** Rolling windows exclude the current bar.
3. **Walk-forward.** Tune on one period, measure on a later one. Never report tuning-period numbers as results.
4. **Include the dead.** Delisted symbols stay in the universe.
5. **Fixed evaluation set.** Changing the labelled set and the detector in the same step makes the comparison meaningless.
6. **Report the base rate.** Precision is only interpretable next to how many flags fire per day.
7. **Version everything.** Detector version, data snapshot and label set are recorded with each backtest report.

## 3. Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Detection flags too many genuine catalysts | High at first | Negative controls in the scenario suite; catalyst credibility scoring; calibrate on real negatives |
| Promotion data too thin to add signal | Medium | Score works without it at reduced confidence; add the newsletter parser if measured value justifies it |
| Float data unreliable | High | As-of dates, staleness penalty, fallback to shares outstanding |
| Delayed data makes intraday signals too late to act on | Certain at tier 1 | Position tier 1 as end-of-day and next-day tooling; upgrade deliberately |
| Vendor changes pricing, limits or terms | Medium | Adapter isolation; usage ledger; recorded data keeps tests independent of any vendor |
| Thresholds overfit to synthetic scenarios | Medium | Held-out seeds; real history is the judge |
| Treating a score as a trade instruction | — | Wording, evidence display, confidence, and disclaimers throughout; no order entry |
| Licensing breach by sharing access | — | Single-user by design; documented cliff in doc 09 |

## 4. Open questions

1. **Over-the-counter coverage.** Is it in scope for the first live version? It changes vendor choice and cost.
2. **Notification channels.** Which first: browser only, webhook, email, or a chat app?
3. **Language-model use.** Rules-only at the start, or enable the labeler from phase 3? And should the on-demand brief use the stronger or the cheaper model — worth comparing outputs before deciding.
4. **Hosting.** Local only, or a small server from phase 5?
5. **Options depth.** Is the structure explorer needed in the first usable version, or can the Vol Desk start as metrics and screener only?
6. **Short-selling data.** Is borrow availability and fee data wanted? It is valuable for squeeze-versus-pump discrimination but usually comes only from a broker.
7. **Product name.** "VolRadar" is a placeholder.

## 5. First week

A concrete starting sequence for phase 0:

1. Create the workspace and the `vr-core` types and events.
2. Implement the `Clock` trait with real and virtual versions.
3. Write the baseline generator for the `micro_cap` archetype with a fixed seed, and a test asserting reproducibility.
4. Implement ATR and Bollinger Bands with the streaming trait, with golden fixtures — this fixes the indicator pattern for all the others.
5. Stand up the server with `/symbols/{symbol}/bars` and one WebSocket bar channel.
6. Scaffold the frontend and render a live-updating candlestick chart with Bollinger overlay from mock data.

At the end of that sequence every architectural seam — provider trait, clock, event flow, streaming indicators, REST, WebSocket, chart — exists in its thinnest form, and each later phase widens it.
