# artha-market

The market provider trait and the Phase 1 synthetic market ([docs/05](../../docs/05-mock-market.md)).
A seed gives minute bars, quotes, halts and catalyst items for a universe of symbols, driven by hidden
states (market regime, multi-day episode, intraday day type). The hidden states come back as truth
labels **beside** the events (`SessionData.truth`), never inside them. Results are synthetic.

## Public surface

- `MarketProvider` — `universe()`, `warmup() -> WarmupData`, `next_session() -> Option<SessionData>`.
- `SyntheticMarket::new(&MarketConfig, seed, start_day, sessions, &dyn Calendar) -> Result<_, CoreError>`;
  `set_truth_enabled(bool)`, `session_days()`, `seed()`. `SyntheticMarket::with_burn_in(.., start_day, burn_in,
  sessions, ..)` first yields `burn_in` sessions on the trading days before `start_day` (warm-up ends before them;
  script `day_offset` 0 stays `start_day`); `burn_in_sessions()`.
- `SyntheticMarket::warmup_streamed(&mut sink) -> WarmupData` (WP-44): the same warm-up, but each warm-up
  session's minute bars (`&[Vec<Bar>]`, one vector per symbol) go to the `WarmupSink` and are dropped, so the
  returned `minute` is empty; `next_session` without a prior warm-up streams it into a no-op sink.
- `MarketConfig.drift_scale` (0–2, refused outside; docs/05 §4.1, ADR 017) multiplies every directional term:
  `MarketDay::with_drift_scale`, `Profile::scaled`, the skeleton's gaps and episode drift, the Range pull. Every
  draw is unchanged, so `drift_scale = 1` is bit-identical and 0 gives the null market.
- Symbol-day scripts of the case library (WP-46, `scripted`): `path` (a piecewise-linear price line with optional
  noise and volume line; closes on the line at `noise = 0`), `halt` (forced, `NewsPending`), `spread`, `volume`,
  `stale` (bars withheld). `ScriptPlan.day: DayScripts`; `scripted::{line_at, apply_path, PathSpec, RenderMods}`.
  Each changes one symbol-day only (other symbols bit-identical); a scripted truth row has `scripted: true`.
- `WarmupData` (daily bars and realised variance per warm-up session, the last
  `intraday_history_days` of minute bars, benchmark history, `first_day`); `SessionData { day, events, truth }`.
- Model pieces, public for tests and tools: `rng` (addressed streams), `tables::*` (the docs/05 tables,
  `TABLES_VERSION`), `universe`, `regime`, `factors`, `skeleton`, `profile`, `path`, `render`, `scripts`,
  `faults`, `seasonal`, `day`.

## How a session is made

1. Market level from the `Regime` stream: regime step, `h_d`, factor day type and profile, market gap.
2. Factor minute paths (`Factor` stream): market and 11 sectors.
3. Per symbol, independently given the factors: skeleton (`Skeleton` stream: episode, catalyst, day
   type, knots, `σ_i,d`, gap, volume shock) → latent minutes (`Path` stream; four 15-second sub-steps
   per minute, GARCH, jumps) → render (tick-rounded bars, quotes, halts, daily stats).
4. Events sorted by `InputEvent::order_key`: previous-evening catalysts, `SessionOpen` (07:00 ET with the
   pre-market, else 09:30), halt changes, one `MinuteClose` per minute, `SessionClose` at the close.

## Invariants

- Pure: no I/O, no wall clock; every draw comes from `ChaCha8Rng` seeded by
  `SHA-256(seed ‖ stream tag ‖ a ‖ b)` (fixed-width little-endian). Same seed → identical bytes.
- Every bar passes `Bar::validate` and is on its symbol's tick (except bars broken on purpose by the
  `data_faults` script). Bars in a batch are sorted by `SymbolId` (same exception).
- `future_splice` leaves every event with `ts ≤` the splice instant bit-identical.
- `TABLES_VERSION == MARKET_MODEL_VERSION` (compile-time check); change both with any table.
- The per-minute loop does not allocate (latent and row buffers are reused).
- Cross-crate types live in `artha-core`; this crate re-exports none. Every public item has a doc comment.

## Tests

```bash
cargo test -p artha-market              # unit tests + tests/provider.rs (determinism, order, splice, scripts)
                                        # + tests/scripted.rs (path, halt, spread, volume, stale)
make market-stats                       # docs/05 §11 targets, seeds 1–10, 200 symbols, 250 sessions (release),
                                        # and tests/null_market.rs: no drift and no momentum per day type on the null market
cargo bench -p artha-market             # session_200_symbols (budget ≤ 40 ms)
```

Known miss: Bull-regime mean pairwise daily correlation over the whole universe is ≈ 0.11 with the
literal tables (target 0.15–0.40); LargeCaps alone give ≈ 0.22. See the WP-11 report.

## Dependencies

`artha-core`, `rand`, `rand_chacha`, `rand_distr`, `sha2` (dependency rule: docs/02 §2).
