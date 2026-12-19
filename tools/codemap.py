#!/usr/bin/env python3
"""Generate CODEMAP.md: every public Rust item of the workspace, one line each.

Walks crates/*/src/**/*.rs and bins/*/src/**/*.rs, skips #[cfg(test)] modules (inline and
file-backed) and macro_rules! bodies, and writes CODEMAP.md at the repository root.

Usage:
    python3 tools/codemap.py          # write CODEMAP.md
    python3 tools/codemap.py --check  # exit 1 if CODEMAP.md would change

Python 3 standard library only. Output is deterministic (sorted crates and files, items in
source order).
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "CODEMAP.md"
SIG_MAX = 100

ITEM_RE = re.compile(
    r"^\s*pub\s+(?:(?:const|async|unsafe|extern\s+\"C\")\s+)*"
    r"(struct|enum|trait|fn|const|type|static|mod|union)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
IMPL_RE = re.compile(r"^\s*impl\b(?:\s*<[^{]*?>)?\s+(?:(?:[A-Za-z_][\w:]*(?:<[^{]*?>)?)\s+for\s+)?([A-Za-z_][\w:]*)")
CFG_TEST_RE = re.compile(r"^\s*#\[cfg\((?:test|all\(test[^\]]*)\)\]\s*$")
MOD_DECL_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_]\w*)\s*;")
MOD_OPEN_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_]\w*)\s*\{")
MACRO_RE = re.compile(r"^\s*macro_rules!\s*[A-Za-z_]\w*\s*\{")
STRING_RE = re.compile(r'r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'')


def strip_code(line: str) -> str:
    """Remove string and char literals and line comments so braces can be counted."""
    line = STRING_RE.sub('""', line)
    idx = line.find("//")
    return line if idx < 0 else line[:idx]


def braces(line: str) -> int:
    code = strip_code(line)
    return code.count("{") - code.count("}")


def collapse(text: str) -> str:
    text = re.sub(r"\s+", " ", text).strip()
    text = re.sub(r"\(\s+", "(", text)
    text = re.sub(r",\s*\)", ")", text)
    return text


def shorten(text: str) -> str:
    return text if len(text) <= SIG_MAX else text[: SIG_MAX - 1].rstrip() + "…"


def signature(lines: list[str], i: int, kind: str, name: str) -> str:
    """The item's signature from line i up to '{' or ';' (functions, consts, types)."""
    if kind in ("struct", "enum", "trait", "union", "mod"):
        head = strip_code(lines[i])
        m = re.search(r"\b" + name + r"\s*(<[^{(;]*>)?", head)
        generics = m.group(1) if m and m.group(1) else ""
        return name + generics
    buf = []
    for j in range(i, min(i + 30, len(lines))):
        code = strip_code(lines[j])
        cut = len(code)
        for ch in ("{", ";"):
            k = code.find(ch)
            if k >= 0:
                cut = min(cut, k)
        buf.append(code[:cut])
        if cut < len(code):
            break
    text = collapse(" ".join(buf))
    text = re.sub(r"^pub\s+", "", text)
    text = re.sub(r"\bwhere\b.*$", "", text).strip()
    if kind == "fn":
        text = re.sub(r"^(?:(?:const|async|unsafe)\s+)*fn\s+", "", text)
    elif kind in ("const", "static", "type"):
        text = re.sub(r"^(?:const|static|type)\s+", "", text)
        text = text.split("=")[0].strip() if kind != "type" else text
    return text


def doc_before(lines: list[str], i: int) -> str:
    """First line of the /// block above line i (skipping attributes)."""
    j = i - 1
    while j >= 0 and lines[j].strip().startswith("#["):
        j -= 1
    block = []
    while j >= 0 and lines[j].strip().startswith("///"):
        block.append(lines[j].strip()[3:].strip())
        j -= 1
    block.reverse()
    for b in block:
        if b:
            return b
    return ""


def file_doc(lines: list[str]) -> str:
    for line in lines:
        s = line.strip()
        if s.startswith("//!"):
            text = s[3:].strip()
            if text:
                return text
        elif s and not s.startswith("#!"):
            break
    return ""


def test_module_files(path: Path, lines: list[str]) -> set[Path]:
    """Files declared as `#[cfg(test)] mod x;` in this file."""
    out = set()
    base = path.parent if path.name in ("lib.rs", "main.rs", "mod.rs") else path.parent / path.stem
    for i, line in enumerate(lines):
        m = MOD_DECL_RE.match(line)
        if m and i > 0 and CFG_TEST_RE.match(lines[i - 1]):
            out.add(base / f"{m.group(1)}.rs")
            out.add(base / m.group(1) / "mod.rs")
    return out


def scan(path: Path) -> tuple[str, list[str], set[Path]]:
    lines = path.read_text(encoding="utf-8").splitlines()
    items: list[str] = []
    depth = 0
    skip_until: int | None = None  # depth to return to
    impl_stack: list[tuple[int, str]] = []  # (depth at which the impl body lives, type name)
    pending_test = False
    for i, line in enumerate(lines):
        if skip_until is not None:
            depth += braces(line)
            if depth <= skip_until:
                skip_until = None
            continue
        if CFG_TEST_RE.match(line):
            pending_test = True
            continue
        if pending_test and MOD_OPEN_RE.match(line):
            pending_test = False
            skip_until = depth
            depth += braces(line)
            if depth <= skip_until:
                skip_until = None
            continue
        if line.strip() and not line.strip().startswith(("#[", "///", "//")):
            pending_test = False
        if MACRO_RE.match(line):
            skip_until = depth
            depth += braces(line)
            if depth <= skip_until:
                skip_until = None
            continue
        while impl_stack and depth < impl_stack[-1][0]:
            impl_stack.pop()
        m_impl = IMPL_RE.match(line)
        if m_impl and "{" in strip_code(line):
            impl_stack.append((depth + 1, m_impl.group(1).split("::")[-1]))
        m = ITEM_RE.match(line)
        if m:
            kind, name = m.group(1), m.group(2)
            sig = signature(lines, i, kind, name)
            in_impl = impl_stack and depth == impl_stack[-1][0]
            if kind == "fn" and in_impl:
                sig = f"{impl_stack[-1][1]}::{sig}"
            elif kind == "const" and in_impl:
                sig = f"{impl_stack[-1][1]}::{sig}"
            doc = doc_before(lines, i)
            entry = f"- {kind} `{shorten(sig)}`"
            if doc:
                entry += f" — {doc}"
            items.append(entry)
        depth += braces(line)
    return file_doc(lines), items, test_module_files(path, lines)


def crate_dirs() -> list[Path]:
    dirs = sorted(p for p in (ROOT / "crates").glob("*") if (p / "src").is_dir())
    dirs += sorted(p for p in (ROOT / "bins").glob("*") if (p / "src").is_dir())
    return dirs


def crate_name(d: Path) -> str:
    cargo = d / "Cargo.toml"
    if cargo.exists():
        m = re.search(r'^name\s*=\s*"([^"]+)"', cargo.read_text(encoding="utf-8"), re.M)
        if m:
            return m.group(1)
    return d.name


def render() -> str:
    out = [
        "# Code map",
        "",
        "Generated by `tools/codemap.py` (`make codemap`); do not edit by hand. `make check` fails when it is stale.",
        "Every public item of every crate, one line each: kind, signature (shortened), first doc-comment line.",
        "Test modules and macro bodies are skipped.",
        "",
    ]
    for d in crate_dirs():
        files = sorted((d / "src").rglob("*.rs"))
        skipped: set[Path] = set()
        sections = []
        total = 0
        for f in files:
            if f in skipped:
                continue
            fdoc, items, tests = scan(f)
            skipped |= tests
            rel = f.relative_to(d).as_posix()
            if not items and not fdoc:
                continue
            head = f"### `{rel}`" + (f" — {fdoc}" if fdoc else "")
            sections.append((head, items))
            total += len(items)
        # Drop sections whose files turned out to be test modules declared later in the walk.
        rels_skipped = {p.relative_to(d).as_posix() for p in skipped if p.is_relative_to(d)}
        sections = [(h, it) for h, it in sections if h.split("`")[1] not in rels_skipped]
        total = sum(len(it) for _, it in sections)
        out.append(f"## {crate_name(d)} (`{d.relative_to(ROOT).as_posix()}`, {total} items)")
        out.append("")
        for head, items in sections:
            out.append(head)
            out.extend(items)
            out.append("")
    return "\n".join(out).rstrip() + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="exit 1 if CODEMAP.md would change")
    args = ap.parse_args()
    text = render()
    current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
    if args.check:
        if current != text:
            print("CODEMAP.md is stale; run `make codemap`.", file=sys.stderr)
            return 1
        return 0
    if current != text:
        OUT.write_text(text, encoding="utf-8")
        print(f"wrote {OUT.relative_to(ROOT)} ({len(text.splitlines())} lines)")
    else:
        print("CODEMAP.md is up to date")
    return 0


if __name__ == "__main__":
    sys.exit(main())
