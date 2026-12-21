"""Terminal walkthroughs for the ARTHA SIDDHI documentation (animated terminal + step rail SVGs, WP-48).

Every output line below was captured on 2026-12-21 from a real run of the release binary (`artha 0.1.0`, built from
`phase-1` at commit 4f5796d), on the synthetic market, with NO_COLOR=1 and COLUMNS=100. The commands are shown the
way the guides write them: `artha …` is the release binary (`target/release/artha`; from a clone, put
`cargo run --release -p artha --` in front). Every command was run with `--data-dir` pointing at an empty scratch
folder, which the commands below leave out, as the backtesting guide does; absolute paths in the output are shortened
to `scratch/…`. The `make null-market` lines come from its log of 2026-12-20 (the run recorded in the WP-44
amendment), not from a new run.

Shortening: lines starting with "#" are narration, not program output. Long tables keep their real rows and numbers;
rows or columns left out are replaced by "…" or by a "# … n lines omitted" line. JSON answers were trimmed with the
`jq` filter shown in the command (the last evaluation filter was applied to the captured answer). Nothing was edited
otherwise.

The capture script and the raw transcripts are kept in the workbench (harness/wp-48/capture_walkthroughs.sh,
logs/wp-48/). Rebuild the SVGs with `make flows` (tools/flows/build.py); `make flows-check` fails when they are stale.
"""

FIRST_RUN = {
    "id": "walkthrough-first-run",
    "title": "First run: the server, its health and a paper run",
    "subtitle": "Start the server, check its health, create a paper run on seed 2 and play it to the end. Real output, synthetic market.",
    "terminal_title": "zsh — ARTHA-SIDDHI",
    "rows": 28,
    "steps": [
        {"title": "Start the server", "text": "artha serve binds to the loopback address only and says the market is synthetic."},
        {"title": "Check its health", "text": "Every answer carries meta.synthetic = true; health gives the version."},
        {"title": "Create a paper run", "text": "Seed 2, five sessions, 100,000 of starting cash; burn-in runs first."},
        {"title": "Play it", "text": "Speed 0 runs unpaced; the clock reports when the five sessions are done."},
        {"title": "Read the evaluation", "text": "Five trades on this seed, as the getting-started guide says."},
    ],
    "session": [
        {"cmd": "artha serve --bind 127.0.0.1:8799 &", "step": 0, "out": [
            "artha: listening on http://127.0.0.1:8799 (synthetic market; no live trading)",
            {"text": "INFO server started local=127.0.0.1:8799 console=true", "tone": "muted"},
        ]},
        {"cmd": "curl -s http://127.0.0.1:8799/api/v1/health | jq -c .data", "step": 1, "out": [
            {"text": '{"ok":true,"version":"0.1.0"}', "tone": "ok"},
        ]},
        {"cmd": "curl -s -X POST http://127.0.0.1:8799/api/v1/runs -H 'content-type: application/json' -d '{\"mode\":\"paper\",\"seed\":2,\"sessions\":5,\"starting_cash\":100000}' | jq -c '.data | {id: .config.id, status, seed: .config.seed}'", "step": 2, "out": [
            '{"id":"run_aancs4lttlqa","status":"created","seed":2}',
        ]},
        {"cmd": "curl -s -X POST http://127.0.0.1:8799/api/v1/runs/current/clock -H 'content-type: application/json' -d '{\"action\":\"play\",\"speed\":0}' | jq -c .data", "step": 3, "out": [
            '{"accepted":true,"applies_after":"2024-12-31T21:00:00.000Z"}',
        ]},
        {"cmd": "curl -s http://127.0.0.1:8799/api/v1/runs/current/clock | jq -c '.data | {status, sessions_done, sessions}'", "step": 3, "out": [
            {"text": '{"status":"completed","sessions_done":5,"sessions":5}', "tone": "ok"},
        ]},
        {"cmd": "curl -s http://127.0.0.1:8799/api/v1/runs/current/evaluation | jq -c '.data | {sessions, trades: .overall.trades, wins: .overall.wins, net_return}'", "step": 4, "out": [
            '{"sessions":5,"trades":5,"wins":3,"net_return":0.0035228254599999342}',
            "# synthetic market: a statement about the code, not evidence about any real market",
        ], "pause": 1.2},
    ],
}

BACKTEST = {
    "id": "walkthrough-backtest",
    "title": "A backtest across seeds",
    "subtitle": "Three seeds, 20 sessions, 100 symbols, the exercise preset. One row per seed, then the spread across seeds. Real output.",
    "terminal_title": "zsh — ARTHA-SIDDHI",
    "rows": 25,
    "steps": [
        {"title": "Estimate memory first", "text": "Workers × (60 + 0.8 × symbols) MB, printed before anything runs."},
        {"title": "One row per seed", "text": "Each seed is an independent synthetic market; n<30 means no expectancy is stated."},
        {"title": "The spread across seeds", "text": "Median and 5th–95th percentile of net return: the honest summary."},
        {"title": "The notice", "text": "Every report says it is about the code and the generator; an exercise run says it tests the machinery."},
    ],
    "session": [
        {"cmd": "artha backtest --seeds 1..3 --sessions 20 --universe 100 --preset exercise --label walkthrough", "step": 0, "out": [
            {"text": "artha: expected peak memory about 420 MB (3 workers x 140 MB for 100 symbols)", "tone": "muted"},
            "report    bt_diuxcx2dyah7",
            "label     walkthrough",
            "status    completed",
            "seeds     1,2,3",
        ]},
        {"cmd": "", "step": 1, "out": [
            "",
            {"text": "seed      trades   net return   expectancy   max drawdown", "tone": "accent"},
            "1              9       +0.66%         n<30          0.06%",
            "2              2       +0.16%         n<30          0.00%",
            "3             16       +1.53%         n<30          0.10%",
        ]},
        {"cmd": "", "step": 2, "out": [
            "",
            "trades    27 (all seeds)",
            "net       median +0.66%  p05 +0.21%  p95 +1.44% (across seeds)",
            "expect.   n too small (fewer than 30 trades pooled)",
        ]},
        {"cmd": "", "step": 3, "out": [
            {"text": "notice    Results on a synthetic market are statements about the code and the generator, not about any real market. Nothing here is financial advice. Exercise run: … Its results say nothing about any strategy.", "tone": "warn"},
            {"text": "seconds   4.7", "tone": "muted"},
            {"text": "file      scratch/runs/bt_diuxcx2dyah7/report.json", "tone": "muted"},
        ], "pause": 1.2},
    ],
}

CASES = {
    "id": "walkthrough-cases",
    "title": "The case library: one rule, then a whole group",
    "subtitle": "artha case run prints each expectation with its observed value; artha case check runs a group. Real output.",
    "terminal_title": "zsh — ARTHA-SIDDHI",
    "rows": 28,
    "steps": [
        {"title": "Run one case", "text": "fill.stop_gap: a stop gapped through after a halt fills at the reopening bar's open."},
        {"title": "Read each expectation", "text": "PASS or FAIL, the observed row and the rule it checks, with its section of the specification."},
        {"title": "Check the stored hash", "text": "The run's output hash must match the stored one, so any change in behaviour shows."},
        {"title": "Check a whole group", "text": "All 14 fill cases, one line each, then the totals; non-zero exit on any failure."},
    ],
    "session": [
        {"cmd": "artha case run fill.stop_gap", "step": 0, "out": [
            "case      fill.stop_gap — A stop gapped through after a halt fills at the reopening bar's open, far below the stop",
            {"text": "shows     docs/10-paper-execution.md#33-stop-stop-loss-sell-at-s", "tone": "muted"},
            {"text": "run       main: seed 7, 1 sessions, status completed, 970 events, config db2042bebeab", "tone": "muted"},
        ]},
        {"cmd": "", "step": 1, "out": [
            "",
            {"text": "PASS  fill minute=77 px=47.0 qty=100 ref_px=49.0 role=stop_loss slippage_bps=408.163265306 symbol=3  [1 matched]", "tone": "ok"},
            {"text": "      rule     after the halt the bar opens below the stop: the gap rule fills at the open, about 4 % below the stop", "tone": "muted"},
            {"text": "PASS  order filled_qty=100 role=stop_loss statuses=[\"held\",\"new\",\"filled\"] symbol=3  [1 matched]", "tone": "ok"},
            "# … the two observed JSON lines and the second rule line omitted",
        ]},
        {"cmd": "", "step": 2, "out": [
            "",
            {"text": "hash      main 1cbd34e9abbe0bf9 (stored 1cbd34e9abbe0bf9) ok", "tone": "ok"},
        ]},
        {"cmd": "artha case check --group fill", "step": 3, "out": [
            "PASS  fill.creating_bar                            run     246 ms  1/1 expectations",
            "PASS  fill.halt                                    run     458 ms  3/3 expectations",
            "PASS  fill.impact                                  run     452 ms  2/2 expectations",
            "# … 10 lines omitted, all PASS",
            "PASS  fill.tick_rounding_sell                      run     238 ms  2/2 expectations",
            "",
            "group     fill         14/14",
            {"text": "total     14 cases, 14 passed, 0 failed, 0.5 s wall (31 workers)", "tone": "ok"},
        ], "pause": 1.2},
    ],
}

SWEEP = {
    "id": "walkthrough-sweep",
    "title": "A sweep, then a paired comparison",
    "subtitle": "Two values of one setting, one report each, compared seed by seed. Every point counts as a trial. Real output.",
    "terminal_title": "zsh — ARTHA-SIDDHI",
    "rows": 29,
    "steps": [
        {"title": "Sweep one setting", "text": "--sweep runs every listed value under one sweep id and stores a report per point."},
        {"title": "Count the trials", "text": "Each point reports trials = 2: both configurations count against the deflated Sharpe ratio."},
        {"title": "Compare by seed", "text": "artha compare pairs the reports by seed, so the market's own variation cancels."},
        {"title": "Read the interval", "text": "Mean difference with a 90 % bootstrap interval over seeds; three seeds say little."},
    ],
    "session": [
        {"cmd": "artha backtest --seeds 1..3 --sessions 20 --universe 100 --preset exercise --sweep policy.risk_per_trade=0.0025,0.005 --label walkthrough-sweep", "step": 0, "out": [
            {"text": "artha: expected peak memory about 420 MB (3 workers x 140 MB for 100 symbols)", "tone": "muted"},
            "sweep     sw_diuxcyevb777",
            "keys      policy.risk_per_trade",
        ]},
        {"cmd": "", "step": 1, "out": [
            "",
            {"text": "point  report               trades   net median   expectancy", "tone": "accent"},
            "1      bt_diuxcyevaah7          27       +0.66%         n<30",
            "2      bt_diuxcyevaap7          26       +0.61%         n<30",
            "# … columns omitted: sharpe and dsr are - (too few trades), trials 2 on",
            "# both points; values risk_per_trade=0.0025 (point 1) and 0.005 (point 2)",
        ]},
        {"cmd": "artha compare bt_diuxcyevaah7 bt_diuxcyevaap7", "step": 2, "out": [
            "compare   bt_diuxcyevaah7 (A) and bt_diuxcyevaap7 (B), paired by seed",
            "net_return",
            "  seed         A            B            B - A",
            "  1             +0.006594    +0.006066    -0.000528",
            "  2             +0.001639    +0.001639    +0.000000",
            "  3             +0.015275    +0.016007    +0.000732",
        ]},
        {"cmd": "", "step": 3, "out": [
            {"text": "  mean difference +0.000068, 90 % interval -0.000352 to +0.000488 (n = 3)", "tone": "accent"},
            "# … expectancy_r (undefined below 30 trades), max_drawdown and the per-seed trades rows omitted",
            "trades",
            {"text": "  mean difference -0.333333, 90 % interval -0.666667 to +0.000000 (n = 3)", "tone": "accent"},
            "# synthetic market: a statement about the code, not evidence about any real market",
        ], "pause": 1.2},
    ],
}

NULL_MARKET = {
    "id": "walkthrough-null-market",
    "title": "The null-market check: no edge where there is none",
    "subtitle": "make null-market runs the platform on a market with no directional term. Verdict lines from the run of 2026-12-20.",
    "terminal_title": "zsh — ARTHA-SIDDHI",
    "rows": 22,
    "steps": [
        {"title": "Run the check", "text": "Seeds 1–80, 60 sessions, 200 symbols on the null market, exercise preset; about 160 s."},
        {"title": "Power floor first", "text": "At least 300 trades and 1,000 entered cases, or the check is underpowered."},
        {"title": "Three conditions", "text": "C1–C3: each mean within 3 seed-clustered standard errors of its target."},
        {"title": "Default settings refuse", "text": "Check 2: with the default edge rule the null market gets 2 real plans in 600 seed-sessions."},
    ],
    "session": [
        {"cmd": "make null-market", "step": 0, "out": [
            "# … the three-market measurement table omitted",
            {"text": "check 1: null market, exercise preset, seeds 1-80 (80) x 60 sessions x 200 symbols; SE clustered by seed", "tone": "muted"},
        ]},
        {"cmd": "", "step": 1, "out": [
            {"text": "power floor: trades 383 (need 300), entered cases 1546 (need 1000), priced trades 383, priced cases 1546: PASS", "tone": "ok"},
        ]},
        {"cmd": "", "step": 2, "out": [
            "# columns condensed: target and smallest detectable edge left out (…)",
            {"text": "C1 trades, R before costs (mids) n 383 mean +0.0218 … SE 0.0650 z +0.34 … PASS", "tone": "ok"},
            {"text": "C2 trades, R after costs vs -cost n 383 mean -0.0705 … SE 0.0572 z +0.38 … PASS", "tone": "ok"},
            {"text": "C3 cases, R at mids n 1546 mean +0.0269 … SE 0.0382 z +0.71 … PASS", "tone": "ok"},
            {"text": "check 1 wall time 74.0 s", "tone": "muted"},
        ]},
        {"cmd": "", "step": 3, "out": [
            {"text": "check 2: null market, default configuration, seeds 1-10 x 60 sessions x 200 symbols", "tone": "muted"},
            "real plans 2, shadow plans 146, entered cases 118, observed target rate 0.229, mean stated p_target 0.269",
            "",
            {"text": "test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 156.96s", "tone": "ok"},
        ], "pause": 1.2},
    ],
}

SPECS = [FIRST_RUN, BACKTEST, CASES, SWEEP, NULL_MARKET]
