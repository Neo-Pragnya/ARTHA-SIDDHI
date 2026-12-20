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

/** Tints map to the console's bucket colours in artha.css. */
export type Tint = "coral" | "lemon" | "lime" | "teal" | "lilac" | "sky" | "pink";

/**
 * Documentation sidebar: section → doc ids (paths under docs/ without .md). Docs not listed appear under "More".
 * A listed id whose file does not exist is skipped.
 */
export const DOC_NAV: { section: string; items: string[]; shapes: string; tint: Tint }[] = [
  { section: "Overview", items: ["README"], shapes: "", tint: "sky" },
  {
    section: "Guides",
    items: [
      "guides/getting-started",
      "guides/concepts",
      "guides/console-tour",
      "guides/configuration",
      "guides/backtesting",
      "guides/debugging",
      "guides/glossary",
    ],
    shapes: "",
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
    shapes: "",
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
    shapes: "",
    tint: "lilac",
  },
  { section: "Decisions", items: ["adr/README"], shapes: "", tint: "teal" },
  {
    section: "Plan",
    items: ["plan/work-packages", "plan/contract-changes", "plan/wp-32-33-follow-ups"],
    shapes: "",
    tint: "lemon",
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
    shapes: "",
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

/** The pipeline strip on the landing page: one stage per specification page. */
export const PIPELINE: { stage: string; text: string; href: string }[] = [
  { stage: "Market", text: "Seeded synthetic bars, quotes, halts, catalysts", href: "docs/05-mock-market/" },
  { stage: "Features", text: "Streaming indicators on completed bars", href: "docs/06-features-and-screener/" },
  { stage: "Screener", text: "Eligibility, ranking, rejection reasons", href: "docs/06-features-and-screener/#6-screener" },
  { stage: "Inference", text: "Volatility, regime, day type, P(target)", href: "docs/07-siddhi-inference/" },
  { stage: "Strategies", text: "Plans or recorded abstentions", href: "docs/08-strategies-and-plans/" },
  { stage: "Allocation", text: "Sizing against cash, caps and buckets", href: "docs/09-portfolio-and-risk/#4-sizing-and-allocation" },
  { stage: "Risk gate", text: "27 deterministic checks, every time", href: "docs/09-portfolio-and-risk/#5-risk-gate" },
  { stage: "Paper broker", text: "Conservative fills, costs, T+1 cash", href: "docs/10-paper-execution/" },
  { stage: "Evaluation", text: "R, calibration, deflated Sharpe", href: "docs/11-evaluation-and-backtest/" },
];

export const FEATURES: { title: string; text: string; href: string; tint: Tint }[] = [
  {
    title: "Deterministic kernel",
    text: "One synchronous core makes every decision. Same configuration and seed, same run, at any speed.",
    href: "docs/02-architecture/#3-the-kernel",
    tint: "sky",
  },
  {
    title: "Uncertainty is an output",
    text: "Probabilities carry an interval and a calibration status. Abstaining is a recorded, valid result.",
    href: "docs/07-siddhi-inference/#7-calibration",
    tint: "lilac",
  },
  {
    title: "Hidden truth, scored later",
    text: "The synthetic market writes out its hidden regimes and day types; inference never sees them, evaluation scores against them.",
    href: "docs/guides/concepts/#what-synthetic-means",
    tint: "teal",
  },
  {
    title: "A gate no model can skip",
    text: "No model output places an order. Every plan is sized, then checked against limits, data age, halts and caps.",
    href: "docs/09-portfolio-and-risk/#5-risk-gate",
    tint: "coral",
  },
  {
    title: "Honest evaluation",
    text: "Ratios need 30 trades, intervals come from a session bootstrap, and the deflated Sharpe counts every configuration tried.",
    href: "docs/11-evaluation-and-backtest/#4-how-far-to-trust-it",
    tint: "lemon",
  },
  {
    title: "A console that shows its work",
    text: "Eight keyboard-first screens: every plan's trail from proposal to fill, and why nothing was proposed.",
    href: "docs/guides/console-tour/",
    tint: "lime",
  },
];

/**
 * Landing-page figures. Each is counted from the repository; see the WP-41 report for how.
 * - Rust crates: folders in crates/ (the `artha` binary in bins/ is extra).
 * - Risk-gate checks: variants of RiskCode in crates/artha-core/src/risk.rs (docs/09 §5).
 * - Playbooks: [[strategies]] entries in config/strategies.toml (one is disabled by default).
 * - Console screens: docs/12 §6.1–6.8.
 * - Documentation pages: Markdown files under docs/.
 * - Rust tests: "test result" lines summed in the integration I-1 `make check` log.
 */
export const STATS: { label: string; value: string; tint: Tint }[] = [
  { label: "Rust crates", value: "14", tint: "sky" },
  { label: "Risk-gate checks", value: "27", tint: "coral" },
  { label: "Playbooks", value: "6", tint: "lemon" },
  { label: "Console screens", value: "8", tint: "lime" },
  { label: "Documentation pages", value: "38", tint: "lilac" },
  { label: "Rust tests passing", value: "394", tint: "teal" },
];

export const STATS_NOTE =
  "Counted from the repository: crates in crates/, RiskCode variants in artha-core, playbooks in config/strategies.toml, screens in the console specification, Markdown pages in docs/, and Rust tests passed in the last integration run of the Phase 1 branch.";

/** Route of a doc id: README files map to their folder, so docs/README.md is /docs/ and docs/adr/README.md is /docs/adr/. */
export function docRouteOf(id: string): string {
  if (id === "index" || id === "README") return "";
  return id.replace(/\/(?:README|index)$/, "");
}

export function docHref(base: string, id: string): string {
  const route = docRouteOf(id);
  return route ? `${base}docs/${route}/` : `${base}docs/`;
}
