"""Architecture and concept flows of the documentation (WP-48).

Each diagram plays its numbered flow: a labelled packet travels each arrow in the order things happen, the
destination pings and the caption bar reads the step. Every sentence below is taken from the specification page
named in the spec's comment; when the system changes, change the sentence here and run `make flows` (never edit an
SVG by hand). `make flows-check` fails when a committed SVG no longer matches this file.

Engine: tools/flows/archlib.py (concept-card mode). Grid cells are 168 x 128 px; keep diagrams about 5.5 columns
wide so they read at page width. A colour "a|b" is (light theme | dark theme).
"""
from archlib import Flow, Group, Node, Spec

# Card headers (white text on them in both themes) and meaningful line colours.
SKY, TEAL, LILAC, AMBER, LIME, CORAL, PINK, INK, INDIGO = (
    "#2f5fc4|#3b64c8", "#0e6f86|#11788f", "#6a45bd|#7350c4", "#8a5a0f|#94641a", "#4a7419|#527f1f",
    "#b23a1e|#b8432a", "#b0334d|#b63e57", "#2a3140|#2f3a4d", "#3d4fd6|#4757d4",
)
GOOD, BAD, SHADOW = "#1c6e45|#4cc38a", "#c0392b|#ff7b72", "#8a5a0f|#e3b341"


def card(id, title, body, x, y, color, w=1.55, sub="", **kw):
    return Node(id, title, body=body, x=x, y=y, color=color, w=w, sub=sub, **kw)


# 1 - System architecture (docs/02 §1, §5, §6, §8) ---------------------------------------------------------------
SYSTEM = Spec(
    id="system-architecture",
    title="One process: an async shell around a deterministic kernel",
    subtitle="The shell feeds market events in and carries output events out; only the kernel decides. (docs/02 §1)",
    cols=5.6, rows=3.1,
    groups=[
        Group("shell", "Async shell · tokio, files, sockets, wall clock", -0.12, -0.2, 5.05, 2.22, "shell"),
        Group("kernel", "Deterministic kernel · no I/O, no async", 1.62, -0.02, 3.0, 2.0, "kernel"),
    ],
    nodes=[
        card("provider", "Market provider", ["synthetic market from", "(configuration, seed)"], 0.25, 0.25, SKY, w=1.45),
        card("clock", "Clock", ["virtual: pause, step,", "1×–600×, max"], 0.25, 1.75, INK, w=1.45),
        card("decide", "Features → inference", ["features, screener,", "SIDDHI inference"], 2.3, 0.2, TEAL, w=1.5),
        card("plan", "Plans → risk gate", ["strategies, allocation,", "27-check risk gate"], 2.3, 1.0, CORAL, w=1.5),
        card("exec", "Broker → ledger", ["paper fills, ledger,", "evaluation"], 2.3, 1.8, LILAC, w=1.5),
        card("store", "SQLite store", ["one writer, WAL;", "bars never stored"], 4.5, 0.25, AMBER, w=1.45),
        card("api", "REST + WebSocket", ["snapshots, broadcast", "hub, commands"], 4.5, 1.75, INDIGO, w=1.45),
        card("console", "Console", ["eight screens in", "the browser"], 4.5, 3.05, PINK, w=1.45),
    ],
    flows=[
        Flow(1, "provider", "decide", "Each minute close arrives as one batch: bars, quotes, halts and catalysts",
             packet="bars"),
        Flow(2, "clock", "decide", "The virtual clock lets the next batch in only when its time has come",
             sp="r", dp="l", do=18, mid=0.55, packet="tick"),
        Flow(3, "decide", "plan", "Inside one step, features and P(target) pass on to the playbooks and the gate",
             packet="P(target)", badge_at=0.5),
        Flow(4, "plan", "exec", "Approved plans become bracket orders for the paper broker", packet="orders", badge_at=0.5),
        Flow(5, "exec", "store", "Output events go to the single SQLite writer and are never dropped",
             sp="r", dp="l", via=3.2, so=-8, packet="events", badge_at=0.7),
        Flow(6, "exec", "api", "The same events reach the broadcast hub and the console's WebSocket",
             sp="r", dp="l", via=3.2, so=8, packet="events", badge_at=0.75),
        Flow(7, "api", "console", "The console reads snapshots and sends commands", bidir=True, packet="JSON"),
        Flow(8, "api", "plan", "Commands (clock, manual order, kill switch) join the event order at the next step",
             sp="l", dp="r", so=-18, dashed=True, color=SHADOW, packet="command", via=3.62, badge_at=0.72),
    ],
)

# 2 - One minute close through the kernel (docs/02 §3, §4) ---------------------------------------------------------
MINUTE = Spec(
    id="minute-close",
    title="One minute close through the kernel",
    subtitle="Stages run in this order inside one step, so the output order is fixed. The broker runs first. (docs/02 §4)",
    cols=5.6, rows=3.3,
    groups=[Group("step", "Kernel::step(MinuteClose)", -0.2, -0.62, 4.95, 2.62, "kernel")],
    nodes=[
        card("broker", "1 · Broker", ["fills working orders", "on this bar"], 0.45, 0.15, SKY, w=1.2),
        card("ledger", "2 · Ledger", ["fills; settlement", "at session open"], 1.75, 0.15, LILAC, w=1.2),
        card("manage", "3 · Positions", ["time stop, flat_by,", "invalidation exits"], 3.05, 0.15, INK, w=1.2),
        card("features", "4 · Features", ["indicators on", "completed bars"], 4.35, 0.15, TEAL, w=1.2),
        card("screener", "5 · Screener", ["every 5 minutes:", "eligible, ranked"], 4.35, 1.3, TEAL, w=1.2),
        card("infer", "6 · Inference", ["volatility, regime,", "P(target) ± interval"], 3.05, 1.3, LILAC, w=1.2),
        card("strat", "7 · Strategies", ["a plan or a", "recorded abstention"], 1.75, 1.3, AMBER, w=1.2),
        card("alloc", "8 · Allocation", ["size against cash,", "caps and buckets"], 0.45, 1.3, LIME, w=1.2),
        card("gate", "9 · Risk gate", ["27 checks, all run", "every time"], 0.45, 2.45, CORAL, w=1.2),
        card("orders", "10 · Orders", ["entry + stop +", "target (OCO)"], 1.75, 2.45, INDIGO, w=1.2),
        card("next", "Next minute close", ["stage 1 can fill", "them, no earlier"], 3.05, 2.45, INK, w=1.2),
        card("eval", "11 · Evaluation", ["on position close;", "summary at close"], 4.35, 2.45, PINK, w=1.2),
        card("reject", "Rejected", ["every failed check", "recorded"], 0.45, 3.55, BAD, w=1.2),
    ],
    flows=[
        Flow(1, "broker", "ledger", "The broker fills working orders against this bar first: the look-ahead barrier", packet="fills"),
        Flow(2, "ledger", "manage", "Fills post to the ledger; positions update", packet="positions"),
        Flow(3, "manage", "features", "Open positions are checked for their exits before anything new", packet="exits"),
        Flow(4, "features", "screener", "Features of the completed bar feed the screener on its 5-minute scan", packet="features"),
        Flow(5, "screener", "infer", "Eligible, ranked candidates go to inference", packet="candidates"),
        Flow(6, "infer", "strat", "Inference states P(target) with its interval and calibration status", packet="P(target)"),
        Flow(7, "strat", "alloc", "Each eligible playbook proposes a plan or records why it abstained", packet="plans"),
        Flow(8, "alloc", "gate", "Allocation sizes the live proposals against cash, caps and buckets", packet="sized"),
        Flow(9, "gate", "orders", "A plan that passes all 27 checks becomes a bracket of orders", color=GOOD, packet="approved"),
        Flow(10, "gate", "reject", "A plan that fails any check is rejected; the decision lists every check",
             dashed=True, color=BAD, packet="rejected"),
        Flow(11, "orders", "next", "New orders wait for the next bar: an order made now cannot fill on this one",
             dashed=True, color=SHADOW, packet="wait"),
        Flow(12, "ledger", "eval", "When a position returns to zero, evaluation scores the trade in R",
             sp="t", dp="r", points=[(None, -0.42), (5.05, -0.42)], packet="trade", badge_at=0.08),
    ],
)

# 3 - A plan's life (docs/08 §3.1, docs/09 §2 and §5, docs/10 §2 and §6, docs/07 §7.1, docs/11 §2) ------------------
PLAN = Spec(
    id="plan-life",
    title="A plan's life, from proposal to calibration",
    subtitle="Real plans go through the gate and the broker; shadow plans are only followed. Both outcomes teach calibration.",
    cols=5.6, rows=3.55,
    nodes=[
        card("proposal", "Proposal", ["entry, stop, target,", "P(target), exp R"], 0.55, 0.2, AMBER, w=1.3),
        card("alloc", "Allocation", ["sized by risk; cash,", "caps, bucket room"], 2.0, 0.2, LIME, w=1.3),
        card("gate", "Risk gate", ["27 checks, no short", "circuit"], 3.45, 0.2, CORAL, w=1.3),
        card("orders", "Bracket orders", ["entry; stop and target", "held, one OCO group"], 4.9, 0.2, INDIGO, w=1.3),
        card("reject", "Rejected", ["reason recorded;", "nothing reserved"], 3.45, -0.95, BAD, w=1.3),
        card("fills", "Fills", ["conservative fill", "rules, costs"], 4.9, 1.45, SKY, w=1.3),
        card("ledger", "Ledger", ["reserve, buy; a sale is", "unsettled until T+1"], 3.45, 1.45, LILAC, w=1.3),
        card("trade", "Trade", ["net P&L over planned", "risk = R"], 2.0, 1.45, PINK, w=1.3),
        card("shadow", "Shadow plan", ["failed edge or cap;", "never sized or sent"], 0.55, 1.45, SHADOW, w=1.3),
        card("resolve", "Resolution", ["Target, Stop, Timeout", "or NotEntered"], 2.0, 2.7, INK, w=1.3),
        card("calib", "Calibration", ["maps refit at the", "next session open"], 3.45, 2.7, TEAL, w=1.3),
    ],
    flows=[
        Flow(1, "proposal", "alloc", "A playbook proposes a long plan with an entry, a stop and a target", packet="plan"),
        Flow(2, "alloc", "gate", "Allocation sizes it from the risk per trade and the room left", packet="qty"),
        Flow(3, "gate", "orders", "All 27 checks pass: cash is reserved and three orders go out", color=GOOD, packet="approved"),
        Flow(4, "gate", "reject", "Any failed check rejects it, with the value and limit of every check",
             dashed=True, color=BAD, packet="rejected"),
        Flow(5, "orders", "fills", "The entry fills on a later bar; the stop and target then work", packet="fill"),
        Flow(6, "fills", "ledger", "Buys spend settled cash; sale proceeds settle on the next trading day", packet="T+1"),
        Flow(7, "ledger", "trade", "When the position is flat the trade is scored in R after costs", packet="R"),
        Flow(8, "proposal", "shadow", "A well-formed setup that fails the edge rule or the cap becomes a shadow plan",
             dashed=True, color=SHADOW, packet="shadow"),
        Flow(9, "shadow", "resolve", "The shadow tracker follows it with the same fill rules, one share",
             sp="b", dp="l", dashed=True, color=SHADOW, packet="1 share"),
        Flow(10, "trade", "resolve", "The real plan is resolved too: target, stop, timeout or not entered", packet="outcome"),
        Flow(11, "resolve", "calib", "Every resolved case, real or shadow, enters the calibration set", color=GOOD, packet="case"),
        Flow(12, "calib", "proposal", "Tomorrow's P(target) comes from maps fitted on these cases",
             sp="b", dp="l", points=[(None, 3.28), (-0.2, 3.28), (-0.2, None)], dashed=True, packet="P(target)",
             badge_at=0.35),
    ],
)

# 4 - Calibration life cycle (docs/07 §7, docs/08 §3.1, docs/11 §8) --------------------------------------------------
CALIBRATION = Spec(
    id="calibration-life",
    title="How a probability earns its calibration",
    subtitle="Cases come from burn-in and shadow plans as well as trades; the status follows the count of resolved cases. (docs/07 §7)",
    cols=5.6, rows=2.9,
    nodes=[
        card("burnin", "Burn-in", ["20 sessions before the", "first reported day;", "every setup is a shadow"], 0.2, 0.25, INK, w=1.45),
        card("cases", "Resolved cases", ["real and shadow plans", "that entered and", "resolved before today"], 1.85, 0.25, TEAL, w=1.45),
        card("uncal", "Uncalibrated", ["n < 20: raw p plus a", "level correction,", "interval ±0.15"], 3.5, 0.25, CORAL, w=1.45),
        card("shrunk", "Shrunk", ["20 ≤ n < 100: isotonic", "map pulled to the base", "rate (k = 50), widened"], 3.5, 1.6, AMBER, w=1.45),
        card("calibrated", "Calibrated", ["n ≥ 100: isotonic map,", "90 % Wilson interval", "per block"], 1.85, 1.6, LIME, w=1.45),
        card("offsets", "Playbook offsets", ["a playbook with few", "cases shifts the pooled", "map, and widens it"], 0.2, 1.6, LILAC, w=1.45),
        card("used", "P(target) used", ["edge rule, Kelly sizing,", "the plan's evidence"], 5.1, 0.95, INDIGO, w=1.4),
    ],
    flows=[
        Flow(1, "burnin", "cases", "Burn-in resolves shadow plans before the first reported session", packet="shadow"),
        Flow(2, "cases", "uncal", "Below 20 pooled cases the raw probability is corrected towards the observed level",
             packet="n < 20"),
        Flow(3, "uncal", "shrunk", "From 20 cases an isotonic map is fitted and shrunk towards the overall rate",
             packet="n ≥ 20"),
        Flow(4, "shrunk", "calibrated", "From 100 cases the map is used as fitted, with Wilson intervals", packet="n ≥ 100"),
        Flow(5, "calibrated", "offsets", "Playbooks without their own map get an empirical-Bayes offset", packet="offset"),
        Flow(6, "uncal", "used", "Maps and offsets are fitted at session open and frozen for the session",
             sp="r", dp="t", packet="p, lo, hi", so=-10, do=-20),
        Flow(7, "shrunk", "used", "The stated probability carries its interval and status into every plan",
             sp="r", dp="b", packet="status", do=-20),
        Flow(8, "used", "cases", "Each plan resolves and becomes a case for tomorrow's fit",
             sp="t", dp="t", via=-0.42, dashed=True, color=SHADOW, packet="new case", so=20, badge_at=0.5),
    ],
)

# 5 - Paper and backtest: one kernel, two drivers (docs/02 §5, §6, docs/11 §8, docs/13 §3) --------------------------
DRIVERS = Spec(
    id="paper-and-backtest",
    title="Same kernel, two drivers",
    subtitle="Paper runs pace the virtual clock for the console; backtests run it flat out. Same configuration and seed, same output.",
    cols=5.6, rows=3.2,
    nodes=[
        card("config", "Configuration + seed", ["resolved TOML, hashed", "into config_hash"], 0.25, 1.0, INK, w=1.45),
        card("market", "Synthetic market", ["a pure function of", "(market config, seed)"], 1.85, 1.0, SKY, w=1.4),
        card("paper", "Paper driver", ["a task; paced clock;", "commands between steps"], 3.4, 0.0, INDIGO, w=1.45),
        card("kernel", "Kernel::step", ["the same deterministic", "kernel in both"], 3.4, 1.0, TEAL, w=1.45),
        card("backtest", "Backtest driver", ["a blocking loop per", "seed on a worker pool"], 3.4, 2.0, AMBER, w=1.45),
        card("console", "Store + console", ["events stored; frames", "to the browser"], 5.0, 0.0, PINK, w=1.4),
        card("report", "Backtest report", ["per seed: trades, R,", "output hash; trials"], 5.0, 2.0, LIME, w=1.4),
    ],
    flows=[
        Flow(1, "config", "market", "The resolved configuration and the seed define the market", packet="seed"),
        Flow(2, "market", "paper", "In a paper run, batches enter when the paced virtual clock allows", sp="t", dp="l", packet="batch"),
        Flow(3, "market", "backtest", "In a backtest, batches enter as fast as the kernel takes them", sp="b", dp="l", packet="batch"),
        Flow(4, "paper", "kernel", "The paper driver calls step and publishes a snapshot after each", packet="step", so=-30, do=-30),
        Flow(5, "backtest", "kernel", "The backtest driver calls the same step", packet="step", so=30, do=30),
        Flow(6, "kernel", "console", "In a paper run the output goes to the store and the console", sp="r", dp="b", so=-12, packet="events"),
        Flow(7, "kernel", "report", "In a backtest it becomes per-seed results and the report", sp="r", dp="t", so=12, packet="results"),
        Flow(8, "report", "config", "Rerun from the stored configuration (artha reproduce): the output hash must match",
             sp="b", dp="b", via=2.72, dashed=True, color=GOOD, packet="same hash", badge_at=0.5),
    ],
)

SPECS = [SYSTEM, MINUTE, PLAN, CALIBRATION, DRIVERS]
