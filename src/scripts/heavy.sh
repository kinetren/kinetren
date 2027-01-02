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
# a virtual machine whose host takes memory back (virtio_balloon): MemTotal is what is left now, and it may shrink under
# a run already started, which no slice can bound (found-defects 849: 16.6 GB ballooned away on 2026-12-09). Said, so
# a red under a small machine is read as the host's, not the code's
balloon_kb=$(awk '/^Balloon:/ {print $2}' /proc/meminfo)
if [ "${balloon_kb:-0}" -gt $((1024 * 1024)) ] && [ -z "${KT_HEAVY_INSIDE:-}" ]; then
    echo "heavy.sh: the host's balloon holds $((balloon_kb / 1024 / 1024)) GB of this machine; ${total_g} GB are left, the ceilings follow them" >&2
fi
heavy_g="${KT_HEAVY_MAX_G:-$((total_g > 16 ? total_g - 10 : total_g / 2))}"
# a session never above the whole slice: under a balloon the slice may be smaller than the session's default
session_g="${KT_SESSION_MAX:-14G}"
session_g="${session_g%G}"
[ "$session_g" -gt "$heavy_g" ] && session_g="$heavy_g"
session_max="${session_g}G"
# what is free now, against the session's bound: a smaller machine than assumed is said at once, before the run
avail_g=$(( $(awk '/^MemAvailable:/ {print $2}' /proc/meminfo) / 1024 / 1024 ))
if [ "$avail_g" -lt "$session_g" ] && [ -z "${KT_HEAVY_INSIDE:-}" ]; then
    echo "heavy.sh: only ${avail_g} GB are free now, under the session's ${session_g} GB: the run may be killed for memory" >&2
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-$((session_g * 2 / 3 > 1 ? session_g * 2 / 3 : 1))}"
export NEXTEST_TEST_THREADS="${NEXTEST_TEST_THREADS:-$CARGO_BUILD_JOBS}"
# The workshop's rustc cache (2026-12-30, the owner's «how do we speed the work up?»): sccache keeps the DEPENDENCIES'
# artifacts by the hash of their inputs, so a new worktree's first build compiles only its own crates — the registry
# crates come from the cache in seconds. Every worktree keeps its own target: a shared target directory is unsound
# here, cargo names a workspace crate's artifact by its path RELATIVE to the workspace root (the same
# libkt_engine-<hash>.rlib in two worktrees, measured 2026-12-30), so two worktrees would write one slot and one
# could take the other's rlib for fresh. The cache's place and size are the machine's (sccache's own
# configuration file in the user's configuration directory, written by hand — never by this script: runtime
# properties only, as below), never a condition of what ships: the containers take no RUSTC_WRAPPER from the
# host, and cargo's incremental units (the workspace's own crates) pass through uncached. The server starts
# OUTSIDE the scope: started from within the command, it stays in that scope under its ceiling. KT_NO_SCCACHE=1
# runs uncached; without sccache on the PATH nothing changes.
if [ -z "${RUSTC_WRAPPER:-}" ] && [ -z "${KT_NO_SCCACHE:-}" ] && command -v sccache > /dev/null 2>&1; then
    export RUSTC_WRAPPER="$(command -v sccache)"
fi
if [ -n "${RUSTC_WRAPPER:-}" ] && [ "${RUSTC_WRAPPER##*/}" = sccache ] && [ -z "${KT_HEAVY_INSIDE:-}" ]; then
    "$RUSTC_WRAPPER" --start-server > /dev/null 2>&1 || true
fi
has_systemd() {
    command -v systemd-run > /dev/null && systemctl --user show-environment > /dev/null 2>&1
}

if [ "$1" = "--container-size" ]; then
    # the bound a container stage asks for: the session's, and never more than the slice can give up (2 GB stay)
    c=$((heavy_g > 4 ? heavy_g - 2 : 2))
    echo "$((session_g < c ? session_g : c))G"
    exit 0
fi
if [ "$1" = "--yield" ]; then
    # a container outside the slice: the slice's ceiling is lowered by its size while it runs, and set back after
    size="${2%G}"
    shift 2
    if has_systemd; then
        # one container at a time on the machine (the review's N1 on 779fcd20): two yields did not add up, and the
        # first to end gave the whole ceiling back while the second still ran
        lock="${XDG_RUNTIME_DIR:-/tmp}/kinetren-heavy-yield.lock"
        exec 8> "$lock"
        if ! flock -n 8; then
            echo "heavy.sh: another container stage holds the machine's container slot; waiting for it" >&2
            flock 8
        fi
        target=$((heavy_g > size + 2 ? heavy_g - size : 2))
        # the slice's work must fit under the lowered ceiling first (F2): lowered at once, the kernel would take the
        # difference from the other sessions' builds and the OOM killer would end one of them, a red that looks like a
        # defect. Waited for, bounded: past the bound the ceiling is lowered anyway, and said.
        # Work is what the kernel cannot take back when the ceiling comes down (no swap): the slice's anonymous and
        # shared memory, the file pages that are dirty or in write-back, and the kernel's unreclaimable memory
        # (`memory.stat`) — not `MemoryCurrent`: that counts the page cache of every target a session has read and
        # written, which the kernel reclaims when the ceiling comes down. On 2026-12-15 a gate that read
        # `MemoryCurrent` refused every container stage for an hour while the slice held 22 GB of page cache and
        # 1 MB of work (found-defects 1048, features-slow); the dirty pages and the kernel's part were named by
        # spec's review of 2e214e7f (A15)
        slice_work_kb() {
            local cg stat
            cg=$(systemctl --user show kinetren-heavy.slice -p ControlGroup --value 2> /dev/null) || cg=
            stat="/sys/fs/cgroup${cg}/memory.stat"
            if [ -n "$cg" ] && [ -r "$stat" ]; then
                awk 'BEGIN { n = split("anon shmem file_dirty file_writeback slab_unreclaimable kernel_stack pagetables sec_pagetables percpu sock vmalloc unevictable", k, " "); for (i = 1; i <= n; i++) want[k[i]] = 1 } $1 in want { s += $2 } END { print int(s / 1024) }' "$stat"
            else
                echo $(( $(systemctl --user show kinetren-heavy.slice -p MemoryCurrent --value 2> /dev/null || echo 0) / 1024 ))
            fi
        }
        waited=0
        while :; do
            now=$(slice_work_kb)
            [[ "$now" =~ ^[0-9]+$ ]] || now=0
            [ "$now" -lt $((target * 1024 * 1024)) ] && break
            if [ "$waited" -ge 600 ]; then
                # lowered anyway, the ceiling would kill the other sessions' work (the review of 89f32261): the stage
                # does not run, and says why, rather than take the room by killing
                echo "heavy.sh: the slice still holds $((now / 1024 / 1024)) GB of work after 10 min, over the ${target} GB the container leaves it: the container stage does not run now (the machine is too small for it beside the other sessions' work)" >&2
                exit 75
            fi
            [ $((waited % 60)) -eq 0 ] && echo "heavy.sh: waiting for the slice's work ($((now / 1024 / 1024)) GB) to fit under ${target} GB before the container" >&2
            sleep 5
            waited=$((waited + 5))
        done
        systemctl --user set-property --runtime kinetren-heavy.slice MemoryMax="${target}G" MemorySwapMax=0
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
# the kernel's own OOM killer picks heavy work first (found-defects 849, 2026-12-09 08:39): the balloon shrank the
# machine under the slices' ceilings, the OOM was global, and it took a rustc running in the desktop's scope, and
# systemd stopped that whole scope, every session with it. The highest score makes a global OOM end a build or a test,
# never the desktop; raising one's own score needs no privilege, and the children inherit it
echo 1000 > /proc/self/oom_score_adj 2> /dev/null || true
exec systemd-run --user --scope --quiet --slice="$slice" \
    -p MemorySwapMax=0 -- "$@"
