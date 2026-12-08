#!/usr/bin/env python3
"""The second-try journal's check (stage 28, the orchestrator's step 2; spec-engine's F1).

A live scenario green only on its lone retry was red on its first try under the full run, and that red is a
defect until it is explained: `live-check.sh` writes each such scenario into `<live-out>/second-tries.txt`, one line
per retry (name, time, commit, the first try's folder), and this check fails while one of them has no row in
`docs/found-defects.md` that names the scenario in backticks AND THIS RUN: the commit or the time of its journal
line. An old row about the same scenario does not cover a new second try: the four scenarios the journal was made
for already had rows, and any new red of theirs passed by them. finish.sh runs it after the live stage.

    usage: second-tries.py [<second-tries.txt>] [--defects <found-defects.md>]
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.dirname(HERE)
DEFECTS = os.path.join(os.path.dirname(SRC), "docs", "found-defects.md")


def unrecorded(tries, rows):
    """The second tries no row acknowledges: a row names the scenario in backticks and the run, its commit or time."""
    def known(name, when, commit):
        marks = [m for m in (when, commit) if m and m != "?"]
        return any(f"`{name}`" in r and any(m in r for m in marks) for r in rows)
    return [f"{n} ({c}, {w})" for n, w, c in tries if not known(n, w, c)]


def main(argv):
    args = argv[1:]
    defects = DEFECTS
    if "--defects" in args:
        i = args.index("--defects")
        defects = args[i + 1]
        del args[i:i + 2]
    path = args[0] if args else os.path.join(SRC, "target", "live-out", "second-tries.txt")
    try:
        lines = [l.rstrip("\n").split("\t") for l in open(path, encoding="utf-8") if l.strip()]
    except OSError:
        print("second tries: no journal (no live run)")
        return 0
    tries = [(f[0], f[1] if len(f) > 1 else "", f[2] if len(f) > 2 else "") for f in lines]
    rows = [l for l in open(defects, encoding="utf-8") if l.startswith("| ")]
    missing = unrecorded(tries, rows)
    if missing:
        print("SECOND TRIES WITH NO FOUND-DEFECTS ROW (a row naming the scenario in backticks and this run's commit or "
              "time): " + ", ".join(missing), file=sys.stderr)
        return 1
    print(f"second tries: {len(tries)}, each acknowledged by a row naming its run" if tries else "second tries: none")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
