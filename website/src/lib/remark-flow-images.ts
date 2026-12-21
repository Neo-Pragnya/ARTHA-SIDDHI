import path from "node:path";
import type { Root } from "mdast";
import type { Plugin } from "unified";
import { isFlowFile } from "./doc-assets";

// Images of the animated flows and walkthroughs (docs/assets/flows/*.svg) are written in pairs, so GitHub shows the
// one that matches its theme:
//   ![Alt](../assets/flows/x.svg#gh-light-mode-only)
//   ![Alt](../assets/flows/x.dark.svg#gh-dark-mode-only)
// On the site the dark twin is dropped and the light image points at its served copy (/docs/assets/flows/x.svg,
// see doc-assets.ts); the page script swaps in x.dark.svg when the site theme is dark and adds the frame,
// "Expand" and "Open full size". Other images are left to Astro.
const siteBase = process.env.SITE_BASE ?? "/";
const basePrefix = siteBase === "/" ? "" : `/${siteBase.replace(/^\/+|\/+$/g, "")}`;

interface MdNode {
  type: string;
  url?: string;
  children?: MdNode[];
  data?: { hProperties?: Record<string, string> };
}

export const remarkFlowImages: Plugin<[], Root> = () => (tree, file) => {
  const source = file.history[0];
  if (!source || !path.isAbsolute(source)) return;
  const walk = (node: MdNode) => {
    if (!Array.isArray(node.children)) return;
    node.children = node.children.filter((child) => {
      if (child.type === "image" && typeof child.url === "string" && !/^(?:[a-z][a-z\d+.-]*:|\/)/i.test(child.url)) {
        const [pathname, fragment = ""] = child.url.split("#");
        const target = path.resolve(path.dirname(source), pathname ?? "");
        if (isFlowFile(target)) {
          if (fragment === "gh-dark-mode-only") return false;
          child.url = `${basePrefix}/docs/assets/flows/${path.basename(target)}`;
          child.data = { ...child.data, hProperties: { ...child.data?.hProperties, loading: "lazy", decoding: "async" } };
        }
      }
      walk(child);
      return true;
    });
  };
  walk(tree as unknown as MdNode);
};
