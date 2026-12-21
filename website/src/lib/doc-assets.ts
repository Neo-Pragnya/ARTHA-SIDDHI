import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import type { AstroIntegration } from "astro";

// The animated flow and walkthrough SVGs (docs/assets/flows/, WP-48) are served as plain files at
// /docs/assets/flows/<name>.svg instead of going through Astro's image pipeline, so that:
// - their CSS and SMIL animation reach the browser untouched;
// - the page can swap to the `.dark.svg` twin when the site theme is dark (both files are always present);
// - "Open full size" can link to a stable address (a 1,100 px diagram is hard to read at phone width).
// remark-flow-images.ts points the Markdown images here; this integration copies the files at build time and serves
// them in `astro dev`.
const docsRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../docs");
export const FLOWS_DIR = "assets/flows";

function flowFiles(): string[] {
  const folder = path.join(docsRoot, FLOWS_DIR);
  if (!fs.existsSync(folder)) return [];
  return fs.readdirSync(folder).filter((n) => n.toLowerCase().endsWith(".svg")).map((n) => `${FLOWS_DIR}/${n}`);
}

/** True when an absolute file path is one of the served flow SVGs. */
export function isFlowFile(filePath: string): boolean {
  const rel = path.relative(docsRoot, filePath).replace(/\\/g, "/");
  return flowFiles().includes(rel);
}

export function docAssets(): AstroIntegration {
  return {
    name: "doc-assets",
    hooks: {
      "astro:server:setup": ({ server }) => {
        const base = (process.env.SITE_BASE ?? "/").replace(/\/+$/, "");
        server.middlewares.use((req, res, next) => {
          const url = decodeURIComponent((req.url ?? "").split("?")[0] ?? "");
          const prefix = `${base}/docs/`;
          if (!url.startsWith(prefix)) return next();
          const rel = url.slice(prefix.length);
          if (!flowFiles().includes(rel)) return next();
          res.setHeader("Content-Type", "image/svg+xml");
          fs.createReadStream(path.join(docsRoot, rel)).pipe(res);
        });
      },
      "astro:build:done": ({ dir }) => {
        const out = fileURLToPath(dir);
        for (const rel of flowFiles()) {
          const target = path.join(out, "docs", rel);
          fs.mkdirSync(path.dirname(target), { recursive: true });
          fs.copyFileSync(path.join(docsRoot, rel), target);
        }
      },
    },
  };
}
