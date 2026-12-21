# website — the documentation site

An Astro site that reads `../docs` directly through a content collection, so the Markdown in `docs/` stays the single source. It is published to GitHub Pages by `.github/workflows/docs-site.yml`. Push events have not been starting runs in this repository, so publish with `make publish` (pushes `phase-1` and `main`, then starts the workflow by hand); a schedule every three hours also deploys `main` whenever the live site is behind it.

## Commands

| Command | What it does |
|---|---|
| `make docs-site` | checks the flow SVGs are fresh, runs `astro check` and the build with `SITE_BASE=/ARTHA-SIDDHI/`, then `scripts/check_site.py` (fails on any broken link or missing anchor) |
| `make docs-serve` | `astro dev` on 127.0.0.1:4321 |
| `make flows` | regenerates every animated SVG in `docs/assets/flows/` from its source |
| `make flows-check` | fails if a committed SVG differs from its source, or if an SVG has no source |

Add `?theme=light` or `?theme=dark` to a URL to force a theme, and `?motion=static` to freeze every animation (both are for screenshots).

## Animated flows and terminal walkthroughs

Every SVG under `docs/assets/flows/` is generated. Never edit one by hand.

- **Architecture flows** come from `docs/assets/flows/src/concepts.py`. Each one is a `Spec` of nodes, groups and numbered flows, drawn by `tools/flows/archlib.py`.
- **Terminal walkthroughs** come from `docs/assets/flows/src/walkthroughs.py`. They are drawn by `tools/flows/term_flow.py`, and their output is pasted from real runs. To change one, run the commands again, paste the new output into the source, and run `make flows`.
- `tools/flows/build.py` writes two files per id: `<id>.svg` for the light theme and `<id>.dark.svg` for the dark one. It also deletes SVGs that no longer have a source.

The tools use only the Python standard library. The SVGs contain no script: flows animate with SMIL and walkthroughs with CSS keyframes, so they play on GitHub as well as on the site.

### Embedding a flow in a page

Write the pair, with the paths relative to the page:

```markdown
![What the flow shows, step by step](assets/flows/plan-life.svg#gh-light-mode-only)
![What the flow shows, step by step](assets/flows/plan-life.dark.svg#gh-dark-mode-only)
```

GitHub shows the twin that matches the reader's theme. On the site:

- `src/lib/remark-flow-images.ts` drops the dark twin and points the light image at the served copy under `/docs/assets/flows/`. That copy comes from `src/lib/doc-assets.ts`.
- `src/scripts/site.ts` swaps in the dark twin when the site theme is dark. It also adds the frame with **Expand** and **Open full size**.

## Where things are

- `src/styles/artha.css` holds the tokens for both themes, the type, and every component style.
- `src/components/` holds:
  - `HeroCone.astro`, the hero illustration;
  - `PipelineFlow.astro`, the landing pipeline;
  - `AmbientTape.astro`, the background;
  - `Sigil.astro`, the animated stage and section marks;
  - `Mermaid.astro`, which renders Mermaid lazily, fits wide diagrams and adds Expand.
- `src/lib/site.ts` holds the navigation, the landing copy and the statistics. The statistics are counted at build time by `src/lib/counts.ts`.
- `public/motion-kit.*` and `public/diagram-fx.*` provide the reveal, count-up, magnetic, tilt and Mermaid hover effects.

Motion follows the reader's reduced-motion setting everywhere: canvases draw one still frame, and the packets and sigils stop.
