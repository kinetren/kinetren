#!/usr/bin/env bash
# heavy.sh <command> [args...] — run a HEAVY command inside the machine's memory bound (found-defects 849).
#
# The machine went down out of memory twice (2026-12-08 21:01, 2026-12-09 01:04; the owner, kkt-26.12.09 K1): every
# session's builds, tests, live checks, finish.sh and release builds drew on one 36 GB with no swap, and the kernel's
# OOM killer took the desktop's processes with them. A rule ("no whole-workspace runs while finish.sh runs") was a
# request, not a bound. Now every heavy command runs in a systemd user slice:
#
#   kinetren-heavy.slice              the ceiling of ALL heavy work: KT_HEAVY_MAX (default: the machine's memory less
#                                     8 GB for the desktop), no swap. The OOM killer acts inside it; the desktop survives.
#   kinetren-heavy-<session>.slice    one per session (its worktree's name): KT_SESSION_MAX (default 14G), so one
#                                     session's runaway cannot take the others' room.
#   run-<…>.scope                     the command itself.
#
# Runtime properties only (`systemctl --user set-property --runtime`): a drop-in under /run that the next boot
# forgets; no unit file is written into the user's configuration. Inside an outer heavy.sh (KT_HEAVY_INSIDE=1) the command runs as is:
# finish.sh's own steps are already bounded. Without systemd-run (Windows, a container, CI) the command runs as is
# and says so once.
#
#   usage: scripts/heavy.sh cargo nextest run -p kt-engine
#          KT_SESSION_MAX=20G scripts/heavy.sh ./scripts/finish.sh
set -euo pipefail

if [ $# -eq 0 ]; then
    echo "usage: $0 <command> [args...]" >&2
    exit 2
fi
if [ -n "${KT_HEAVY_INSIDE:-}" ]; then
    exec "$@"
fi
export KT_HEAVY_INSIDE=1
if ! command -v systemd-run > /dev/null || ! systemctl --user show-environment > /dev/null 2>&1; then
    echo "heavy.sh: no systemd user manager here: '$1' runs with no memory bound" >&2
    exec "$@"
fi

# the machine's memory in GB, and the ceiling of all heavy work under it
total_kb=$(awk '/^MemTotal:/ {print $2}' /proc/meminfo)
total_g=$((total_kb / 1024 / 1024))
heavy_max="${KT_HEAVY_MAX:-$((total_g > 12 ? total_g - 8 : total_g / 2))G}"
session_max="${KT_SESSION_MAX:-14G}"

# the session: its worktree's name (each session works in its own); a slice name takes no dash but as a level
root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel 2> /dev/null || pwd)
session=$(basename "$root" | tr -c 'a-zA-Z0-9_\n' '_')
slice="kinetren-heavy-${session}.slice"

systemctl --user set-property --runtime kinetren-heavy.slice MemoryMax="$heavy_max" MemorySwapMax=0
systemctl --user set-property --runtime "$slice" MemoryMax="$session_max" MemorySwapMax=0
exec systemd-run --user --scope --quiet --slice="$slice" \
    -p MemorySwapMax=0 -- "$@"
