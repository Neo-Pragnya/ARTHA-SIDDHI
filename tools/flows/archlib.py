"""archlib (ARTHA SIDDHI copy): concept diagrams as code, with numbered flows that play as an animated SVG.

Adapted for this repository (WP-48) from the `archlib` engine of the owner's marvellous-aws-architecture-docs skill:
only the concept-card mode is kept (no service icons, no draw.io, no interactive widget), the colours come from a
theme so every diagram is written in a light and a dark variant, the legend can sit under the drawing (so a diagram
stays narrow enough to read at page width), and every SVG carries a <title> and a <desc> that lists its steps.

A diagram is data: cards on a grid, groups as grid rectangles, numbered flows between cards. The engine computes
every pixel, routes orthogonal connectors, places step badges and writes the numbered legend. In the live SVG each
flow in turn sends a labelled packet along its arrow, the destination pings and a caption bar narrates the step; it
is SMIL + CSS on one clock, so it animates inside an <img> on GitHub and on the site. With reduced motion the CSS
parts stop and the picture reads as a still diagram.

Standard library only. Built by tools/flows/build.py (`make flows`).
"""
from __future__ import annotations

import html
import math
import re
from dataclasses import dataclass, field

# ----------------------------------------------------------------------------------------------- model
CW, CH = 168, 128          # grid cell (px)
PAD = 36                   # canvas padding
LEGEND_W = 430             # legend width when it sits on the right
FONT = "'Instrument Sans', Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"

THEMES: dict[str, dict[str, str]] = {
    # Ledger paper: warm off-white, ink, indigo for the moving parts.
    "light": {
        "bg": "#fbfaf6", "card": "#ffffff", "ink": "#15191f", "muted": "#545c68", "line": "#6b7280",
        "accent": "#3d4fd6", "badge": "#15191f", "badge_ink": "#ffffff", "cap_bg": "#15191f", "cap_ink": "#f5f2ea",
        "cap_accent": "#e8b45a", "legend_bg": "#f1ede3", "packet_bg": "#15191f", "packet_ink": "#ffffff",
        "ring": "#ffffff", "shadow": "#1a1408", "grid": "#ece7dc",
        "g_shell": "#7a6f5c", "g_shell_title": "#5d5444", "g_kernel": "#3d4fd6", "g_kernel_title": "#2f3fb8",
        "g_kernel_fill": "#f0f1fc", "g_logic": "#8a8f98", "g_logic_title": "#545c68",
    },
    # Night desk: the console's dark tokens.
    "dark": {
        "bg": "#0d1117", "card": "#131922", "ink": "#e5e9f0", "muted": "#a1abb9", "line": "#8592a3",
        "accent": "#8c9bff", "badge": "#2a3445", "badge_ink": "#e5e9f0", "cap_bg": "#1a2230", "cap_ink": "#e5e9f0",
        "cap_accent": "#e8b45a", "legend_bg": "#10151d", "packet_bg": "#e5e9f0", "packet_ink": "#0d1117",
        "ring": "#0d1117", "shadow": "#000000", "grid": "#161d28",
        "g_shell": "#8592a3", "g_shell_title": "#a1abb9", "g_kernel": "#8c9bff", "g_kernel_title": "#aab4ff",
        "g_kernel_fill": "#121833", "g_logic": "#657285", "g_logic_title": "#a1abb9",
    },
}


@dataclass
class Node:
    id: str
    title: str
    body: list[str] = field(default_factory=list)   # card body lines
    x: float = 0              # grid column (centre)
    y: float = 0              # grid row (centre)
    color: str | None = None  # header colour (a pair "light|dark" picks per theme)
    w: float = 0              # width in grid cells (0 = 1.55)
    h: float = 0              # height in grid rows (0 = fit the text)
    sub: str = ""             # corner tag


@dataclass
class Group:
    id: str
    title: str
    x0: float
    y0: float
    x1: float
    y1: float
    style: str = "logic"      # shell | kernel | logic


@dataclass
class Flow:
    n: int                    # step number shown in the badge and legend
    src: str
    dst: str
    text: str                 # legend sentence
    label: str = ""           # short italic label on the arrow
    sp: str | None = None     # source side: l r t b (auto if None)
    dp: str | None = None     # destination side
    mid: float = 0.5          # where the elbow sits (fraction between the two ports)
    bidir: bool = False
    dashed: bool = False
    badge_at: float = 0.22    # badge position along the path (0..1)
    via: float | None = None  # absolute grid x (for l/r ports) or y (for t/b ports) of the elbow line
    so: float = 0             # px offset of the source port along its side
    do: float = 0             # px offset of the destination port
    packet: str = ""          # text riding the moving dot ("bars", "plan", "fill")
    color: str | None = None  # line colour by meaning (a pair "light|dark" picks per theme)
    points: list = field(default_factory=list)  # explicit grid waypoints (x, y); None keeps the previous coordinate


@dataclass
class Spec:
    id: str
    title: str
    subtitle: str
    nodes: list[Node]
    flows: list[Flow]
    groups: list[Group] = field(default_factory=list)
    cols: float = 6
    rows: float = 3
    legend: str = "below"     # below | right | none
    step: float = 2.6         # seconds per numbered step

    def node(self, nid: str) -> Node:
        return next(n for n in self.nodes if n.id == nid)


def pick(color: str | None, theme: str) -> str | None:
    """A colour may be "light|dark": the first for the light theme, the second for the dark one."""
    if not color or "|" not in color:
        return color
    a, b = color.split("|", 1)
    return a if theme == "light" else b


# ----------------------------------------------------------------------------------------------- geometry
_OY = [70.0]               # header offset (px)


def _card_size(n: Node) -> tuple[float, float]:
    w = (n.w or 1.55) * CW - 18
    chars = max(18, int((w - 20) / 6.9))
    lines = sum(len(_wrap(b, chars)) for b in n.body)
    h_auto = 38 + 17 * lines + (16 if n.sub else 8)
    return w, max(h_auto, (n.h * CH - 14) if n.h else 0)


def _px(gx: float, gy: float) -> tuple[float, float]:
    return PAD + gx * CW + CW / 2, PAD + _OY[0] + gy * CH + CH / 2


def _port(n: Node, side: str, off: float = 0) -> tuple[float, float]:
    cx, cy = _px(n.x, n.y)
    w, h = _card_size(n)
    hx, hy = w / 2 + 4, h / 2 + 4
    return {"l": (cx - hx, cy + off), "r": (cx + hx, cy + off), "t": (cx + off, cy - hy), "b": (cx + off, cy + hy)}[side]


def _auto_sides(a: Node, b: Node) -> tuple[str, str]:
    dx, dy = b.x - a.x, b.y - a.y
    if abs(dx) >= abs(dy):
        return ("r", "l") if dx >= 0 else ("l", "r")
    return ("b", "t") if dy >= 0 else ("t", "b")


def route(spec: Spec, f: Flow) -> list[tuple[float, float]]:
    a, b = spec.node(f.src), spec.node(f.dst)
    sa, sb = f.sp, f.dp
    if not (sa and sb):
        auto = _auto_sides(a, b)
        sa, sb = sa or auto[0], sb or auto[1]
    p, q = _port(a, sa, f.so), _port(b, sb, f.do)
    if f.points:                         # explicit lane: orthogonal segments through the given waypoints
        pts, cur = [p], p
        for gx, gy in f.points:
            cur = (cur[0] if gx is None else _px(gx, 0)[0], cur[1] if gy is None else _px(0, gy)[1])
            pts.append(cur)
        if abs(cur[0] - q[0]) > 0.5 and abs(cur[1] - q[1]) > 0.5:
            pts.append((cur[0], q[1]) if sb in "lr" else (q[0], cur[1]))
        return pts + [q]
    if sa in "lr" and sb in "lr":
        if abs(p[1] - q[1]) < 1:
            return [p, q]
        mx = _px(f.via, 0)[0] if f.via is not None else p[0] + (q[0] - p[0]) * f.mid
        return [p, (mx, p[1]), (mx, q[1]), q]
    if sa in "tb" and sb in "tb":
        if abs(p[0] - q[0]) < 1:
            return [p, q]
        my = _px(0, f.via)[1] if f.via is not None else p[1] + (q[1] - p[1]) * f.mid
        return [p, (p[0], my), (q[0], my), q]
    if sa in "lr":                       # horizontal then vertical
        return [p, (q[0], p[1]), q]
    return [p, (p[0], q[1]), q]          # vertical then horizontal


def _length(pts):
    return sum(math.dist(pts[i], pts[i + 1]) for i in range(len(pts) - 1))


def _point_at(pts, t):
    target, acc = _length(pts) * t, 0.0
    for i in range(len(pts) - 1):
        seg = math.dist(pts[i], pts[i + 1])
        if acc + seg >= target and seg:
            r = (target - acc) / seg
            return pts[i][0] + (pts[i + 1][0] - pts[i][0]) * r, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * r
        acc += seg
    return pts[-1]


def _d(pts):
    return "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in pts)


def _wrap(text: str, width: int) -> list[str]:
    words, lines, cur = text.split(), [], ""
    for w in words:
        if len(cur) + len(w) + 1 > width and cur:
            lines.append(cur)
            cur = w
        else:
            cur = (cur + " " + w).strip()
    return lines + ([cur] if cur else [])


def _group_rect(g: Group):
    x0, y0 = _px(g.x0, g.y0)
    x1, y1 = _px(g.x1, g.y1)
    return x0 - CW / 2 + 10, y0 - CH / 2 + 4, (x1 - x0) + CW - 20, (y1 - y0) + CH - 8


def _extent(spec: Spec) -> tuple[float, float]:
    cols = max([spec.cols] + [g.x1 + 1.12 for g in spec.groups] +
               [n.x + max(1.0, _card_size(n)[0] / CW / 2 + 0.6) for n in spec.nodes])
    rows = max([spec.rows] + [g.y1 + 1.0 for g in spec.groups] +
               [n.y + max(1.0, _card_size(n)[1] / CH / 2 + 0.5) for n in spec.nodes])
    for f in spec.flows:
        for gx, gy in f.points:
            if gx is not None:
                cols = max(cols, gx + 0.35)
            if gy is not None:
                rows = max(rows, gy + 0.35)
        if f.via is not None and f.sp in ("l", "r"):
            cols = max(cols, f.via + 0.35)
        elif f.via is not None and f.sp in ("t", "b"):
            rows = max(rows, f.via + 0.35)
    return cols, rows


def _setup(spec: Spec, caption: bool) -> None:
    base = 112.0 if caption else 74.0
    ys = [g.y0 for g in spec.groups] + [n.y - (_card_size(n)[1] / CH / 2 - 0.3) for n in spec.nodes]
    ys += [gy - 0.15 for f in spec.flows for _, gy in f.points if gy is not None]
    ys += [f.via - 0.15 for f in spec.flows if f.via is not None and f.sp in ("t", "b")]
    _OY[0] = base + max(0.0, -min(ys)) * CH + (24 if min(ys) < 0 else 0)


def _legend_rows(spec: Spec, width: float) -> list[list[tuple[Flow, list[str]]]]:
    """Legend under the drawing: two columns when there is room, sentences wrapped to the column."""
    ncol = 2 if width >= 860 and len(spec.flows) > 3 else 1
    colw = (width - 2 * PAD - (ncol - 1) * 28) / ncol
    chars = max(30, int((colw - 34) / 6.9))
    items = [(f, _wrap(f"{f.text}", chars)) for f in spec.flows]
    half = math.ceil(len(items) / ncol)
    return [items[i * half:(i + 1) * half] for i in range(ncol)]


def canvas_size(spec: Spec, caption: bool) -> tuple[int, int, float]:
    """(width, height, height of the drawing area) of the SVG."""
    _setup(spec, caption)
    cols, rows = _extent(spec)
    w = PAD * 2 + cols * CW + (LEGEND_W + 20 if spec.legend == "right" else 0)
    h_draw = PAD * 2 + _OY[0] + rows * CH
    h = h_draw
    if spec.legend == "right":
        lines = sum(len(_wrap(f.text, 58)) for f in spec.flows) * 16 + len(spec.flows) * 10 + 120
        h = max(h, lines)
    elif spec.legend == "below":
        cols_ = _legend_rows(spec, w)
        tallest = max(sum(len(ls) * 16 + 10 for _, ls in col) for col in cols_)
        h = h_draw + 44 + tallest + PAD - 8
    return int(w), int(h), h_draw


def _spot(attr: str, on: str, off: str, i: int, step: float, total: float) -> str:
    """SMIL: hold `on` while step i is playing, `off` otherwise - the same clock as the packets and the caption."""
    a = step / total
    return (f'<animate attributeName="{attr}" values="{on};{on};{off};{off}" keyTimes="0;{a * .97:.4f};{a:.4f};1" '
            f'dur="{total:.2f}s" begin="{i * step:.2f}s" repeatCount="indefinite"/>')


# ----------------------------------------------------------------------------------------------- SVG
def render_svg(spec: Spec, theme: str = "light", animate: bool = True) -> str:
    """The diagram, live: each numbered flow in turn sends a packet along its arrow, the destination pings and the
    caption bar narrates the step. animate=False gives a still picture."""
    T = THEMES[theme]
    uid = re.sub(r"[^A-Za-z0-9_-]", "-", f"{spec.id}-{theme}")
    if not uid[0].isalpha():
        uid = "av-" + uid
    live = animate
    W, H, h_draw = canvas_size(spec, caption=live)
    cw = PAD + _extent(spec)[0] * CW
    step = spec.step

    def col(c):
        return pick(c, theme)

    colors = sorted({col(f.color) for f in spec.flows if f.color})
    steps_text = " ".join(f"{f.n}. {f.text}" for f in spec.flows)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" '
           f'font-family="{FONT}" class="archviz-svg" data-uid="{uid}" role="img" aria-labelledby="{uid}-t {uid}-d">']
    out.append(f'<title id="{uid}-t">{html.escape(spec.title)}</title>')
    out.append(f'<desc id="{uid}-d">{html.escape(spec.subtitle)} Steps: {html.escape(steps_text)}</desc>')
    out.append("<defs>")
    marks = [("a", T["line"]), ("h", T["accent"])] + [(f"c{i}", c) for i, c in enumerate(colors)]
    for name, c in marks:
        out.append(f'<marker id="{uid}-m{name}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" '
                   f'orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="{c}"/></marker>')
    out.append(f'<filter id="{uid}-glow" x="-50%" y="-50%" width="200%" height="200%"><feDropShadow dx="0" dy="0" '
               f'stdDeviation="3.5" flood-color="{T["accent"]}" flood-opacity=".8"/></filter>')
    out.append(f'<filter id="{uid}-shadow" x="-10%" y="-10%" width="120%" height="130%"><feDropShadow dx="0" dy="2" '
               f'stdDeviation="3" flood-color="{T["shadow"]}" flood-opacity="{".10" if theme == "light" else ".45"}"/></filter>')
    out.append(f'<pattern id="{uid}-grid" width="24" height="24" patternUnits="userSpaceOnUse">'
               f'<path d="M24 0H0V24" fill="none" stroke="{T["grid"]}" stroke-width="1"/></pattern>')
    out.append("</defs>")

    total = max(len(spec.flows), 1) * step
    css = [f"""
.{uid} text{{fill:{T['ink']}}}
.{uid} .fl .ln{{fill:none;stroke:{T['line']};stroke-width:1.7}}
.{uid} .fl.dsh .ln{{stroke-dasharray:6 5}}
.{uid} .fl .ant{{fill:none;stroke:{T['accent']};stroke-width:3;stroke-dasharray:7 11;opacity:0}}
.{uid} .bdg circle{{fill:{T['badge']}}}
.{uid} .bdg text{{fill:{T['badge_ink']};font-weight:700;font-size:12px}}
.{uid} .cap text{{fill:{T['cap_ink']}}}
@keyframes {uid}-ants{{to{{stroke-dashoffset:-36}}}}
@media (prefers-reduced-motion:reduce){{.{uid} *{{animation:none!important}}}}
"""]
    for i, c in enumerate(colors):
        css.append(f".{uid} .fl.c{i} .ln{{stroke:{c};stroke-width:2.2}}")
    if live:
        css.append(f".{uid} .fl .ant{{animation:{uid}-ants 1.1s linear infinite}}")
    out.append(f"<style>{''.join(css)}</style>")
    out.append(f'<g class="{uid}">')
    out.append(f'<rect x="0" y="0" width="{W}" height="{H}" rx="14" fill="{T["bg"]}"/>')
    out.append(f'<rect x="0" y="0" width="{W}" height="{h_draw:.0f}" rx="14" fill="url(#{uid}-grid)" opacity=".7"/>')
    out.append(f'<text x="{PAD}" y="{PAD + 10}" font-size="23" font-weight="700">{html.escape(spec.title)}</text>')
    out.append(f'<text x="{PAD}" y="{PAD + 34}" font-size="13.5" style="fill:{T["muted"]}">{html.escape(spec.subtitle)}</text>')

    if live:
        bx, by, bw, bh = PAD, PAD + 50, W - 2 * PAD, 34
        out.append(f'<g class="cap"><rect x="{bx}" y="{by}" width="{bw:.0f}" height="{bh}" rx="8" fill="{T["cap_bg"]}"/>')
        out.append(f'<rect x="{bx}" y="{by + bh - 4}" width="0" height="4" rx="2" fill="{T["cap_accent"]}">'
                   f'<animate attributeName="width" values="0;{bw:.0f}" dur="{total:.2f}s" repeatCount="indefinite"/></rect>')
        out.append(f'<text x="{bx + 14}" y="{by + 22}" font-size="13" font-weight="700" style="fill:{T["cap_accent"]}">▶ NOW</text>')
        chars = int((bw - 96) / 7.3)
        for i, f in enumerate(spec.flows):
            a = step / total
            txt = f"{f.n} · {f.text}"
            txt = txt if len(txt) <= chars else txt[:chars - 1] + "…"
            out.append(f'<text x="{bx + 76}" y="{by + 22}" font-size="13.5" opacity="0">{html.escape(txt)}'
                       f'<animate attributeName="opacity" values="0;1;1;0;0" keyTimes="0;{a * .04:.4f};{a * .96:.4f};{a:.4f};1" '
                       f'dur="{total:.2f}s" begin="{i * step:.2f}s" repeatCount="indefinite"/></text>')
        out.append("</g>")

    gstyle = {
        "shell": dict(stroke=T["g_shell"], dash="7 5", fill="none", width=1.4, title=T["g_shell_title"]),
        "kernel": dict(stroke=T["g_kernel"], dash="", fill=T["g_kernel_fill"], width=1.6, title=T["g_kernel_title"]),
        "logic": dict(stroke=T["g_logic"], dash="5 4", fill="none", width=1.2, title=T["g_logic_title"]),
    }
    for g in spec.groups:
        st = gstyle[g.style]
        x, y, w, h = _group_rect(g)
        out.append(f'<g class="gp" data-id="{g.id}">')
        out.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="10" fill="{st["fill"]}" '
                   f'stroke="{st["stroke"]}" stroke-width="{st["width"]}" stroke-dasharray="{st["dash"]}"/>')
        out.append(f'<text x="{x + 12:.1f}" y="{y + 20:.1f}" font-size="12.5" font-weight="700" letter-spacing=".04em" '
                   f'style="fill:{st["title"]}">{html.escape(g.title.upper())}</text></g>')

    paths = {}
    for f in spec.flows:
        pts = route(spec, f)
        paths[f.n] = pts
        fc = col(f.color)
        ck = f"c{colors.index(fc)}" if fc else ""
        mk = f"url(#{uid}-m{ck or 'a'})"
        out.append(f'<g class="fl f{f.n} {ck}{" dsh" if f.dashed else ""}" data-n="{f.n}">')
        ms = f' marker-start="{mk}"' if f.bidir else ""
        out.append(f'<path class="ln" d="{_d(pts)}" marker-end="{mk}"{ms}/>')
        idx = spec.flows.index(f)
        if live:
            out.append(f'<path class="ant" d="{_d(pts)}" opacity="0">{_spot("opacity", "1", "0", idx, step, total)}</path>')
        if f.label:
            mx, my = _point_at(pts, .55)
            out.append(f'<text x="{mx:.1f}" y="{my - 7:.1f}" font-size="11" text-anchor="middle" '
                       f'font-style="italic" style="fill:{fc or T["muted"]}">{html.escape(f.label)}</text>')
        bx, by = _point_at(pts, f.badge_at)
        spot = _spot("fill", T["accent"], T["badge"], idx, step, total) if live else ""
        out.append(f'<g class="bdg"><circle cx="{bx:.1f}" cy="{by:.1f}" r="11.5" stroke="{T["bg"]}" stroke-width="2">{spot}</circle>'
                   f'<text x="{bx:.1f}" y="{by + 4:.1f}" text-anchor="middle">{f.n}</text></g></g>')

    for n in spec.nodes:
        cx, cy = _px(n.x, n.y)
        out.append(f'<g class="nd" data-id="{n.id}">')
        cwid, chei = _card_size(n)
        x0, y0 = cx - cwid / 2, cy - chei / 2
        c = col(n.color) or T["ink"]
        out.append(f'<rect x="{x0:.1f}" y="{y0:.1f}" width="{cwid:.1f}" height="{chei:.1f}" rx="9" fill="{T["card"]}" stroke="{c}" '
                   f'stroke-width="1.5" filter="url(#{uid}-shadow)"/>')
        out.append(f'<path d="M{x0:.1f},{y0 + 29:.1f} V{y0 + 9:.1f} Q{x0:.1f},{y0:.1f} {x0 + 9:.1f},{y0:.1f} H{x0 + cwid - 9:.1f} '
                   f'Q{x0 + cwid:.1f},{y0:.1f} {x0 + cwid:.1f},{y0 + 9:.1f} V{y0 + 29:.1f} Z" fill="{c}"/>')
        out.append(f'<text x="{x0 + 11:.1f}" y="{y0 + 20:.1f}" font-size="13.5" font-weight="700" style="fill:#FFFFFF">'
                   f'{html.escape(n.title)}</text>')
        chars = max(18, int((cwid - 20) / 6.9))
        yy = y0 + 48
        for b in n.body:
            for ln in _wrap(b, chars):
                out.append(f'<text x="{x0 + 11:.1f}" y="{yy:.1f}" font-size="12.6">{html.escape(ln)}</text>')
                yy += 17
        if n.sub:
            out.append(f'<text x="{x0 + cwid - 9:.1f}" y="{y0 + chei - 9:.1f}" font-size="11" font-weight="700" '
                       f'text-anchor="end" style="fill:{c}">{html.escape(n.sub)}</text>')
        out.append("</g>")

    def packet(f, begin, dur, window):
        pts = paths[f.n]
        d = _d(pts)
        a = window
        c = col(f.color) or T["accent"]
        lab = ""
        if f.packet:
            tw = 7.2 * len(f.packet) + 16
            lab = (f'<rect x="{-tw / 2:.1f}" y="-28" width="{tw:.1f}" height="18" rx="9" fill="{T["packet_bg"]}"/>'
                   f'<text x="0" y="-15" font-size="11" font-weight="700" text-anchor="middle" style="fill:{T["packet_ink"]}">'
                   f'{html.escape(f.packet)}</text>')
        out.append(f'<g opacity="0"><circle r="7.5" fill="{c}" stroke="{T["ring"]}" stroke-width="2.5" filter="url(#{uid}-glow)"/>{lab}'
                   f'<animateMotion path="{d}" dur="{dur:.2f}s" begin="{begin:.2f}s" repeatCount="indefinite" calcMode="linear" '
                   f'keyPoints="0;1;1" keyTimes="0;{a:.4f};1"/>'
                   f'<animate attributeName="opacity" values="0;1;1;0;0" keyTimes="0;0.0001;{a:.4f};{min(a + 0.0002, 0.9999):.4f};1" '
                   f'dur="{dur:.2f}s" begin="{begin:.2f}s" repeatCount="indefinite"/></g>')
        px, py = pts[-1]
        t1, t2 = a * 0.97, min(a * 1.45, 0.999)
        out.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="10" fill="none" stroke="{c}" stroke-width="3" opacity="0">'
                   f'<animate attributeName="r" values="10;10;34;34" keyTimes="0;{t1:.4f};{t2:.4f};1" dur="{dur:.2f}s" '
                   f'begin="{begin:.2f}s" repeatCount="indefinite"/>'
                   f'<animate attributeName="opacity" values="0;0;.9;0;0" keyTimes="0;{t1 - 0.0001:.4f};{t1:.4f};{t2:.4f};1" '
                   f'dur="{dur:.2f}s" begin="{begin:.2f}s" repeatCount="indefinite"/></circle>')

    if live:
        for i, f in enumerate(spec.flows):
            packet(f, i * step, total, (step * 0.82) / total)

    def legend_item(f, lines, lx, y):
        spot = _spot("fill", T["accent"], T["badge"], f.n - 1, step, total) if live else ""
        out.append(f'<g class="lg l{f.n}" data-n="{f.n}"><circle cx="{lx + 11}" cy="{y + 4}" r="11" fill="{T["badge"]}">{spot}</circle>'
                   f'<text x="{lx + 11}" y="{y + 8}" font-size="12" font-weight="700" text-anchor="middle" '
                   f'style="fill:{T["badge_ink"]}">{f.n}</text>')
        for i, ln in enumerate(lines):
            out.append(f'<text x="{lx + 30}" y="{y + 8 + i * 16}" font-size="13">{html.escape(ln)}</text>')
        out.append("</g>")
        return len(lines) * 16 + 10

    if spec.legend == "right":
        lx = cw + 24
        out.append(f'<rect x="{lx - 12}" y="0" width="{W - lx + 12}" height="{H}" fill="{T["legend_bg"]}"/>')
        y = PAD + 8
        out.append(f'<text x="{lx}" y="{y}" font-size="15" font-weight="700">How it flows</text>')
        y += 24
        for f in spec.flows:
            y += legend_item(f, _wrap(f.text, 58), lx, y)
    elif spec.legend == "below":
        out.append(f'<path d="M0,{h_draw - 6:.0f} H{W} V{H - 14} Q{W},{H} {W - 14},{H} H14 Q0,{H} 0,{H - 14} Z" fill="{T["legend_bg"]}"/>')
        out.append(f'<rect x="0" y="{h_draw - 6:.0f}" width="{W}" height="1" fill="{T["grid"]}"/>')
        out.append(f'<text x="{PAD}" y="{h_draw + 22:.0f}" font-size="14" font-weight="700">How it flows</text>')
        cols_ = _legend_rows(spec, W)
        colw = (W - 2 * PAD - (len(cols_) - 1) * 28) / len(cols_)
        for ci, items in enumerate(cols_):
            lx = PAD + ci * (colw + 28)
            y = h_draw + 44
            for f, lines in items:
                y += legend_item(f, lines, lx, y)
    out.append("</g></svg>")
    return "\n".join(out)


def check(spec: Spec) -> None:
    """Fail on dangling endpoints, duplicate ids and numbers that are not 1..N."""
    ids = [n.id for n in spec.nodes]
    if len(ids) != len(set(ids)):
        raise SystemExit(f"{spec.id}: duplicate node ids")
    for i, f in enumerate(spec.flows, 1):
        if f.n != i:
            raise SystemExit(f"{spec.id}: flow numbers must run 1..N in order (found {f.n} at position {i})")
        for end in (f.src, f.dst):
            if end not in ids:
                raise SystemExit(f"{spec.id}: flow {f.n} points at unknown node {end!r}")
