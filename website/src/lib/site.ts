// Scaffolded by the astro-docs-site skill (scaffold_astro_docs.py), then tailored for ARTHA SIDDHI (WP-41).
// Everything the landing page and the sidebar show is configured here.

export const site = {
  name: "ARTHA SIDDHI",
  tagline: "Research and paper trading on a synthetic market",
  description:
    "ARTHA SIDDHI is a research and paper-trading platform: a deterministic Rust engine and a browser console, run on a synthetic US-equity market. Not investment advice.",
  repo: "https://github.com/Neo-Pragnya/ARTHA-SIDDHI",
  docsDir: "docs",
  eyebrow: "Phase 1 · synthetic market · paper trading only",
  headline: "Every decision, with its evidence",
  highlight: "and its uncertainty.",
  lede:
    "A Rust engine and a browser console that screen a synthetic US-equity market, state probabilities with their calibration, propose conditional trade plans, pass them through a deterministic risk gate and fill them on a simulated broker. Every step leaves evidence you can inspect.",
  install: "make run",
  ctas: [
    { label: "Get started", href: "docs/guides/getting-started/" },
    { label: "Read the specification", href: "docs/" },
  ],
  footer: "ARTHA SIDDHI · synthetic market · research and paper trading only · not investment advice",
  footerLinks: [
    { label: "Specification", href: "docs/" },
    { label: "GitHub ↗", href: "https://github.com/Neo-Pragnya/ARTHA-SIDDHI" },
  ],
} as const;

/** Header links. `match` is the path prefix that marks the link as current; the longest matching prefix wins. */
export const NAV: { label: string; href: string; match?: string }[] = [
  { label: "Guides", href: "docs/guides/getting-started/", match: "docs/guides/" },
  { label: "Examples", href: "docs/examples/", match: "docs/examples/" },
  { label: "Specification", href: "docs/", match: "docs/" },
  { label: "Decisions", href: "docs/adr/", match: "docs/adr/" },
  { label: "GitHub ↗", href: "https://github.com/Neo-Pragnya/ARTHA-SIDDHI" },
];

import type { SigilKind } from "../components/Sigil.astro";

/** Tints map to the console's bucket colours in artha.css. */
export type Tint = "coral" | "lemon" | "lime" | "teal" | "lilac" | "sky" | "pink";

/**
 * Documentation sidebar: section → doc ids (paths under docs/ without .md). Docs not listed appear under "More".
 * A listed id whose file does not exist is skipped.
 */
export const DOC_NAV: { section: string; items: string[]; sigil: SigilKind; tint: Tint }[] = [
  { section: "Overview", items: ["README"], sigil: "overview", tint: "sky" },
  {
    section: "Guides",
    items: [
      "guides/getting-started",
      "guides/concepts",
      "guides/walkthroughs",
      "guides/console-tour",
      "guides/configuration",
      "guides/backtesting",
      "guides/debugging",
      "guides/glossary",
    ],
    sigil: "guides",
    tint: "lime",
  },
  {
    section: "Examples",
    items: [
      "examples/README",
      "examples/catalogue",
      "examples/playbook",
      "examples/abstain",
      "examples/rules",
      "examples/shadow",
      "examples/calibration",
      "examples/sizing",
      "examples/allocation",
      "examples/risk",
      "examples/fill",
      "examples/order",
      "examples/ledger",
      "examples/limits",
      "examples/market",
      "examples/evaluation",
      "examples/time",
    ],
    sigil: "examples",
    tint: "pink",
  },
  {
    section: "Specification",
    items: [
      "01-vision-and-scope",
      "02-architecture",
      "03-contracts",
      "04-api",
      "05-mock-market",
      "06-features-and-screener",
      "07-siddhi-inference",
      "08-strategies-and-plans",
      "09-portfolio-and-risk",
      "10-paper-execution",
      "11-evaluation-and-backtest",
      "12-frontend",
      "13-testing-and-gates",
      "14-roadmap",
    ],
    sigil: "spec",
    tint: "lilac",
  },
  { section: "Decisions", items: ["adr/README"], sigil: "decisions", tint: "teal" },
  {
    section: "Plan",
    items: [
      "plan/progress",
      "plan/findings",
      "plan/work-packages",
      "plan/contract-changes",
      "plan/wp-32-33-follow-ups",
      "plan/wp-44-45-after-acceptance",
      "plan/wp-47-honest-probabilities",
      "plan/wp-46-case-library",
    ],
    sigil: "plan",
    tint: "lemon",
  },
  {
    section: "Package records",
    items: [
      "plan/reports/README",
      "plan/reports/wp-00",
      "plan/reports/wp-01",
      "plan/reports/wp-10",
      "plan/reports/wp-11",
      "plan/reports/wp-12",
      "plan/reports/wp-13",
      "plan/reports/wp-14",
      "plan/reports/wp-15",
      "plan/reports/wp-16",
      "plan/reports/wp-17",
      "plan/reports/wp-18",
      "plan/reports/integration-1",
      "plan/reports/wp-20",
      "plan/reports/wp-21",
      "plan/reports/wp-22",
      "plan/reports/console-integration",
      "plan/reports/wp-30",
      "plan/reports/wp-31",
      "plan/reports/integration-2",
      "plan/reports/wp-32",
      "plan/reports/wp-33",
      "plan/reports/wp-40",
      "plan/reports/wp-41",
      "plan/reports/wp-42",
      "plan/reports/wp-43",
      "plan/reports/wp-44",
      "plan/reports/wp-47",
      "plan/reports/wp-46a",
      "plan/reports/wp-46b",
      "plan/reports/wp-46c",
      "plan/reports/wp-45",
      "plan/reports/wp-48",
    ],
    sigil: "records",
    tint: "sky",
  },
  {
    section: "Research notes",
    items: [
      "research/README",
      "research/00-identity",
      "research/01-product-vision",
      "research/02-volatility-indicators",
      "research/03-pump-and-dump-detection",
      "research/04-options-volatility-analysis",
      "research/05-news-and-catalysts",
      "research/06-system-architecture",
      "research/07-rust-backend",
      "research/08-frontend",
      "research/09-data-sources-and-cost",
      "research/10-mock-data",
      "research/11-api-spec",
      "research/12-roadmap-and-testing",
    ],
    sigil: "research",
    tint: "coral",
  },
];

/** Sidebar titles. Pages not listed use their first heading. */
export const DOC_TITLES: Record<string, string> = {
  README: "Specification index",
  "adr/README": "Decision records",
  "research/README": "About the research notes",
  "guides/getting-started": "Getting started",
  "guides/concepts": "Concepts",
  "guides/walkthroughs": "Walkthroughs",
  "guides/console-tour": "Console tour",
  "guides/configuration": "Configuration",
  "guides/backtesting": "Backtesting",
  "guides/debugging": "Debugging",
  "examples/README": "About the examples",
  "examples/catalogue": "Case catalogue",
  "examples/playbook": "Playbooks",
  "examples/abstain": "Abstentions",
  "examples/rules": "Common rules",
  "examples/shadow": "Shadow plans",
  "examples/calibration": "Calibration",
  "examples/sizing": "Sizing",
  "examples/allocation": "Allocation",
  "examples/risk": "Risk gate",
  "examples/fill": "Fills",
  "examples/order": "Order life cycle",
  "examples/ledger": "Ledger",
  "examples/limits": "Loss limits and kill switch",
  "examples/market": "Market and inference",
  "examples/evaluation": "Evaluation",
  "examples/time": "Time",
  "guides/glossary": "Glossary",
  "01-vision-and-scope": "01 · Vision and scope",
  "02-architecture": "02 · Architecture",
  "03-contracts": "03 · Contracts",
  "04-api": "04 · API",
  "05-mock-market": "05 · Synthetic market",
  "06-features-and-screener": "06 · Features and screener",
  "07-siddhi-inference": "07 · SIDDHI inference",
  "08-strategies-and-plans": "08 · Strategies and plans",
  "09-portfolio-and-risk": "09 · Portfolio and risk",
  "10-paper-execution": "10 · Paper execution",
  "11-evaluation-and-backtest": "11 · Evaluation and backtest",
  "12-frontend": "12 · Console",
  "13-testing-and-gates": "13 · Testing and gates",
  "14-roadmap": "14 · Roadmap",
  "plan/work-packages": "Work packages",
  "plan/contract-changes": "Contract changes",
  "plan/wp-32-33-follow-ups": "WP-32 and WP-33 follow-ups",
  "plan/progress": "Status board",
  "plan/findings": "Findings log",
  "plan/wp-44-45-after-acceptance": "WP-44 and WP-45",
  "plan/wp-47-honest-probabilities": "WP-47 honest probabilities",
  "plan/wp-46-case-library": "WP-46 case library",
  "plan/reports/README": "About the records",
  "research/00-identity": "00 · Identity document",
  "research/01-product-vision": "01 · Product vision",
  "research/02-volatility-indicators": "02 · Volatility indicators",
  "research/03-pump-and-dump-detection": "03 · Pump-and-dump detection",
  "research/04-options-volatility-analysis": "04 · Options volatility analysis",
  "research/05-news-and-catalysts": "05 · News and catalysts",
  "research/06-system-architecture": "06 · System architecture",
  "research/07-rust-backend": "07 · Rust backend",
  "research/08-frontend": "08 · Frontend",
  "research/09-data-sources-and-cost": "09 · Data sources and cost",
  "research/10-mock-data": "10 · Mock data",
  "research/11-api-spec": "11 · API specification",
  "research/12-roadmap-and-testing": "12 · Roadmap and testing",
};

/** The living pipeline on the landing page: one stage per specification page, with what it passes on. */
export const PIPELINE: { stage: string; text: string; href: string; sigil: SigilKind; tint: Tint; passes: string }[] = [
  { stage: "Market", text: "Seeded synthetic bars, quotes, halts, catalysts", href: "docs/05-mock-market/", sigil: "market", tint: "sky", passes: "bars" },
  { stage: "Features", text: "Streaming indicators on completed bars", href: "docs/06-features-and-screener/", sigil: "features", tint: "teal", passes: "features" },
  { stage: "Screener", text: "Eligibility, ranking, rejection reasons", href: "docs/06-features-and-screener/#6-screener", sigil: "screener", tint: "teal", passes: "candidates" },
  { stage: "Inference", text: "Volatility, regime, day type, P(target)", href: "docs/07-siddhi-inference/", sigil: "inference", tint: "lilac", passes: "P(target)" },
  { stage: "Strategies", text: "Plans or recorded abstentions", href: "docs/08-strategies-and-plans/", sigil: "strategies", tint: "lemon", passes: "plan" },
  { stage: "Allocation", text: "Sizing against cash, caps and buckets", href: "docs/09-portfolio-and-risk/#4-sizing-and-allocation", sigil: "allocation", tint: "lime", passes: "sized plan" },
  { stage: "Risk gate", text: "27 deterministic checks, every time", href: "docs/09-portfolio-and-risk/#5-risk-gate", sigil: "risk", tint: "coral", passes: "approved" },
  { stage: "Paper broker", text: "Conservative fills, costs, T+1 cash", href: "docs/10-paper-execution/", sigil: "broker", tint: "sky", passes: "fills" },
  { stage: "Evaluation", text: "R, calibration, deflated Sharpe", href: "docs/11-evaluation-and-backtest/", sigil: "evaluation", tint: "pink", passes: "R" },
];

export const FEATURES: { title: string; text: string; href: string; tint: Tint; sigil: SigilKind }[] = [
  {
    title: "Deterministic kernel",
    text: "One synchronous core makes every decision. Same configuration and seed, same run, at any speed.",
    href: "docs/02-architecture/#3-the-kernel",
    tint: "sky", sigil: "overview",
  },
  {
    title: "Uncertainty is an output",
    text: "Probabilities carry an interval and a calibration status. Abstaining is a recorded, valid result.",
    href: "docs/07-siddhi-inference/#7-calibration",
    tint: "lilac", sigil: "inference",
  },
  {
    title: "Hidden truth, scored later",
    text: "The synthetic market writes out its hidden regimes and day types; inference never sees them, evaluation scores against them.",
    href: "docs/guides/concepts/#what-synthetic-means",
    tint: "teal", sigil: "research",
  },
  {
    title: "A gate no model can skip",
    text: "No model output places an order. Every plan is sized, then checked against limits, data age, halts and caps.",
    href: "docs/09-portfolio-and-risk/#5-risk-gate",
    tint: "coral", sigil: "risk",
  },
  {
    title: "Honest evaluation",
    text: "Ratios need 30 trades, intervals come from a session bootstrap, and the deflated Sharpe counts every configuration tried.",
    href: "docs/11-evaluation-and-backtest/#4-how-far-to-trust-it",
    tint: "lemon", sigil: "evaluation",
  },
  {
    title: "A console that shows its work",
    text: "Eight keyboard-first screens: every plan's trail from proposal to fill, and why nothing was proposed.",
    href: "docs/guides/console-tour/",
    tint: "lime", sigil: "plan",
  },
];

/**
 * Landing-page figures. Counted from the repository when the site is built (src/lib/counts.ts), except two that
 * cannot be read from files:
 * - Console screens: docs/12 §6.1–6.8.
 * - Rust tests passing: "test result" lines summed in the `make check` log of the final gate from a clean clone (WP-45).
 */
export function stats(c: { crates: number; riskChecks: number; playbooks: number; docs: number; cases: number }) {
  const out: { label: string; value: string; tint: Tint }[] = [
    { label: "Rust crates", value: String(c.crates), tint: "sky" },
    { label: "Risk-gate checks", value: String(c.riskChecks), tint: "coral" },
    { label: "Playbooks", value: String(c.playbooks), tint: "lemon" },
    { label: "Console screens", value: "8", tint: "lime" },
    { label: "Documentation pages", value: String(c.docs), tint: "lilac" },
    { label: "Rust tests passing", value: "548", tint: "teal" },
    { label: "Worked examples", value: String(c.cases), tint: "pink" },
  ];
  return out;
}

export const STATS_NOTE =
  "Counted from the repository when this site was built: crates in crates/, RiskCode variants in artha-core, playbooks in config/strategies.toml, Markdown pages in docs/ and the cases of the case library; the console's screens from its specification, and Rust tests passed in the final gate from a clean clone (WP-45).";

/** Route of a doc id: README files map to their folder, so docs/README.md is /docs/ and docs/adr/README.md is /docs/adr/. */
export function docRouteOf(id: string): string {
  if (id === "index" || id === "README") return "";
  return id.replace(/\/(?:README|index)$/, "");
}

export function docHref(base: string, id: string): string {
  const route = docRouteOf(id);
  return route ? `${base}docs/${route}/` : `${base}docs/`;
}
