#!/usr/bin/env python3
"""merge-plan.py <repository root> [--why] — the workspace members a diff makes the merge rule test.

stdin: `cargo metadata --no-deps --format-version 1`; the diff's paths (relative to the repository root, one per
line) come in the environment as MERGE_RULE_PATHS.

A path belongs to the member whose manifest directory is the longest prefix of it (`src/libs/<crate>`,
`src/apps/<crate>`). A member that depends on a touched member is touched too, transitively: a kt-model edit
reaches kt-engine, kt-app and the plugins — unless the path lies under the member's own `tests/` or `benches/`:
its dependents consume its library, not its test files, so those touch the member alone. The workspace's own
Cargo.toml, Cargo.lock, .cargo/config.toml or rust-toolchain file under src/ touches EVERY member — there the
closure cannot be trusted.

Prints one member per line, none when the diff stays outside the members (docs, scripts, workflows). With
--why each line is `member  <-  what pulled it in` (the diff's own paths for the first, a dependent's name
above it).
"""
import json
import os
import sys

EVERYTHING = ("src/Cargo.toml", "src/Cargo.lock", "src/.cargo/config.toml")


def main() -> int:
    why = "--why" in sys.argv[1:]
    roots = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(roots) != 1:
        print("usage: merge-plan.py <repository root> [--why]", file=sys.stderr)
        return 2
    repo = os.path.abspath(roots[0])
    paths = [p for p in os.environ.get("MERGE_RULE_PATHS", "").splitlines() if p]

    meta = json.load(sys.stdin)
    member_dir = {}  # name -> its manifest's directory, relative to the repository
    for p in meta["packages"]:
        member_dir[p["name"]] = os.path.relpath(os.path.dirname(os.path.abspath(p["manifest_path"])), repo)
    names = set(member_dir)

    touched = {}  # name -> why
    own_only = set()  # a member whose own tests changed: tested whole, but nothing downstream consumes them
    everything = False
    for path in paths:
        if path in EVERYTHING or path.startswith("src/rust-toolchain"):
            everything = True
        best = None
        for name, d in member_dir.items():
            if (path == d or path.startswith(d + "/")) and (best is None or len(d) > len(member_dir[best])):
                best = name
        if best is not None:
            touched.setdefault(best, "the diff")
            if path.startswith((member_dir[best] + "/tests/", member_dir[best] + "/benches/")):
                own_only.add(best)
    if everything:
        for name in sorted(names):
            print(f"{name}  <-  the diff touches the workspace's manifest, lock, cargo config or toolchain" if why else name)
        return 0

    depends_on = {n: set() for n in names}
    for p in meta["packages"]:
        for d in p["dependencies"]:
            if d.get("source") is None and d["name"] in names:
                depends_on[p["name"]].add(d["name"])
    result = dict(touched)
    frontier = [n for n in touched if n not in own_only]
    while frontier:
        cur = frontier.pop()
        for name in sorted(names):
            if cur in depends_on[name] and name not in result:
                result[name] = cur
                frontier.append(name)
    for name in sorted(result):
        print(f"{name}  <-  {result[name]}" if why else name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
