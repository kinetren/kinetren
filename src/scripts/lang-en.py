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

# The scripts the product and its docs are written in. Greek letters (Δ, τ, π)
# are mathematical symbols, not prose, and are not in the set.
NON_LATIN = re.compile("[\u0400-\u04FF\u0500-\u052F\u0590-\u05FF\u0600-\u06FF\u3400-\u9FFF가-힣]+")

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


# Docstring fences, string literals, quoted spans and `code spans` are data,
# not prose; all are stripped before the check.
STRING_LITERALS = re.compile(
    r'"""|\'\'\'|"(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)*\'|«[^»]*»|“[^”]*”|`[^`\n]*`'
)


def strip_literals(text):
    return STRING_LITERALS.sub(" “ ” ", text)


def comment_scan(text, marker):
    """Yield (lineno, line) whose COMMENT text carries prose in another language.

    String literals are stripped first (they are data, not prose), then the
    comment portions — line comments from the marker on, `/* */` blocks for
    Rust — are collected and judged. A whole-line comment is judged whole.
    """
    in_block = False
    for n, line in enumerate(text.splitlines(), 1):
        rest = STRING_LITERALS.sub("", line)
        chunk = ""
        i = 0
        while i < len(rest):
            if in_block:
                j = rest.find("*/", i)
                if j < 0:
                    chunk += rest[i:]
                    i = len(rest)
                else:
                    chunk += rest[i:j]
                    in_block = False
                    i = j + 2
            else:
                b = rest.find("/*", i)
                m = rest.find(marker, i) if marker else -1
                if m >= 0 and (b < 0 or m < b):
                    chunk += rest[m + len(marker):]
                    i = len(rest)
                elif b >= 0:
                    in_block = True
                    i = b + 2
                else:
                    i = len(rest)
        if NON_LATIN.search(chunk):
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
                yield getattr(node, "lineno", 1), got
        for child in ast.iter_child_nodes(node):
            stack.append(child)


def scan_file(path, rel):
    text = path.read_text(encoding="utf-8", errors="replace")
    ext = path.suffix.lower()
    dirs = rel.split("/")[:-1]
    if any(part in SKIP_DIRS for part in dirs):
        return
    if any(rel == d or rel.startswith(d + "/") for d in ALLOWED_DIRS):
        return
    hits = []
    if ext in COMMENT_BY_EXT:
        hits.extend(comment_scan(text, COMMENT_BY_EXT[ext]))
        if ext == ".py":
            for lineno, got in docstrings(text):
                # A docstring is prose; literals (the product's catalog words,
                # code spans) are exempt, the same as in prose files.
                if NON_LATIN.search(strip_literals(re.sub(r"«[^»]*»|“[^”]*”", "", got))):
                    hits.append((lineno, got.splitlines()[0]))
                    break
    elif ext in PROSE_EXTS or ext == "":
        for n, line in enumerate(text.splitlines(), 1):
            # A quoted span or a `code span` in prose may hold the product's own
            # catalog words — the literal bytes a project file or a localized
            # catalog carries. Prose outside the literals must be English.
            if NON_LATIN.search(strip_literals(re.sub(r"«[^»]*»|“[^”]*”", "", line))):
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
        try:
            hits = scan_file(path, rel)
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
