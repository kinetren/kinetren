#!/usr/bin/env bash
# heavy.sh <command> [args...] — run a HEAVY command inside the machine's memory bound (found-defects 849).
#
# The machine went down out of memory twice (2026-12-08 21:01, 2026-12-09 01:04; the owner, kkt-26.12.09 K1): every
# session's builds, tests, live checks, finish.sh and release builds drew on one 36 GB with no swap, and the kernel's
# OOM killer took the desktop's processes with them. A rule ("no whole-workspace runs while finish.sh runs") was a
# request, not a bound. Now every heavy command runs in a systemd user slice:
#
#   kinetren-heavy.slice              the ceiling of ALL heavy work: KT_HEAVY_MAX_G (default: the machine's memory less
#                                     10 GB), no swap. The OOM killer acts inside it; the desktop survives.
#   kinetren-heavy-<session>.slice    one per session (its worktree's name): KT_SESSION_MAX (default 14G), so one
#                                     session's runaway cannot take the others' room.
#   run-<…>.scope                     the command itself.
#
# Runtime properties only (`systemctl --user set-property --runtime`): a drop-in under /run that the next boot
# forgets; no unit file is written into the user's configuration. Inside an outer heavy.sh (KT_HEAVY_INSIDE=1) the command runs as is:
# finish.sh's own steps are already bounded. Without systemd-run (Windows, a container, CI) the command runs as is
# and says so once.
#
# The system's Docker runs its containers in system.slice, outside this user slice (the review's F1 on 7459a888): a
# container stage calls `heavy.sh --yield <size> docker run --memory=<size> --memory-swap=<size> …`, and the heavy
# slice gives up that much of its ceiling while the container runs, so the two together stay under the machine.
#
# The jobs follow the session's bound: CARGO_BUILD_JOBS and NEXTEST_TEST_THREADS, when unset, are one per ~1.5 GB of
# KT_SESSION_MAX (9 for 14 GB), so the ceiling is not met by cargo's one job per core and turned into random kills.
#
#   usage: scripts/heavy.sh cargo nextest run -p kt-engine
#          KT_SESSION_MAX=20G scripts/heavy.sh ./scripts/finish.sh
#          scripts/heavy.sh --yield 14G docker run --memory=14G --memory-swap=14G …
set -euo pipefail

if [ $# -eq 0 ]; then
    echo "usage: $0 [--yield <size>] <command> [args...]" >&2
    exit 2
fi

# the machine's memory in GB, and the ceiling of all heavy work under it: 10 GB stay outside for the desktop, the
# sessions' own processes and the system's Docker (the review's defaults)
total_kb=$(awk '/^MemTotal:/ {print $2}' /proc/meminfo)
total_g=$((total_kb / 1024 / 1024))
heavy_g="${KT_HEAVY_MAX_G:-$((total_g > 16 ? total_g - 10 : total_g / 2))}"
session_max="${KT_SESSION_MAX:-14G}"
session_g="${session_max%G}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-$((session_g * 2 / 3 > 1 ? session_g * 2 / 3 : 1))}"
export NEXTEST_TEST_THREADS="${NEXTEST_TEST_THREADS:-$CARGO_BUILD_JOBS}"
has_systemd() {
    command -v systemd-run > /dev/null && systemctl --user show-environment > /dev/null 2>&1
}

if [ "$1" = "--yield" ]; then
    # a container outside the slice: the slice's ceiling is lowered by its size while it runs, and set back after
    size="${2%G}"
    shift 2
    if has_systemd; then
        systemctl --user set-property --runtime kinetren-heavy.slice MemoryMax="$((heavy_g > size + 2 ? heavy_g - size : 2))G" MemorySwapMax=0
        trap 'systemctl --user set-property --runtime kinetren-heavy.slice MemoryMax="${heavy_g}G" MemorySwapMax=0' EXIT
    fi
    "$@"
    exit $?
fi
if [ -n "${KT_HEAVY_INSIDE:-}" ]; then
    exec "$@"
fi
export KT_HEAVY_INSIDE=1
if ! has_systemd; then
    echo "heavy.sh: no systemd user manager here: '$1' runs with no memory bound" >&2
    exec "$@"
fi

# the session: its worktree's name (each session works in its own); a slice name takes no dash but as a level
root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel 2> /dev/null || pwd)
session=$(basename "$root" | tr -c 'a-zA-Z0-9_\n' '_')
slice="kinetren-heavy-${session}.slice"

systemctl --user set-property --runtime kinetren-heavy.slice MemoryMax="${heavy_g}G" MemorySwapMax=0
systemctl --user set-property --runtime "$slice" MemoryMax="$session_max" MemorySwapMax=0
exec systemd-run --user --scope --quiet --slice="$slice" \
    -p MemorySwapMax=0 -- "$@"
