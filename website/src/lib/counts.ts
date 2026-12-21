import fs from "node:fs";
import path from "node:path";
import process from "node:process";

// Landing-page figures counted from the repository at build time (WP-48), so they cannot drift from the tree.
// Pages are bundled before they run, so import.meta.url is not the source folder: the build runs in website/.
const repo = path.resolve(process.cwd(), "..");
const read = (rel: string) => fs.readFileSync(path.join(repo, rel), "utf8");
const dirs = (rel: string) =>
  fs.readdirSync(path.join(repo, rel), { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);

/** Folders in crates/ (the `artha` binary in bins/ is not counted). */
export const crates = dirs("crates").length;

/** Variants of `RiskCode` in crates/artha-core/src/risk.rs: the checks of the risk gate (docs/09 §5). */
export const riskChecks = (() => {
  const src = read("crates/artha-core/src/risk.rs");
  const body = src.slice(src.indexOf("pub enum RiskCode {"));
  return body.slice(0, body.indexOf("\n}")).split("\n").filter((l) => /^\s{4}[A-Z]\w*,\s*$/.test(l)).length;
})();

/** `[[strategies]]` entries in config/strategies.toml (one is disabled by default). */
export const playbooks = (read("config/strategies.toml").match(/^\[\[strategies\]\]/gm) ?? []).length;

/** Case files of the case library, cases/<group>/<name>.toml, per group and in all. */
export const casesByGroup: Record<string, number> = Object.fromEntries(
  dirs("cases").map((g) => [g, fs.readdirSync(path.join(repo, "cases", g)).filter((f) => f.endsWith(".toml")).length]),
);
export const cases = Object.values(casesByGroup).reduce((a, b) => a + b, 0);
