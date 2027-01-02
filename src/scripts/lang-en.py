#!/usr/bin/env python3
"""The repository's written language guard (`repo-english-only`, the owner's decision of 2027-01-02).

Everything written into the repository is English: comments, doc comments, specs, docs,
registries, commit messages. The owner's words are recorded as English translations with
the pointer kept exact; a quote of a request or a decision is never pasted into code.

The guard reports lines that carry prose in another language outside the places where the
product itself is translated by design:

- `src/apps/kt-app/i18n/`   the user-facing UI catalogs;
- `src/packaging/`          localized desktop / metainfo / appstream text.

Inside code files (`rs`, `py`, `sh`, `yml`, `toml`) only comments (and Python docstrings)
are judged: a string literal may hold localized product content — test data that mirrors
the product's example project or exercises text shaping is data, not prose.

Usage:
    python3 src/scripts/lang-en.py --check             # this repository
    python3 src/scripts/lang-en.py --check --root DIR  # another tree (tests)
"""

import ast
import re
import sys
from pathlib import Path

# The scripts the product and its docs are written in; anything else outside the
# allow-list below is reported.
NON_LATIN = re.compile("[\u0400-\u04FF\u0500-\u052F\u0370-\u03FF\u0590-\u05FF\u0600-\u06FF\u3400-\u9FFF가-힣]+")

# Paths whose non-English text is the product speaking, not the repository's prose.
ALLOWED_DIRS = ("src/apps/kt-app/i18n", "src/packaging")

COMMENT_BY_EXT = {
    ".rs": "//",
    ".py": "#",
    ".sh": "#",
    ".bash": "#",
    ".yml": "#",
    ".yaml": "#",
    ".toml": "#",
}
PROSE_EXTS = {".md", ".txt", ".html", ".adoc", ".rst", ".desktop", ".xml", ".in"}
SKIP_DIRS = {".git", "target", "node_modules", ".claude", ".agents", ".openspec", "orch-logs"}


def comment_scan(text, marker):
    """Yield (lineno, line) for comment lines that survive the marker strip.

    A line whose non-comment remainder carries the prose is reported; string
    literals are left alone (they are data). Block comments `/* */` are handled
    for Rust by a simple state walk.
    """
    in_block = False
    for n, line in enumerate(text.splitlines(), 1):
        rest = line
        if in_block or "/*" in rest:
            out = []
            i = 0
            while i < len(rest):
                if in_block:
                    j = rest.find("*/", i)
                    if j < 0:
                        i = len(rest)
                    else:
                        in_block = False
                        i = j + 2
                else:
                    j = rest.find("/*", i)
                    k = rest.find(marker, i) if marker else -1
                    if j < 0:
                        out.append(rest[i:] if k < 0 else rest[i:k])
                        i = len(rest)
                    elif 0 <= k < j:
                        out.append(rest[i:k])
                        i = len(rest)
                    else:
                        out.append(rest[i:j])
                        i = j + 2
                        in_block = True
            rest = "".join(out)
        elif marker:
            i = rest.find(marker)
            if i >= 0:
                rest = rest[:i]
        if NON_LATIN.search(rest):
            yield n, line.rstrip()


def docstrings(text):
    """Yield (lineno, text) of every module/class/function docstring (Python only)."""
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return
    stack = [tree]
    while stack:
        node = stack.pop()
        if isinstance(node, (ast.AsyncFunctionDef, ast.FunctionDef, ast.ClassDef, ast.Module)):
            got = ast.get_docstring(node, clean=False)
            if got:
                yield node.lineno, got
        for child in ast.iter_child_nodes(node):
            stack.append(child)


def scan_file(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    ext = path.suffix.lower()
    rel = path.as_posix()
    if any(rel.startswith(d) or f"/{d}/" in rel for d in ALLOWED_DIRS):
        return
    hits = []
    if ext in COMMENT_BY_EXT:
        hits.extend(comment_scan(text, COMMENT_BY_EXT[ext]))
        if ext == ".py":
            for lineno, got in docstrings(text):
                for extra in NON_LATIN.finditer(got):
                    hits.append((lineno, got.splitlines()[0]))
                    break
    elif ext in PROSE_EXTS or ext == "":
        for n, line in enumerate(text.splitlines(), 1):
            if NON_LATIN.search(line):
                hits.append((n, line.rstrip()))
    return hits


def tracked(root):
    """Tracked files via git, falling back to a walk for synthetic test trees."""
    import subprocess

    try:
        out = subprocess.run(
            ["git", "ls-files", "-z"], cwd=root, capture_output=True, timeout=30
        )
        if out.returncode == 0:
            for name in out.stdout.decode("utf-8").split("\0"):
                if name:
                    yield root / name
            return
    except (OSError, subprocess.TimeoutExpired):
        pass
    for path in root.rglob("*"):
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        if path.is_file():
            yield path


def main():
    args = sys.argv[1:]
    if "--check" not in args:
        print(__doc__)
        return 2
    root = Path(args[args.index("--root") + 1]) if "--root" in args else Path(__file__).resolve().parents[2]
    problems = []
    for path in sorted(tracked(root)):
        rel = path.relative_to(root).as_posix()
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        try:
            hits = scan_file(path)
        except (OSError, UnicodeError):
            continue
        for lineno, line in hits or []:
            problems.append(f"{rel}:{lineno}: {line[:120]}")
    if problems:
        print("\n".join(problems))
        print(f"lang-en: {len(problems)} line(s) of non-English prose", file=sys.stderr)
        return 1
    print("lang-en: the repository's written text is English")
    return 0


if __name__ == "__main__":
    sys.exit(main())
