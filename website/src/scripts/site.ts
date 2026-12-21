// Site-wide behaviour (WP-48): theme toggle, copy buttons, animated flow figures, staggered entrances and the
// "On this page" scroll spy. Everything works without it: it only adds.
const root = document.documentElement;
const still = matchMedia("(prefers-reduced-motion: reduce)").matches || root.classList.contains("motion-static");
const dark = () => root.dataset.theme !== "light";

// --- theme toggle -------------------------------------------------------------------------------------------------
const toggle = document.getElementById("theme-toggle");
const syncToggle = () => toggle?.setAttribute("aria-pressed", String(!dark()));
syncToggle();
toggle?.addEventListener("click", () => {
  const next = dark() ? "light" : "dark";
  root.dataset.theme = next;
  try {
    localStorage.setItem("site-theme", next);
  } catch {}
  syncToggle();
});

// --- copy buttons on code blocks ---------------------------------------------------------------------------------
for (const pre of document.querySelectorAll<HTMLPreElement>(".prose pre, main pre")) {
  if (pre.matches(".mermaid-src") || pre.closest(".mermaid-diagram") || pre.classList.contains("has-copy")) continue;
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "copy";
  btn.textContent = "Copy";
  btn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(pre.innerText.replace(/\n?Cop(y|ied)$/, ""));
      btn.textContent = "Copied";
    } catch {
      btn.textContent = "Select & copy";
    }
    setTimeout(() => (btn.textContent = "Copy"), 1500);
  });
  pre.classList.add("has-copy");
  pre.append(btn);
}

// --- animated flows and walkthroughs (docs/assets/flows) ----------------------------------------------------------
// Each image gets a frame with "Expand" and "Open full size", and shows the twin that matches the site theme.
const FLOW = "/docs/assets/flows/";
const flowImgs = Array.from(document.querySelectorAll<HTMLImageElement>(`img[src*="${FLOW}"]`));
const lightSrc = (src: string) => src.replace(/\.dark\.svg$/, ".svg");
const themed = (src: string) => (dark() ? lightSrc(src).replace(/\.svg$/, ".dark.svg") : lightSrc(src));
function openDialog(src: string, alt: string) {
  const dialog = document.createElement("dialog");
  dialog.className = "flow-dialog";
  const close = document.createElement("button");
  close.type = "button";
  close.className = "mermaid-close";
  close.textContent = "Close";
  close.addEventListener("click", () => dialog.close());
  const img = document.createElement("img");
  img.src = src;
  img.alt = alt;
  dialog.append(close, img);
  dialog.addEventListener("click", (e) => e.target === dialog && dialog.close());
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
}
for (const img of flowImgs) {
  img.loading = "lazy";
  img.decoding = "async";
  img.src = themed(img.getAttribute("src") ?? "");
  const walk = /walkthrough-/.test(img.src);
  const parent = img.parentElement;
  const fig = document.createElement("figure");
  fig.className = `flow-figure${walk ? " is-walkthrough" : ""}`;
  const bar = document.createElement("figcaption");
  bar.className = "flow-bar";
  const kind = document.createElement("span");
  kind.className = "flow-kind";
  kind.textContent = walk ? "Walkthrough · real output, replayed" : "Animated flow · follow the numbered packet";
  const expand = document.createElement("button");
  expand.type = "button";
  expand.textContent = "Expand";
  expand.addEventListener("click", () => openDialog(img.src, img.alt));
  const full = document.createElement("a");
  full.href = img.src;
  full.textContent = "Open full size ↗";
  full.target = "_blank";
  full.rel = "noopener";
  bar.append(kind, expand, full);
  // A paragraph that holds only the image becomes the figure.
  if (parent && parent.tagName === "P" && parent.textContent?.trim() === "") {
    parent.replaceWith(fig);
  } else {
    img.replaceWith(fig);
  }
  fig.append(img, bar);
  img.addEventListener("load", () => (full.href = img.src));
}
if (flowImgs.length) {
  new MutationObserver(() => {
    for (const img of flowImgs) {
      img.src = themed(img.src);
      const a = img.parentElement?.querySelector<HTMLAnchorElement>(".flow-bar a");
      if (a) a.href = img.src;
    }
  }).observe(root, { attributes: true, attributeFilter: ["data-theme"] });
}

// --- console screenshots (home page) -----------------------------------------------------------------------------
// Each <img data-shot-dark data-shot-light> holds both twins (same size, so swapping does not move the page); show the
// one that matches the site theme, now and on every theme change, as the flow images do.
const shotImgs = Array.from(document.querySelectorAll<HTMLImageElement>("img[data-shot-dark][data-shot-light]"));
const syncShots = () => {
  for (const img of shotImgs) {
    const want = (dark() ? img.dataset.shotDark : img.dataset.shotLight) ?? img.src;
    if (img.getAttribute("src") !== want) img.src = want;
  }
};
if (shotImgs.length) {
  syncShots();
  new MutationObserver(syncShots).observe(root, { attributes: true, attributeFilter: ["data-theme"] });
}

// --- staggered entrances ----------------------------------------------------------------------------------------
const staggers = document.querySelectorAll<HTMLElement>("[data-stagger]");
if (still || !("IntersectionObserver" in window)) staggers.forEach((s) => s.classList.add("is-in"));
else {
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add("is-in");
        io.unobserve(e.target);
      }
    },
    { rootMargin: "0px 0px -8% 0px" },
  );
  staggers.forEach((s) => {
    Array.from(s.children).forEach((c, i) => (c as HTMLElement).style.setProperty("--si", String(Math.min(i, 16))));
    s.classList.add("is-armed");
    io.observe(s);
  });
}

// --- "On this page": mark the section being read ----------------------------------------------------------------
const tocLinks = Array.from(document.querySelectorAll<HTMLAnchorElement>(".doc-toc a.toc-link"));
if (tocLinks.length) {
  const byId = new Map(tocLinks.map((a) => [decodeURIComponent(a.hash.slice(1)), a]));
  const heads = Array.from(byId.keys())
    .map((id) => document.getElementById(id))
    .filter((h): h is HTMLElement => !!h);
  let currentId = "";
  const mark = () => {
    let id = heads[0]?.id ?? "";
    for (const h of heads) if (h.getBoundingClientRect().top < 120) id = h.id;
    if (id === currentId) return;
    currentId = id;
    tocLinks.forEach((a) => a.classList.toggle("is-current", decodeURIComponent(a.hash.slice(1)) === id));
  };
  let queued = false;
  addEventListener(
    "scroll",
    () => {
      if (queued) return;
      queued = true;
      requestAnimationFrame(() => {
        queued = false;
        mark();
      });
    },
    { passive: true },
  );
  mark();
}
