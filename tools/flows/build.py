#!/usr/bin/env python3
"""Build the animated flow diagrams and terminal walkthroughs of the documentation (WP-48).

Sources (kept in the repository, edited by hand):
    docs/assets/flows/src/concepts.py      SPECS = [archlib.Spec, ...]   architecture and concept flows
    docs/assets/flows/src/walkthroughs.py  SPECS = [dict, ...]            terminal walkthroughs from real output

Output: docs/assets/flows/<id>.svg (light theme) and docs/assets/flows/<id>.dark.svg (dark theme) for every spec.
The site shows the variant that matches its theme; GitHub shows the light one (or the dark one with its
#gh-dark-mode-only twin).

    python3 tools/flows/build.py            # write every SVG          (make flows)
    python3 tools/flows/build.py --check    # fail if any is stale or orphaned (make flows-check)

Standard library only, so CI and a fresh clone need nothing installed.
"""
from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # keep the tree free of __pycache__
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import archlib  # noqa: E402
import term_flow  # noqa: E402

ROOT = HERE.parent.parent
FLOWS = ROOT / "docs" / "assets" / "flows"
SRC = FLOWS / "src"
THEMES = ("light", "dark")


def _load(path: Path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.SPECS


def outputs() -> dict[Path, str]:
    """Every file the sources produce, with its content."""
    files: dict[Path, str] = {}
    for s in _load(SRC / "concepts.py"):
        archlib.check(s)
        for theme in THEMES:
            files[FLOWS / f"{s.id}{'' if theme == 'light' else '.dark'}.svg"] = archlib.render_svg(s, theme) + "\n"
    for s in _load(SRC / "walkthroughs.py"):
        n = len(s["steps"])
        for e in s["session"]:
            if e.get("step") is not None and not 0 <= e["step"] < n:
                raise SystemExit(f"{s['id']}: command {e['cmd']!r} points at step {e['step']}, but there are {n} steps")
        for theme in THEMES:
            files[FLOWS / f"{s['id']}{'' if theme == 'light' else '.dark'}.svg"] = term_flow.render({**s, "theme_name": theme}) + "\n"
    return files


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check", action="store_true", help="fail when a committed SVG differs from its source or has none")
    args = ap.parse_args()
    files = outputs()
    existing = set(FLOWS.glob("*.svg"))
    if args.check:
        stale = [p for p, text in files.items() if not p.exists() or p.read_text(encoding="utf-8") != text]
        orphans = sorted(existing - set(files))
        for p in stale:
            print(f"stale: {p.relative_to(ROOT)}")
        for p in orphans:
            print(f"orphan (no spec): {p.relative_to(ROOT)}")
        if stale or orphans:
            print("make flows-check: regenerate with `make flows` and commit the SVGs")
            return 1
        print(f"make flows-check: {len(files)} SVGs match their sources")
        return 0
    FLOWS.mkdir(parents=True, exist_ok=True)
    for p, text in files.items():
        if not p.exists() or p.read_text(encoding="utf-8") != text:
            p.write_text(text, encoding="utf-8")
            print(f"wrote {p.relative_to(ROOT)}")
    for p in sorted(existing - set(files)):
        p.unlink()
        print(f"removed orphan {p.relative_to(ROOT)}")
    print(f"make flows: {len(files)} SVGs up to date")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
