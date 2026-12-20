# Package records

One record per work package and integration pass, with the headings `AGENTS.md` asks for: Goal · What was built · Public surface · Behaviour and nuances · Deviations from the specification · Tests and what each group proves · Commands run and real results · Measurements · Not done / stubbed · Open questions · Who built it. The state of each package is on the [status board](../progress.md); nuances across packages are collected in [findings](../findings.md).

The first records (up to WP-41) were written by WP-43 from the builders' reports and logs, the git history and the specification at `phase-1` c98a518. Where sources disagree, the record says so; where nothing was written down, it says "not recorded". All results come from the synthetic market.

| Wave | Records |
|---|---|
| 0 | [wp-00](wp-00.md) Rust foundation · [wp-01](wp-01.md) console foundation |
| 1, Rust | [wp-10](wp-10.md) features · [wp-11](wp-11.md) market · [wp-12](wp-12.md) models · [wp-13](wp-13.md) portfolio and risk · [wp-14](wp-14.md) paper broker · [wp-15](wp-15.md) evaluation · [wp-16](wp-16.md) store · [wp-17](wp-17.md) patterns · [wp-18](wp-18.md) screener and strategies · [integration-1](integration-1.md) |
| 1, console | [wp-20](wp-20.md) Desk and Symbol · [wp-21](wp-21.md) Plans, Portfolio, Orders · [wp-22](wp-22.md) Evaluation, Lab, Settings · [console-integration](console-integration.md) |
| 2 | [wp-30](wp-30.md) engine · [wp-31](wp-31.md) API and binary · [integration-2](integration-2.md) |
| 2b | [wp-32](wp-32.md) how calibration starts · [wp-33](wp-33.md) console API needs |
| 3 | [wp-40](wp-40.md) console on the real API (both passes) · [wp-41](wp-41.md) documentation site · [wp-42](wp-42.md) acceptance · [wp-43](wp-43.md) the development record (first pass) |
| After acceptance | [wp-44](wp-44.md) null market, playbook offsets, warm-up memory · [wp-47](wp-47.md) probabilities that hold on held-out seeds (merged with WP-44 in df163bf) · [wp-46a](wp-46a.md) case library and backtest methods · [wp-46b](wp-46b.md) example pages and the backtesting guide · [wp-46c](wp-46c.md) console for the case library · [wp-45](wp-45.md) closing documentation pass, final merges and final gate |

Every package and integration pass of Phase 1 has a record. The integration passes after WP-42 have no separate record: the WP-47/WP-44 merge (df163bf) is described in [wp-46a](wp-46a.md) and [wp-47](wp-47.md), and the WP-46b and WP-46c merges (fdc5933, d70defa) in [wp-45](wp-45.md).
