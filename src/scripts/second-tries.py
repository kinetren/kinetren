#!/usr/bin/env python3
"""The second-try journal's check.

A live scenario green only on its lone retry was red on its first try under the full run, and that red is a
defect until it is explained: `live-check.sh` writes each such scenario into `<live-out>/second-tries.txt`, one line
per retry (name, time, commit, the first try's folder), and this check fails while one of them has no
acknowledgement in its OWN scenario file — a comment line of `src/scripts/live/<name>.py` that says "second try"
AND THIS RUN: the commit or the time of its journal line. An old acknowledgement about the same scenario does not
cover a new second try. The line names the cause and leaves with the fix (no list of defects is kept: the owner,
2027-01-02). finish.sh runs the check after the live stage.

    usage: second-tries.py [<second-tries.txt>] [--live <dir of the scenarios>]
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.dirname(HERE)
LIVE = os.path.join(SRC, "scripts", "live")


def unrecorded(tries, live):
    """The second tries no scenario file acknowledges: a comment says "second try" and the run — its commit or time."""
    def known(name, when, commit):
        path = os.path.join(live, f"{name}.py")
        try:
            text = open(path, encoding="utf-8").read()
        except OSError:
            return False
        marks = [m for m in (when, commit) if m and m != "?"]
        return any("second try" in l.lower() and any(m in l for m in marks) for l in text.splitlines())
    return [f"{n} ({c}, {w})" for n, w, c in tries if not known(n, w, c)]


def main(argv):
    args = argv[1:]
    live = LIVE
    if "--live" in args:
        i = args.index("--live")
        live = args[i + 1]
        del args[i:i + 2]
    path = args[0] if args else os.path.join(SRC, "target", "live-out", "second-tries.txt")
    try:
        lines = [l.rstrip("\n").split("\t") for l in open(path, encoding="utf-8") if l.strip()]
    except OSError:
        print("second tries: no journal (no live run)")
        return 0
    tries = [(f[0], f[1] if len(f) > 1 else "", f[2] if len(f) > 2 else "") for f in lines]
    missing = unrecorded(tries, live)
    if missing:
        print("SECOND TRIES WITH NO ACKNOWLEDGEMENT (a comment line of the scenario's own file saying \"second try\" "
              "and this run's commit or time): " + ", ".join(missing), file=sys.stderr)
        return 1
    print(f"second tries: {len(tries)}, each acknowledged in its scenario's file naming its run" if tries
          else "second tries: none")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
