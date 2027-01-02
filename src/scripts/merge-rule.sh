#!/usr/bin/env bash
# merge-rule.sh [--dry-run] [--why] [<base>] — what must be green before a change lands on master, chosen BY THE
# DIFF (the owner, 2026-12-29: «how do we speed the work up?»; a rule of whole suites cost 15–25 minutes a merge, and most
# merges touch one or two crates).
#
# Run it in the tree that will be merged: an agent's worktree at its tip after `git merge master` there (that
# tree is what master's own merge commit will hold, byte for byte, when the merge into master is trivial), or a
# tree with the merge staged (`git merge --no-commit <branch>`). Never in the main checkout: the guards walk the
# repository's root, and `.claude/worktrees/` inside it would be read as sources (dist-check found the worktrees'
# Dockerfiles there on 2026-12-30). The change is read from that tree:
#   - staged: the index against <base> (master by default);
#   - else the tip: the merge base of <base> and HEAD against HEAD.
# From the paths (scripts/merge-plan.py): the workspace members touched — the crates whose directories hold the
# paths — and every member that depends on them, transitively (a member's own `tests/` touch it alone: its
# dependents consume its library, not its test files). `cargo nextest run` runs THOSE members whole.
# Whatever the diff, always:
#   - kt-cli whole: the catchers that read the sources, the workflows and the scripts (dist_guard, readme_guard,
#     name_guard);
#   - kt-app's readers: i18n_tests (t933 — Cyrillic outside ru.toml), reach_tests (t799, t804, t823 — the
#     registries' and the scenarios' checks), font_tests::t100 — skipped when kt-app itself is in the diff;
#   - clippy --all-targets of the same members;
#   - `openspec validate --all --strict`; the five cells of every found-defects row the diff adds or changes.
# The whole-workspace suite stays where it was: the change's own finish run before "done" (docs/orchestrator.md),
# and the CI runs it on every push. The workspace's own Cargo.toml, Cargo.lock, .cargo/config or toolchain in
# the diff runs every member.
#
# A load-timing red is NOT retried here: it is rerun solo by hand — the row-1466 protocol (docs/found-defects.md).
# The script holds the machine's heavy lock for its whole run (do not wrap it in flock), never commits (a green
# run exits 0; the commit is the orchestrator's) and exits 75 under the disk floor, having run nothing.
#
#   usage: scripts/merge-rule.sh                 # the tip against master
#          scripts/merge-rule.sh --dry-run       # the plan alone
#          scripts/merge-rule.sh --why           # the plan, each member naming what pulled it in

set -uo pipefail

src=$(cd "$(dirname "$0")/.." && pwd)
root=$(git -C "$src" rev-parse --show-toplevel) || { echo "merge-rule: not inside a git repository" >&2; exit 2; }
base=master
dry=0
why=0
for arg in "$@"; do
    case "$arg" in
        --dry-run) dry=1 ;;
        --why) why=1 ;;
        -h | --help) sed -n '2,/^$/p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) echo "merge-rule: unknown option $arg" >&2; exit 2 ;;
        *) base="$arg" ;;
    esac
done

# the machine's heavy lock, once: the caller does not wrap this script in flock
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
if [ "$dry" -eq 0 ] && [ -z "${KT_MERGE_RULE_INSIDE:-}" ]; then
    exec flock "$XDG_RUNTIME_DIR/kinetren-heavy.lock" env KT_MERGE_RULE_INSIDE=1 "$0" "$@"
fi

cd "$src"
avail_kb=$(df --output=avail -k "$src" | tail -1 | tr -d ' ')
if [ "$avail_kb" -lt $((25 * 1024 * 1024)) ]; then
    echo "merge-rule: $(df -h "$src" | tail -1 | awk '{print $4}') free on $(df --output=source "$src" | tail -1) — under the 25 GB floor: nothing ran" >&2
    exit 75
fi

git rev-parse --verify -q "$base" > /dev/null || { echo "merge-rule: no ref $base" >&2; exit 2; }
mb=$(git merge-base "$base" HEAD) || { echo "merge-rule: $base and HEAD share no history" >&2; exit 2; }
if ! git diff --cached --quiet; then
    what="the staged change against $base"
    spec=(--cached "$base")
else
    what="the tip against $base (merge base $(git rev-parse --short "$mb"))"
    spec=("$mb" HEAD)
fi
paths=$(git diff --name-only "${spec[@]}")

export MERGE_RULE_PATHS="$paths"
members=$(cargo metadata --no-deps --format-version 1 2> /dev/null | python3 scripts/merge-plan.py "$root")
if [ "$?" -ne 0 ]; then
    echo "merge-rule: the plan could not be read (cargo metadata or merge-plan.py failed) — every member runs" >&2
    members=$(cargo metadata --no-deps --format-version 1 2> /dev/null \
        | python3 -c 'import json, sys; print("\n".join(sorted(p["name"] for p in json.load(sys.stdin)["packages"])))') \
        || { echo "merge-rule: cargo metadata failed twice — nothing ran" >&2; exit 2; }
fi

echo "merge-rule: $what"
git diff --shortstat "${spec[@]}"
if [ -n "$paths" ]; then
    echo "paths:"
    echo "$paths" | sed 's/^/  /'
fi
if [ -n "$members" ]; then
    echo "members tested whole (the diff's own + their dependents):"
    if [ "$why" -eq 1 ]; then
        cargo metadata --no-deps --format-version 1 2> /dev/null | python3 scripts/merge-plan.py "$root" --why | sed 's/^/  /'
    else
        echo "$members" | sed 's/^/  /'
    fi
else
    echo "members: none — the diff stays outside the workspace's crates (the readers below still run)"
fi

sel=()
for m in $members; do sel+=(-p "$m"); done
# the members on one line with a space at each end, so a first or last name is found as a whole word
flat=" $(echo "$members" | tr '\n' ' ') "
readers=1
case "$flat" in
    *" kt-cli "*) ;;
    *) sel+=(-p kt-cli) ;;
esac
case "$flat" in
    *" kt-app "*) readers=0 ;;
esac

if [ "$dry" -eq 1 ]; then
    echo
    echo "would run:"
    echo "  nextest run ${sel[*]} --no-fail-fast"
    [ "$readers" -eq 1 ] && echo "  nextest run -p kt-app -E 'test(/i18n_tests::/) | test(/reach_tests::/) | test(/font_tests::t100_/)'"
    echo "  clippy ${sel[*]} --all-targets"
    echo "  openspec validate --all --strict"
    case "$paths" in *docs/found-defects.md*) echo "  found-defects rows: five cells, six pipes" ;; esac
    exit 0
fi

FAILED=()
stage() {   # stage <name> <command...>: a red does not stop the run, so that one run shows every red
    local name=$1 t0=$SECONDS rc
    shift
    echo
    echo "== $name ($(date +%T))"
    "$@"
    rc=$?
    echo "== $name: rc $rc, $((SECONDS - t0)) s"
    [ "$rc" -eq 0 ] || FAILED+=("$name")
    return 0
}

openspec_validate() {
    local node
    node=$(command -v node 2> /dev/null || echo "$HOME/.nvm/versions/node/v24.21.0/bin/node")
    (cd "$root" && PATH="$(dirname "$node"):$PATH" openspec validate --all --strict)
}

found_rows() {
    python3 - "$root" "${spec[@]}" <<'PY'
import subprocess
import sys

root, spec = sys.argv[1], sys.argv[2:]
diff = subprocess.run(["git", "-C", root, "diff", "-U0", *spec, "--", "docs/found-defects.md"],
                      capture_output=True, text=True, check=True).stdout
bad, rows = [], 0
for n, line in enumerate(diff.splitlines(), 1):
    if not line.startswith("+") or line.startswith("+++"):
        continue
    row = line[1:]
    if not row.lstrip().startswith("|"):
        continue
    rows += 1
    pipes = row.count("|")
    cells = row.strip().strip("|").split("|")
    if pipes != 6 or len(cells) != 5:
        bad.append(f"  diff line {n}: {pipes} pipes, {len(cells)} cells: {row[:110]}")
print(f"found-defects rows added or changed: {rows}; malformed: {len(bad)}")
for b in bad:
    print(b)
sys.exit(1 if bad else 0)
PY
}

stage "nextest: ${members:-no crate of the diff} + kt-cli" \
    scripts/heavy.sh cargo nextest run ${sel[@]+"${sel[@]}"} --no-fail-fast
if [ "$readers" -eq 1 ]; then
    stage "kt-app's readers (i18n_tests, reach_tests, font_tests::t100)" \
        scripts/heavy.sh cargo nextest run -p kt-app --no-fail-fast \
            -E 'test(/i18n_tests::/) | test(/reach_tests::/) | test(/font_tests::t100_/)'
fi
stage "clippy of the same members" scripts/heavy.sh cargo clippy ${sel[@]+"${sel[@]}"} --all-targets
stage "openspec validate --all --strict" openspec_validate
case "$paths" in
    *docs/found-defects.md*) stage "found-defects rows: five cells, six pipes" found_rows ;;
esac

echo
echo "== merge rule: $what; members [$(echo "$members" | tr '\n' ' ')]"
if [ "${#FAILED[@]}" -eq 0 ]; then
    echo "GREEN — the commit is yours (this script never commits)"
    exit 0
fi
echo "RED: ${FAILED[*]}"
exit 1
