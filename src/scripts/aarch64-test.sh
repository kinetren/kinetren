#!/usr/bin/env bash
# The measuring instrument of arm-build (change arm-build, design D2): the tests that hold the stored references,
# cross-built for Linux aarch64 in the image of packaging/Dockerfile.aarch64 and run under qemu-aarch64 with
# KT_PRINT_DIFF=only — each comparison prints what lies between the run and the reference and judges nothing
# (determinism-relaxed D2). At the end the script counts the lines and prints the row of the design's table. A second
# reference is never stored from here.
#
# qemu is the measurement before an ARM runner exists, not the verdict: the ARM CI job runs the same tests natively
# (design D3). Under qemu there is no video adapter and no FFmpeg: the GPU cases and the cases that decode skip with
# their reasons printed. A test's wait is bounded by the test's own guard (kt_time::test_deadline(), t1671), never by
# this script: under emulation a slow test is slow, and one that ends by its guard says so itself.
#
# Usage:  scripts/aarch64-test.sh [nextest args…]              the measurement: with no args the three packages and
#                                                               the twelve tests of design D2 (fourteen functions:
#                                                               t11 has three), their output kept
#         scripts/aarch64-test.sh --judge                           the same fourteen with the comparisons
#                                                               JUDGING, as the stage does: whether aarch64
#                                                               stands within every class is read here
#         scripts/aarch64-test.sh --check [cargo check args…]  that the three packages and their tests TYPE-CHECK
#                                                               for aarch64 (no link, no run)
#
# The image is built from packaging/Dockerfile.aarch64 — an instrument of this one task, not a stage of the build
# container (whose whole text keys four caches of the CI); it takes 2.77 GB once. The cross build goes into
# target/aarch64-check: 21 GB for the three packages' tests (measured 2026-12-21: 170 crates, 9 min 04 s; a tree that
# changed under it rebuilds a part of that, never more than all of it). Two doors keep the disk's floor
# (the root AGENTS.md, "The orchestrating session"):
# - before a run the disk must have 24 GB — the build and the image, by fact — and the floor of 60 GB free, or nothing
#   is run; KT_AARCH64_TARGET_NEW=1 runs it on the caller's own responsibility for the disk;
# - while a container runs the free space is read four times a minute, and below the floor the instrument's container
#   is stopped (2026-12-21: the first run took 21 GB in nine minutes against the 6 GB its door named then, and crossed
#   the floor — an estimate is an estimate).
# The floor is the orchestrator's. KT_AARCH64_FLOOR_GB=<n> moves it for one run by the orchestrator's word alone: the
# number is typed by the caller, printed at the start, and the run is stopped below it.
# inside the machine's memory bound (found-defects 849): the script runs itself again through heavy.sh, in the user
# slice whose ceiling the OOM killer keeps to, so a run beside other sessions cannot take the desktop down. Exit 75
# is "not run": heavy.sh found no room for the container beside the other sessions' work.
# The lock: a run is a whole-crate one — the caller holds the heavy lock (flock on kinetren-heavy.lock,
# the root AGENTS.md, "The orchestrating session") around the call.
[ -n "${KT_HEAVY_INSIDE:-}" ] || exec "$(dirname "$0")/heavy.sh" "$0" "$@"
set -euo pipefail
cd "$(dirname "$0")/.." # src/

# the door of its own target (the header): what a first run takes — the cross build's 21 GB (measured 2026-12-21) and
# the image's 2.77 GB — and the disk's floor
NEED_GB=24
FLOOR_GB="${KT_AARCH64_FLOOR_GB:-60}"
free_gb() { df -BG --output=avail . | tail -1 | tr -dc '0-9'; }
AVAIL_GB="$(free_gb)"
if [ "${KT_AARCH64_FLOOR_GB:-}" ]; then
    echo "aarch64-test.sh: the floor of this run is $FLOOR_GB GB (KT_AARCH64_FLOOR_GB), not 60 — by the orchestrator's word"
fi
if [ "$AVAIL_GB" -lt $((NEED_GB + FLOOR_GB)) ] && [ -z "${KT_AARCH64_TARGET_NEW:-}" ]; then
    echo "aarch64-test.sh: the disk has $AVAIL_GB GB free; the build with its image is $NEED_GB GB and the floor is $FLOOR_GB GB. Nothing is run. KT_AARCH64_TARGET_NEW=1 runs it on the caller's own responsibility for the disk" >&2
    exit 2
fi

# the floor is watched while a container runs: every 15 s the free space is read; below the floor the instrument's
# container is stopped, and the run ends by its own code. The watcher is one for the whole script (started below,
# after the image exists; ended by the EXIT trap).
watch_floor() {
    local a
    while sleep 15; do
        a="$(free_gb)"
        if [ "$a" -lt "$FLOOR_GB" ]; then
            echo "aarch64-test.sh: the disk has $a GB free, below the floor of $FLOOR_GB GB — the run is stopped" >&2
            docker ps -q --filter "ancestor=$IMAGE" | xargs -r docker stop -t 5 > /dev/null
            exit 2
        fi
    done
}

if ! command -v docker > /dev/null; then
    echo "aarch64-test.sh: Docker is required" >&2
    exit 1
fi
IMAGE=kinetren-build:aarch64
docker build --network=host -t "$IMAGE" -f packaging/Dockerfile.aarch64 packaging

# one watcher for the whole script, started once the image exists (it stops the containers of that image): the EXIT
# trap ends it on every path — a command that fails under errexit, a signal, the end (2026-12-22: the check branch
# started its own under errexit, and a failed check left it behind)
watch_floor & WATCH=$!
trap 'kill "$WATCH" 2> /dev/null || true' EXIT

if [ ! -d fixtures/out ] && command -v ffmpeg > /dev/null; then
    bash fixtures/gen.sh
fi

# the three packages of design D2's tests, always; the tests themselves as the selection when the caller names none
PACKAGES=(-p kt-engine -p kt-fx -p kt-media)
TESTS=('test(/^t11_/) | test(/^t973c_/) | test(/^t1981_/) | test(/^t2171_/) | test(/^t2173_/) | test(/^t2315_/) | test(/^t2680_/) | test(/^t2317_/) | test(/^t2174_/) | test(/^t1019_/) | test(/^t1048_/) | test(/^t4180_/)')
if [ "$#" -gt 0 ] && [ "${1:-}" != "--check" ] && [ "${1:-}" != "--judge" ]; then TESTS=(); fi
# --judge: the comparisons judge (no KT_PRINT_DIFF); the measurement: they print and judge nothing
MODE=measure
if [ "${1:-}" = "--judge" ]; then shift; MODE=judge; unset KT_PRINT_DIFF || true; else export KT_PRINT_DIFF=only; fi

UID_GID="$(id -u):$(id -g)"
# the crates.io registry cache: the host's, or a volume handed to this user (cargo-registry.sh)
REGISTRY="$(scripts/cargo-registry.sh "$IMAGE")"
# The REPOSITORY is mounted at /kt and the build runs in /kt/src: compile-time paths (env!("CARGO_MANIFEST_DIR"))
# become /kt/src/…, as the other container scripts have it, so tests reaching the repository root (../../..) find it.
# the system's Docker runs the container outside the user slice (found-defects 849, the review's F1): bounded by its
# own --memory, and the heavy slice gives that much up while it runs
# the session's bound, never more than the machine's heavy slice can give up (a balloon may have made it small)
CMAX="$(dirname "$0")/heavy.sh"
CMAX="$("$CMAX" --container-size)"
# the log of a run: beside the target, by an absolute path (never a relative one after a cd)
LOG="$PWD/target/aarch64-check.log"
if [ "${1:-}" = "--check" ]; then
    shift
    "$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
        -e CARGO_BUILD_JOBS -e CARGO_INCREMENTAL=0 \
        -v "$REGISTRY:/usr/local/cargo/registry" \
        -e CARGO_TARGET_DIR=/kt/src/target/aarch64-check -e RUSTFLAGS= \
        -e HOME=/tmp \
        "$IMAGE" cargo check --target aarch64-unknown-linux-gnu --all-targets "${PACKAGES[@]}" "$@"
    exit $?
fi
# what nextest is asked: the packages, the tests when they are the default, then the caller's own arguments
ARGS=("${PACKAGES[@]}")
if [ "${#TESTS[@]}" -gt 0 ]; then ARGS+=(-E "${TESTS[0]}"); fi
# the measurement: the output of every test is kept to the end (`--success-output=final`), for the lines to count
set +e
"$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
    -e CARGO_BUILD_JOBS -e NEXTEST_TEST_THREADS -e CARGO_INCREMENTAL=0 \
    -v "$REGISTRY:/usr/local/cargo/registry" \
    -e CARGO_TARGET_DIR=/kt/src/target/aarch64-check -e RUSTFLAGS= \
    -e HOME=/tmp -e KT_PRINT_DIFF \
    "$IMAGE" cargo nextest run --target aarch64-unknown-linux-gnu --no-fail-fast --color never --success-output=final "${ARGS[@]}" "$@" 2>&1 | tee "$LOG"
rc=${PIPESTATUS[0]}
if [ "$MODE" = judge ]; then
    echo "aarch64-test.sh --judge: nextest rc=$rc (0 — every comparison stood within its class); the log: $LOG"
    exit "$rc"
fi
# the row of design D2's table. nextest prints a captured line without its tabs: an audio line reads
# `KT_DIFF audio<label>max … rms … dBFS lu … band … dB`, a frame line `KT_DIFF frame<label>worst … over1 …% mean …`
python3 - "$LOG" <<'PY'
import re
import sys

audio = re.compile(r"KT_DIFF audio(.*?)max (\S+)rms (\S+) dBFSlu (\S+)band (\S+) dB")
frame = re.compile(r"KT_DIFF frame(.*?)worst (\S+)over1 (\S+)%mean (\S+)")
rows, frames, tests = [], [], {}
for line in open(sys.argv[1], encoding="utf-8", errors="replace"):
    m = audio.search(line)
    if m:
        rows.append((m.group(1), *(float(g) for g in m.groups()[1:])))
        continue
    m = frame.search(line)
    if m:
        frames.append((m.group(1), float(m.group(2))))
    m = re.search(r"\b(FAIL|SIGTERM|SIGKILL|TIMEOUT|PASS)\s+\[\s*([\d.]+)s\].*?([\w-]+::\S+\s+\S+)\s*$", line.rstrip())
    if m:
        tests[m.group(3)] = (m.group(1), m.group(2))


def show(title, items, key, fmt, pick):
    # the row with the largest `key`, and the columns `pick` of THAT row - the number the title names
    if not items:
        return
    row = max(items, key=key)
    print(f"    {title} " + fmt.format(*pick(row)) + f" ({row[0].strip()})")


moved = [r for r in rows if r[1] != 0]
fmoved = [f for f in frames if f[1] != 0]
print(f"the measurement (arm-build, design D2): audio cases {len(moved)} of {len(rows)} moved")
show("largest max |Δ|", rows, lambda r: r[1], "{:g}; rms {:g} dBFS, lu {:g}, band {:g} dB", lambda r: r[1:])
show("largest LU", rows, lambda r: r[3], "{:g}", lambda r: r[3:])
show("largest band", rows, lambda r: r[4], "{:g} dB", lambda r: r[4:])
show("largest RMS", rows, lambda r: r[2], "{:g} dBFS", lambda r: r[2:])
print(f"    frames {len(fmoved)} of {len(frames)} moved")
show("worst frame", frames, lambda f: f[1], "{:g}", lambda f: f[1:])
for label, mx, rms, lu, band in moved[:40]:
    print(f"    MOVED {label.strip()}: max {mx:g} rms {rms:g} dBFS lu {lu:g} band {band:g} dB")
ends = {}
for name, (kind, secs) in sorted(tests.items()):
    ends.setdefault(kind, []).append(f"{name.split('::')[-1]} ({secs}s)")
for kind, names in ends.items():
    print(f"    tests {kind}: {len(names)} — " + ", ".join(names))
if not rows and not frames:
    print("    NO KT_DIFF LINE WAS PRINTED: the run built nothing or the filter matched nothing — the log is the truth")
PY
echo "aarch64-test.sh: nextest rc=$rc; the log: $LOG"
exit "$rc"
