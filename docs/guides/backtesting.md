# Backtesting

This guide covers the methods of [11 §8](../11-evaluation-and-backtest.md#8-backtest): one run and its report, many seeds, the three markets, changing one thing and comparing, sweeps and the deflated Sharpe ratio, ablations, walk-forward, stress scripts, exact reproduction, and the case library. Every command below was run for this page. The output shown is the real output, shortened where marked with `…`.

> [!WARNING]
> **Results on the synthetic market say nothing about real markets.** The market is a generator with known rules ([05](../05-mock-market.md), and [05 §13](../05-mock-market.md#13-what-this-market-cannot-tell-you) for what it cannot tell you). A backtest on it measures what the code does on that generator: whether the fills, the ledger, the risk gate and the statistics behave as specified, and whether a change moves a measurement. It is not evidence that any rule would make money anywhere. Every report carries this notice, and so does every number on this page.

How the commands were run: release binary, 31 worker threads, the default `config/`, and `--data-dir` set to a scratch folder so the reports did not mix with other work. Leave `--data-dir` out to use `data_dir` from `config/artha.toml`. From a clone, put `cargo run --release -p artha --` in front of `backtest` ([Getting started §5](getting-started.md#5-run-a-backtest)). Report ids are different on every machine.

## 1. One run, and reading its report

```bash
artha backtest --seeds 1..20 --sessions 20 --label guide-seeds
```

```text
artha: expected peak memory about 4400 MB (20 workers x 220 MB for 200 symbols)
report    bt_diuui7l6mah7
label     guide-seeds
status    completed
seeds     1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20

seed      trades   net return   expectancy   max drawdown
1              1       +0.64%         n<30          0.00%
2             10       +0.47%         n<30          0.09%
3              0       +0.00%         n<30          0.00%
…
19            13       +0.55%         n<30          0.06%
20            15       +0.37%         n<30          0.08%

trades    64 (all seeds)
net       median +0.13%  p05 +0.00%  p95 +0.55% (across seeds)
expect.   +0.764 R pooled
notice    Results on a synthetic market are statements about the code and the generator, not about any real market. Nothing here is financial advice.
seconds   9.5
file      …/runs/bt_diuui7l6mah7/report.json
```

How to read it:

- **The first line** is the memory estimate, printed before anything runs: workers × (60 + 0.8 × symbols) MB ([11 §8](../11-evaluation-and-backtest.md#8-backtest)).
- **One row per seed.** Each seed is an independent synthetic market of 200 symbols, run for 20 reported sessions after 20 burn-in sessions. `expectancy` reads `n<30` because no single seed made 30 trades: the platform states no expectancy below 30 trades ([11 §3](../11-evaluation-and-backtest.md#3-run-metrics)).
- **`net`**: the median and 5th–95th percentile of the seeds' net returns ([11 §4.4](../11-evaluation-and-backtest.md#44-across-seeds)). This spread is the honest summary.
- **`expect.`**: the expectancy pooled over all 64 trades.
- The default configuration trades rarely: 64 trades in 400 seed-sessions, and 7 seeds with none. That is the edge rule working as specified. A plan is proposed only when its lower expected net R clears `min_edge_r` ([08 §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal)).

The printed table is a summary. Every tile and table of [11 §3](../11-evaluation-and-backtest.md#3-run-metrics)–[§5](../11-evaluation-and-backtest.md#5-truth-report-synthetic-runs-only) is in the report: open it in **Lab → Backtests**, or print it with `artha report <id> --json`. The same report, field by field:

| Field (`--json`) | This run | What it is |
|---|---|---|
| `pooled.overall.trades`, `win_rate` | 64, 0.703 | trades over all seeds; share with net > 0 |
| `pooled.overall.expectancy_r`, `expectancy_ci` | 0.764, [0.559, 1.043] | mean net R, and its 90 % stationary-bootstrap interval over sessions |
| `avg_win_r`, `avg_loss_r`, `payoff`, `profit_factor` | 1.473, −0.913, 1.61, 5.69 | means of positive and negative R, their ratio, Σ net⁺ / \|Σ net⁻\| |
| `tail_r` | −1.164 | mean of the worst 5 % of R |
| `pooled.sharpe`, `sortino`, `psr`, `sharpe_note` | 3.11, 14.96, 1.00, "daily returns, 400 sessions over 20 seeds, risk-free rate 0" | annualised from daily returns; PSR is P(true Sharpe > 0) |
| `trials`, `dsr` | 1, 1.00 | configurations tried under this label, and the deflated Sharpe ratio (§6) |
| `pooled.max_drawdown`, `max_drawdown_intraday` | 0.0011, 0.0024 | from session closes; from the 5-minute series |
| `exposure`, `turnover` | 0.0016, 0.28 | mean gross exposure ÷ equity; buy notional ÷ mean equity |
| `fill_rate`, `slip_entry_bps`, `slip_exit_bps`, `cost_share` | 0.917, 3.2, 1.8, 0.079 | entry quantity filled ÷ submitted; mean slippage; costs ÷ \|gross\| |
| `plans_proposed`, `plans_funded`, `plans_entered` | 97, 76, 64 | real plans only (shadow plans are not counted) |
| `abstentions` | no_setup 168,793 · regime_blocked 5,551 · costs_exceed_edge 665 · halted 83 · negative_edge 32 | why playbooks did not propose |
| `rejections` | zero_quantity 16 · event_restricted 5 · bucket_closed 4 | risk-gate rejections by check |
| `groups` (by strategy) | power_hour_long 31 · range_break_long 26 · plunge_reclaim_long 7 | the same statistics per strategy, bucket, regime at entry, thesis, exit reason and session |
| `calibration` | n 821, Brier 0.2458 against a base-rate baseline of 0.2492 (skill 0.014), ECE 0.135; 504 cases from burn-in, 239 from shadow plans | how good the stated P(target) was ([11 §6](../11-evaluation-and-backtest.md#6-types-in-artha-coreeval)) |
| `truth` | regime accuracy 0.45 against 0.4475 for always guessing the most common regime; labeller accuracy 0.71; day-type top-1 at 10:00 0.568 against 0.496 for class frequency; volatility forecast correlation 0.78 | inference scored against the hidden labels ([11 §5](../11-evaluation-and-backtest.md#5-truth-report-synthetic-runs-only)) |

Per-seed statistics need 30 trades per seed, so the report-level `expectancy_r` and `sharpe` (medians across seeds) are `null` here. Run more sessions per seed when you need them (§5).

The same kind of run, smaller (3 seeds, 100 symbols, the exercise preset of §4), replayed as an animated walkthrough of its real output:

![Animated terminal: artha backtest over seeds 1 to 3 with the exercise preset, one row per seed, the spread across seeds and the notice](../assets/flows/walkthrough-backtest.svg#gh-light-mode-only)
![Animated terminal: artha backtest over seeds 1 to 3 with the exercise preset, one row per seed, the spread across seeds and the notice](../assets/flows/walkthrough-backtest.dark.svg#gh-dark-mode-only)

## 2. Many seeds, and why one seed proves nothing

The first eight seeds alone (`artha backtest --seeds 1..8 --sessions 20 --label guide-base`) gave 19 trades and a median of +0.11 %. Three of the eight seeds made no trade at all. Twenty seeds gave 64 trades. Across those twenty seeds the net return ranged from 0.00 % to +0.64 %, and 7 of them had no trade. One seed is one draw of the market: its result depends on which day types and regimes that draw produced. Read the spread across seeds, never one seed.

The seeds are split ([13 §5](../13-testing-and-gates.md#5-rules-that-prevent-self-deception)):

- **Development seeds, 1–100.** Use these for everything you change, tune or look at. Every command on this page uses them.
- **Held-out seeds, 1001–1100.** Run them only for a report, once a configuration is fixed, and never to choose between configurations. Choosing on held-out seeds turns them into development seeds without anyone noticing. `artha backtest` warns when a held-out seed is used with a label that has already been run under a different configuration.

## 3. The three markets

`--market-preset` sets the generator's drift scale ([05 §4.1](../05-mock-market.md#41-drift-scale-and-the-null-market-wp-44-adr-017)):

| Preset | Drift scale | What it is for |
|---|---|---|
| `standard` | 1 | the default market |
| `hard` | 0.35 | the same market with weaker directional structure: does a result survive when the edge the generator plants is smaller? |
| `null` | 0 | every directional term removed, with the same volatility, regimes, day types, volume and halts. No rule can have an edge. An edge found here comes from look-ahead, optimistic fills or a counting error |

```bash
artha backtest --seeds 1..20 --sessions 20 --market-preset hard --label guide-hard
artha backtest --seeds 1..20 --sessions 20 --market-preset null --label guide-null
```

```text
report    bt_diuui76vqah7          (hard)
trades    1 (all seeds)
net       median +0.00%  p05 +0.00%  p95 +0.00% (across seeds)
…
report    bt_diuujaq56ah7          (null)
trades    1 (all seeds)
net       median +0.00%  p05 -0.01%  p95 +0.00% (across seeds)
notice    … Null market: every directional term of the generator is switched off, so no rule has an edge here. Any edge reported on this market comes from look-ahead, optimistic fills or a counting error.
```

On both markets the edge rule found almost nothing worth proposing: one trade in 400 seed-sessions. That is the expected behaviour on the null market. A null-market run is labelled `null market: …`, and its report and the console carry the notice above.

Two reports on different markets cannot be compared seed by seed, because the same seed is a different market:

```bash
artha compare bt_diuui7l6mah7 bt_diuui76vqah7
```

```text
artha: reports bt_diuui7l6mah7 and bt_diuui76vqah7 cannot be paired: different market settings; compare them with --unpaired
```

With `--unpaired` the two reports are resampled independently:

```text
compare   bt_diuui7l6mah7 (A) and bt_diuui76vqah7 (B), unpaired

net_return
  mean difference -0.001995, 90 % interval -0.002782 to -0.001265 (n = 20)
expectancy_r
  no difference (the metric is undefined on one side)
max_drawdown
  mean difference -0.000211, 90 % interval -0.000360 to -0.000083 (n = 20)
trades
  mean difference -3.150000, 90 % interval -4.900000 to -1.700000 (n = 20)
```

**The null-market check.** `make null-market` is the formal version ([13 §5](../13-testing-and-gates.md#5-rules-that-prevent-self-deception) rule 9): the exercise preset on 80 seeds × 60 sessions × 200 symbols of the null market, which must reach 300 trades and 1,000 entered cases and then keep the mean R before costs within 3 standard errors of 0 and the mean after costs within 3 standard errors of minus the cost; then the default configuration on 10 seeds. On 2026-12-20 it gave 383 trades with z +0.34 (before costs), +0.38 (after costs against minus the cost) and +0.71 (cases), all passing, in about 160 s. [Debugging §5](debugging.md#5-the-exercise-preset-and-what-it-does-not-tell-you) shows what it prints.

## 4. The exercise preset: testing the machinery, not a strategy

When the edge rule finds little, orders, fills, the ledger and settlement are hardly exercised. The `exercise` preset sets `min_edge_r = −1`, turns Kelly sizing off and risks a fixed 0.25 % per trade, and nothing else ([11 §8](../11-evaluation-and-backtest.md#8-backtest)):

```bash
artha backtest --seeds 1..20 --sessions 20 --preset exercise --label guide-exercise
```

```text
report    bt_diuujbdoyah7
label     guide-exercise
…
trades    221 (all seeds)
net       median +0.55%  p05 +0.10%  p95 +1.12% (across seeds)
expect.   +0.791 R pooled
notice    … Exercise run: the edge floor is negative and sizing is fixed-fraction, so this run tests the machinery (orders, fills, the ledger, settlement). Its results say nothing about any strategy.
```

There are 221 trades instead of 64. Use exercise runs to test that a change to execution, the ledger or the gate behaves. Do not read their returns as anything: the notice says so, and each seed's run is labelled `exercise: guide-exercise`. The report keeps the label you gave, and the deflated Sharpe ratio counts trials under that label. By strategy the trades were power_hour_long 117, range_break_long 96 and plunge_reclaim_long 8. orb_long and vwap_pullback_long made none (see §7).

## 5. Changing one thing: `--set` and `artha compare`

`--set KEY=VALUE` changes one configuration value by its dotted key ([11 §8.1](../11-evaluation-and-backtest.md#81-methods-wp-46a)). Keys follow the configuration's structure: `policy.risk_per_trade`, `strategies.orb_long.target_r` (a playbook's parameter), `policy.buckets.open.weight_num` (an array element by id), and the top-level `sessions`, `start_day`, `burn_in_sessions` and `starting_cash`. `GET /api/v1/config/keys` lists all 260 settable keys with their defaults. A typo is refused with the nearest keys:

```text
$ artha backtest --seeds 1 --sessions 2 --set policy.max_open_postions=1
artha: unknown key policy.max_open_postions; did you mean policy.max_open_positions, policy.max_open_risk?
```

Then compare the two reports. `artha compare A B` pairs them by seed. Both runs saw the same market on each seed, so the difference per seed removes the market's own variation, and the comparison is far sharper than comparing two medians. It prints B − A per seed for `net_return`, `expectancy_r`, `max_drawdown` and `trades`, with the mean difference and a 90 % bootstrap interval over seeds. It refuses reports with different seeds, sessions, first day, burn-in or market settings unless you pass `--unpaired`.

**Example 1: a change that hardly matters.** Double the risk per trade in an exercise run:

```bash
artha backtest --seeds 1..20 --sessions 20 --preset exercise --set policy.risk_per_trade=0.005 --label guide-exercise-risk
artha compare bt_diuujbdoyah7 bt_diuujbwzyah7
```

```text
compare   bt_diuujbdoyah7 (A) and bt_diuujbwzyah7 (B), paired by seed

net_return
  seed         A            B            B - A
  1             +0.014351    +0.013759    -0.000592
  2             +0.007997    +0.007997    +0.000000
  3             +0.011041    +0.009774    -0.001267
  …
  20            +0.005431    +0.005431    +0.000000
  mean difference -0.000072, 90 % interval -0.000194 to +0.000022 (n = 20)
…
trades
  mean difference -0.150000, 90 % interval -0.300000 to -0.050000 (n = 20)
```

Seventeen of the twenty seeds are identical. Doubling the risk fraction doubles `qty_by_risk`, but the risk bound was not the one binding. In the kept events of an exercise run (§13) the binding bound of every sized plan was `bucket` (28 plans) or `position_cap` (16), plus 7 at `min_notional`, and never `risk`. A change to a bound that does not bind changes nothing. The sizing step of [the sizing examples](../examples/sizing.md) shows all five bounds side by side.

**Example 2: per-seed expectancy needs longer runs.** In 20-session runs every per-seed expectancy is `n<30`, so the comparison has nothing to say about expectancy. With 60 sessions per seed, four of ten seeds reach 30 trades:

```bash
artha backtest --seeds 1..10 --sessions 60 --preset exercise --label guide-60
artha backtest --seeds 1..10 --sessions 60 --preset exercise --set strategies.range_break_long.target_r=2.5 --label guide-60-rb25
artha compare bt_diuujtsb6ah7 bt_diuujuyaiah7
```

```text
net_return
  …
  mean difference +0.001670, 90 % interval +0.001053 to +0.002373 (n = 10)

expectancy_r
  seed         A            B            B - A
  1             +0.999755    +1.011060    +0.011306
  2                     -            -            -
  3             +0.862538    +1.052357    +0.189819
  …
  mean difference +0.112530, 90 % interval +0.055934 to +0.157981 (n = 4)

max_drawdown
  mean difference -0.000094, 90 % interval -0.000182 to -0.000014 (n = 10)

trades
  mean difference +0.200000, 90 % interval -0.200000 to +0.600000 (n = 10)
```

Read it as a statement about the code on this generator in an exercise run. The interval for expectancy rests on four seeds. The paired interval says the change moved the measurement consistently across those seeds. It says nothing about whether a target of 2.5 R is better anywhere else, and the change was one of two configurations tried, which §6 accounts for.

## 6. Sweeps, and why every configuration counts as a trial

`--sweep KEY=V1,V2,…` runs every combination of the listed values (several `--sweep` flags form a grid, at most 64 points), stores one report per point under one sweep id, and writes `runs/<sweep_id>/sweep.json` ([11 §8.1](../11-evaluation-and-backtest.md#81-methods-wp-46a)):

```bash
artha backtest --seeds 1..20 --sessions 20 --preset exercise --sweep strategies.orb_long.target_r=1.5,2.0,2.5 --label guide-sweep
```

```text
sweep     sw_diuujcjwv777
label     guide-sweep
keys      strategies.orb_long.target_r

point  report               trades   net median   expectancy   sharpe   trials   dsr     values
1      bt_diuujcjwuah7         220       +0.55%     +0.814 R    +5.81        3    1.00   strategies.orb_long.target_r=1.5
2      bt_diuujcjwuap7         221       +0.55%     +0.791 R    +5.77        3    1.00   strategies.orb_long.target_r=2.0
3      bt_diuujcjwuax7         222       +0.55%     +0.810 R    +5.83        3    1.00   strategies.orb_long.target_r=2.5
```

Every point reports `trials = 3`: each configuration of the sweep is a trial against every point's deflated Sharpe ratio ([11 §4.3](../11-evaluation-and-backtest.md#43-deflated-sharpe-ratio)). Point 2 is the default configuration. Its config hash is the same as the exercise run of §4, but that run was under another label, so it does not count here: trials are counted per label family. This sweep also shows a trap. orb_long made no trade in these runs (§7), so the sweep moved a parameter that barely acts, and the differences between points are noise from interactions with other plans. Before you sweep a parameter, check that its playbook trades.

**Watching the deflated Sharpe fall.** The deflated Sharpe ratio asks how likely the best Sharpe is to be real, given how many configurations were tried. With one trial it equals the PSR. To see it move, hold one configuration fixed and add trials under the same label. The null market is the honest place for this, because there the true Sharpe is zero:

```bash
artha backtest --seeds 1..20 --sessions 20 --preset exercise --market-preset null --label guide-null-dsr
artha backtest --seeds 1..20 --sessions 20 --preset exercise --market-preset null --sweep strategies.range_break_long.target_r=1.5,2.0,2.5,3.0 --label guide-null-dsr
artha backtest --seeds 1..20 --sessions 20 --preset exercise --market-preset null --sweep strategies.power_hour_long.target_r=1.0,2.0,2.5,3.0 --label guide-null-dsr
```

| Report | Configuration | Pooled Sharpe | Trials | DSR |
|---|---|---|---|---|
| bt_diuujjmngah7 (single run) | defaults, config `6c091a31…` | 0.286 | 1 | 0.643 (= PSR) |
| bt_diuujj7bmap7 (first sweep, point 2) | the same configuration, `6c091a31…` | 0.286 | 4 | 0.589 |
| bt_diuujj7bma77 (first sweep, best point) | range_break target 3.0 | 0.45 | 4 | 0.67 |
| bt_diuujmifaa77 (second sweep, best point) | power_hour target 3.0 | 0.49 | 8 | 0.66 |

The same configuration with the same Sharpe ratio drops from 0.643 to 0.589 once three more configurations have been tried under its label. The single run counted as one of the four, because it has the same config hash as point 2. The second sweep raised the count to 8, since its four configurations are all new. On the null market every one of these Sharpe ratios is noise. The best point of each sweep looks better than the rest only because it is the best of several draws. The deflated figure is what keeps that visible: report it, with its trial count, for any configuration that was chosen by trying others. The sweep table is also in `GET /api/v1/backtests/sweeps/<sweep_id>`.

A sweep and a paired comparison, replayed from real output: two values of `policy.risk_per_trade` on three seeds, then `artha compare` of the two points. As in Example 1 of §5, the risk fraction hardly binds, so one seed of three differs.

![Animated terminal: artha backtest with --sweep policy.risk_per_trade=0.0025,0.005, then artha compare of the two reports, paired by seed](../assets/flows/walkthrough-sweep.svg#gh-light-mode-only)
![Animated terminal: artha backtest with --sweep policy.risk_per_trade=0.0025,0.005, then artha compare of the two reports, paired by seed](../assets/flows/walkthrough-sweep.dark.svg#gh-dark-mode-only)

## 7. Ablation: switching parts off

An ablation runs the same seeds with one part switched off and compares the two runs paired by seed.

**Playbooks: `--strategies`.** This enables exactly the listed playbooks and disables the rest (`--strategies ""` disables all):

```bash
artha backtest --seeds 1..20 --sessions 20 --preset exercise --strategies orb_long --label guide-orb-only
artha compare bt_diuujbdoyah7 bt_diuujeausah7
```

```text
trades    0 (all seeds)
…
net_return     mean difference -0.005828, 90 % interval -0.007190 to -0.004475 (n = 20)
trades         mean difference -11.050000, 90 % interval -13.450000 to -8.800000 (n = 20)
```

orb_long alone made no trade in 400 exercise seed-sessions. The full exercise run's 221 trades came from power_hour_long, range_break_long and plunge_reclaim_long. That is a fact about this generator and these thresholds, worth knowing before you tune orb_long. Its plans can be forced by a scripted path: see [the playbook examples](../examples/playbook.md).

**Kelly sizing: `--set policy.kelly_enabled=false`.**

```bash
artha backtest --seeds 1..20 --sessions 20 --set policy.kelly_enabled=false --label guide-no-kelly
artha compare bt_diuui7l6mah7 bt_diuujesvgah7
```

```text
net_return
  …every seed +0.000000…
  mean difference +0.000000, 90 % interval +0.000000 to +0.000000 (n = 20)
```

On the default configuration Kelly on and off give identical results on all twenty seeds. With Kelly on, `f = min(risk_per_trade, kelly_fraction × f*)` ([09 §4.1](../09-portfolio-and-risk.md#41-size-of-one-plan)). The edge rule admits only plans with `exp_r_net_lo ≥ 0.05`. Identical results on every seed mean that, for the plans these runs sized, the Kelly term either never went below `risk_per_trade = 0.005` or set a risk bound that was not the binding one. The term is smaller only when `f* < 0.02`. `sizing.kelly` shows one, using the exercise preset to admit a plan with negative edge.

**Shadow plans: `--set strategies.shadow_enabled=false`.** Paired against the exercise run, 18 of 20 seeds are identical and the trade count falls by 0.1 on average (90 % interval −0.2 to 0.0). Shadow plans feed calibration. In an exercise run, sizing is fixed-fraction and the edge floor is −1, so the calibrated probability rarely changes a decision. Burn-in shadow plans are made whatever `shadow_enabled` says ([08 §3.1](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in)).

**Burn-in: `--burn-in-sessions 0`.** A run without burn-in cannot be paired with one that has it, because burn-in is part of what a run is:

```text
$ artha compare bt_diuujbdoyah7 bt_diuujfflcah7
artha: reports bt_diuujbdoyah7 and bt_diuujfflcah7 cannot be paired: different burn-in (20 and 0); compare them with --unpaired
$ artha compare bt_diuujbdoyah7 bt_diuujfflcah7 --unpaired
net_return
  mean difference +0.003185, 90 % interval +0.000832 to +0.005546 (n = 20)
trades
  mean difference +5.550000, 90 % interval +1.300000 to +9.450000 (n = 20)
```

The cold start made 332 trades against 221. Without burn-in the first sessions open with uncalibrated maps, which state the raw probability with a level correction ([07 §7.2](../07-siddhi-inference.md#72-map-for-ptarget)), so different setups clear the gate. The direction of the difference is a property of this generator. It is not a reason to drop burn-in, which exists so that the first reported session uses fitted maps.

**Calibration offsets.** No setting switches playbook offsets off. They apply whenever a strategy has some cases of its own but fewer than `cal_full_cases`. The unit case [`calibration.playbook_offset`](../examples/calibration.md#calibrationplaybook_offset) shows one offset at work. An on/off switch would be a new configuration key (recorded in [contract-changes.md](../plan/contract-changes.md)).

## 8. Walk-forward on this platform

Every run is walk-forward by construction ([11 §8](../11-evaluation-and-backtest.md#8-backtest), [07 §1](../07-siddhi-inference.md#1-rules)):

- The models (volatility, regime, day-type temperature) and the calibration maps are refitted at each **session open** from data and resolved cases strictly before that session, then frozen for the session. A plan on session *d* never uses a case resolved on *d*.
- **Burn-in** sessions come before the first reported session and are strictly earlier in time. The pipeline runs normally in them, but nothing is allocated or filled, and every well-formed setup becomes a shadow plan whose resolution feeds calibration. They are not look-ahead.
- **Truth** (the generator's labels) never enters the kernel. A test fails if any kernel source names a truth type.

You can watch the refits in the case library. `calibration.life_cycle` shows orb_long's map at each session open:

```text
$ artha case run calibration.life_cycle
PASS  calibration day_offset=0 … n=2 p=0.398348722 raw=0.370117188 status=uncalibrated strategy=orb_long
PASS  calibration day_offset=1 … n=10 p=0.833333333 raw=0.422363281 status=shrunk strategy=orb_long
PASS  calibration day_offset=2 … n=19 p=0.454545455 raw=0.39453125 status=calibrated strategy=orb_long
hash      main 8336c69ec2d215ed (stored 8336c69ec2d215ed) ok
```

To check that nothing fitted on session *d* saw session *d*, run the look-ahead tests ([13 §3](../13-testing-and-gates.md#3-determinism-and-look-ahead)). `a_different_future_leaves_the_output_prefix_unchanged` splices a different future onto the market after a cut point and checks that every output before the cut is bit-identical:

```text
$ cargo test --release -p artha-engine --test determinism     (part of make determinism)
test kernel_sources_never_name_truth_types ... ok
test mixed_stepping_with_reads_between_steps_does_not_change_the_hash ... ok
test output_is_identical_with_truth_generation_disabled ... ok
test a_different_future_leaves_the_output_prefix_unchanged ... ok
test stepping_unit_does_not_change_the_hash ... ok
test double_run_gives_the_same_hash_for_three_seeds ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.67s
```

## 9. Stress: scripts, and reading the risk gate

The market scripts of [05 §9](../05-mock-market.md#9-determinism-addressing-and-the-provider) force conditions onto a run: `stress_gap` (a market gap of about −4 σ, the regime forced to Stress), `halt`, `spread`, `volume`, `stale`, `data_faults`, `pump_classic`, `path`. In a backtest they go in through `--set market.scripts=…` as JSON:

```bash
artha backtest --seeds 1..20 --sessions 5 --preset exercise --set 'market.scripts=[{"type":"stress_gap","day_offset":2}]' --label guide-stress
artha backtest --seeds 1..20 --sessions 5 --preset exercise --label guide-stress-base
```

```text
report    bt_diuujgd5iah7     (stress gap on the third session)
trades    41 (all seeds)
net       median +0.15%  p05 -0.12%  p95 +0.51% (across seeds)
report    bt_diuujgpqwah7     (no script)
trades    62 (all seeds)
net       median +0.14%  p05 -0.03%  p95 +0.43% (across seeds)
```

A script is a market setting, so `artha compare` refuses to pair the two reports, and `--unpaired` gives a trade count 1.05 lower on average (90 % interval −2.25 to +0.05) and a net-return difference indistinguishable from zero. The fewer trades are the regime rule at work. The stress run recorded 7,614 `regime_blocked` abstentions against 259 without the script: with P(Stress) at or above 0.5, every playbook abstains. The lower 5th percentile of net return is the gap hitting open positions.

To see *how* the gate reacts, a backtest is the wrong tool: it reports totals. Use a case, which shows every decision with all 27 checks:

- [`limits.stress_gap`](../examples/limits.md#limitsstress_gap): the stress day itself.
- [`limits.daily_loss`](../examples/limits.md#limitsdaily_loss), [`limits.drawdown_halt`](../examples/limits.md#limitsdrawdown_halt), [`limits.kill_switch`](../examples/limits.md#limitskill_switch): the account-level brakes.
- [`market.data_faults`](../examples/market.md#marketdata_faults): dropped, duplicated, swapped and invalid bars, and the `DataFault` event the kernel emits for each.
- The [risk examples](../examples/risk.md): one rejection per check, each beside the same order approved.

In a stored run (paper, or a backtest with `--keep-events`), `GET /api/v1/runs/<id>/decisions` lists every decision with all its checks.

## 10. Reproducing a result exactly

A run is a pure function of its configuration and seed. The config hash identifies the configuration, and the output hash is the SHA-256 of the run's output stream. `artha reproduce` reruns every seed of a stored report from its stored configuration and checks both hashes:

```text
$ artha reproduce bt_diuujbdoyah7
seed      config hash        output hash        result
1         7be54ad7ef6ee1d2   f7ebb81c3d831b44   same
2         b43ebb81b3b8cdd4   8ed780d4c36d5989   same
…
20        5f9f64965045ccf1   54c25d1c63d3bfcf   same
20 of 20 seeds reproduced exactly
```

It exits non-zero on any difference. When a reproduction fails after a code change, the change altered behaviour. That may be intended, but it must be explained. To reproduce one seed as a paper run that can be stepped in the console, start a run with the same configuration and seed ([Debugging §2](debugging.md#2-reproducing-a-run-from-its-seed-and-configuration-hash)).

## 11. The case library and bug reports

The case library ([the examples](../examples/README.md)) is the other way to test: one small scripted run per rule, each with stated expectations and a stored output hash.

```text
$ artha case list --group calibration
calibration.interval_narrowing               run  The Shrunk interval narrows as resolved cases accumulate
calibration.life_cycle                       run  A calibration map going Uncalibrated -> Shrunk -> Calibrated over a run
calibration.playbook_offset                  unit A playbook offset moves a strategy with few cases away from the pooled map
3 cases
$ make cases
…
total     160 cases, 160 passed, 0 failed, 2.9 s wall (31 workers)
catalogue 211 of 226 members covered, 15 excused with a reason (uncovered.toml), 0 uncovered, 0 unknown tags, 0 bad excuses
case doc --check: 0 stale of 93 files
```

A backtest says *how much*. A case says *why*. When a backtest shows something odd, such as a fill that looks too good, a plan that should have been rejected, or cash that does not add up, turn it into a case:

1. Find the nearest case in the [catalogue](../examples/catalogue.md), and copy its file outside `cases/`.
2. Change the script (a `path` with waypoints, a `halt`, a command at a minute) until the copy shows the fault. Run it by path: `artha case run ./my_case.toml --dump fill`.
3. Write the expectation that the rule requires, with a `note` naming the section of the specification. That expectation fails while the bug exists.
4. Attach the file and the `--dump` output to the report. Once the bug is fixed, the file can go into `cases/` as a regression test (`artha case bless <id>`, `make case-docs`).

`artha case run` and `artha case check --group fill`, replayed from real output:

![Animated terminal: artha case run fill.stop_gap with its two expectations and stored hash, then artha case check --group fill with 14 of 14 passing](../assets/flows/walkthrough-cases.svg#gh-light-mode-only)
![Animated terminal: artha case run fill.stop_gap with its two expectations and stored hash, then artha case check --group fill with 14 of 14 passing](../assets/flows/walkthrough-cases.dark.svg#gh-dark-mode-only)

## 12. What a backtest on a synthetic market can and cannot tell you

It **can** tell you:

- whether the code does what the specification says: fills, costs, the ledger, the gate, the statistics (the case library and the exercise preset);
- whether a change moves a measurement on this generator, seed by seed (`artha compare`), and by how much compared with the spread across seeds;
- whether an apparent edge survives the null market (it must not appear there) and the hard market;
- how much of a result is selection, through the trial count and the deflated Sharpe ratio;
- that a result is exactly reproducible (`artha reproduce`).

It **cannot** tell you:

- anything about a real market. The generator plants its own structure: drift profiles by day type, regimes, episodes ([05](../05-mock-market.md)). A rule that finds that structure has found the generator, not the world;
- whether the costs, queue position and impact of a real venue match the simulated broker's ([10](../10-paper-execution.md));
- whether a configuration chosen on development seeds will hold on held-out seeds, until you run those seeds once, for the report.

Every report, sweep and comparison prints a notice to that effect, and this page has said it at the top.

## 13. Keeping events, and timing

**`--keep-events`.** By default a backtest stores each seed's trades, session summaries and session-close portfolio rows, so the plans and decisions behind a result are gone. With `--keep-events` every event is stored, and each seed's run can be followed through the API and the console like a paper run:

```bash
artha backtest --seeds 1..4 --sessions 10 --preset exercise --keep-events --label guide-keep
curl -s 'http://127.0.0.1:8787/api/v1/runs/run_diuujpn5yaaa/plans?limit=1'
# → {"data":[{"id":33,"symbol":114,"strategy":{"id":"range_break_long",…},"status":"closed",…,"qty":152,"binding":"position_cap"}],
#    "meta":{…,"total":11}}
```

The run ids are in the report (`seeds[].run_id`, from `GET /api/v1/backtests/<report_id>`). Seed 1 of that run kept 11 plans, 11 decisions, 21 orders and 10 fills. The same run without the flag stores none of them (`total: 0`), and its results are identical, because storage does not affect the kernel. The flag made this 4-seed run take 8.6 s instead of 5.9 s. In the console, the Plans, Orders and Portfolio screens open a kept run like any other.

**`--timing`.** This prints where the time went, summed over the worker threads:

```text
$ artha backtest --seeds 1..4 --sessions 10 --preset exercise --timing --label guide-timing
…
stage          count     total ms   share   p50 ms   p99 ms
session_open      120       3287.7   24.4%  28.5469  53.2029
broker          64080       1255.9    9.3%   0.0185   0.0264
manage          64080          9.1    0.1%   0.0001   0.0003
features        64080       1590.8   11.8%   0.0214   0.0700
screen           9216       3847.1   28.5%   0.3804   0.5878
infer            9216       2139.2   15.9%   0.2164   0.2990
propose          9216        835.6    6.2%   0.0247   1.4428
allocate         3120          0.5    0.0%   0.0001   0.0016
gate             3120          0.9    0.0%   0.0002   0.0083
checkpoints     64080        310.5    2.3%   0.0002   0.0004
limits          64380          9.2    0.1%   0.0001   0.0003
session_close     120        202.9    1.5%   1.6800   1.9545
(wall time on the worker threads, summed; the market generation and the store are not stages)
```

The screener (28.5 %), the session-open refits (24.4 %) and inference (15.9 %) dominate. Allocation and the risk gate cost almost nothing. Wall times measured for this page, with 31 threads and 200 symbols: 20 seeds × 20 sessions in 9–10 s, 20 seeds × 5 sessions in 6 s, 10 seeds × 60 sessions in about 20 s, and a 4-point sweep of 20 seeds × 20 sessions in 37 s. [Debugging §6](debugging.md#6-debug-logging-and-per-stage-timing) covers the per-event debug log.

## Commands in one place

| Command | What it does |
|---|---|
| `artha backtest --seeds 1..20 --sessions 20 --label L` | run and store a report |
| `… --market-preset standard\|hard\|null` | choose the market |
| `… --preset exercise` | test the machinery |
| `… --set KEY=VALUE` | change one value (repeatable) |
| `… --sweep KEY=V1,V2` | one report per value; every point is a trial |
| `… --strategies a,b` | enable only these playbooks |
| `… --burn-in-sessions N` | burn-in length (0 = cold start) |
| `… --keep-events`, `… --timing`, `… --json` | store every event; time the stages; print the report as JSON |
| `artha report [ID] [--json]` | list reports, or print one |
| `artha compare A B [--unpaired] [--json]` | per-seed differences B − A, with mean and 90 % interval |
| `artha reproduce ID` | rerun every seed and check the config and output hashes |
| `artha case list\|run\|check\|doc\|bless` | the case library |
| `make cases`, `make case-docs`, `make case-docs-check` | run every case and check the pages; regenerate the pages; check the pages only |
| `make determinism`, `make null-market` | the look-ahead tests; the null-market check (slow) |

The same methods are in the API ([04 §8a](../04-api.md#8a-backtest-methods-and-the-case-library-wp-46a)): `POST /backtests` with `set`, `sweep`, `enable_only` and `keep_events`, plus `GET /backtests/compare`, `GET /backtests/sweeps/{id}` and `GET /config/keys`.
