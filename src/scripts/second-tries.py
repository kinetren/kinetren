#!/usr/bin/env python3
"""The second-try journal's check (stage 28, the orchestrator's step 2).

A live scenario green only on its lone retry was red on its first try under the full run, and that red is a
defect until it is explained: `live-check.sh` writes each such scenario into `<live-out>/second-tries.txt`, and
this check fails while one of them has no row in `docs/found-defects.md` that names it in backticks and speaks of
its first try ("first try" or "first tries"). finish.sh runs it after the live stage.

    usage: second-tries.py [<second-tries.txt>]   (default: target/live-out/second-tries.txt)
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.dirname(HERE)
DEFECTS = os.path.join(os.path.dirname(SRC), "docs", "found-defects.md")


def unrecorded(names, rows):
    """The names no row names in backticks together with its first try."""
    first = re.compile(r"first tr(y|ies)", re.I)
    return [n for n in names if not any(f"`{n}`" in r and first.search(r) for r in rows)]


def main(argv):
    path = argv[1] if len(argv) > 1 else os.path.join(SRC, "target", "live-out", "second-tries.txt")
    try:
        names = sorted({l.split("\t")[0] for l in open(path, encoding="utf-8") if l.strip()})
    except OSError:
        print("second tries: no journal (no live run)")
        return 0
    rows = [l for l in open(DEFECTS, encoding="utf-8") if l.startswith("| ")]
    missing = unrecorded(names, rows)
    if missing:
        print("SECOND TRIES WITH NO FOUND-DEFECTS ROW (a row naming the scenario in backticks and its first try): "
              + ", ".join(missing), file=sys.stderr)
        return 1
    print(f"second tries: {len(names)}, each has its found-defects row" if names else "second tries: none")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
