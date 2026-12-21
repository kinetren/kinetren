#!/usr/bin/env bash
# The measuring instrument of arm-build (change arm-build, design D2): the tests that hold the stored references,
# cross-built for Linux aarch64 in the image of packaging/Dockerfile.aarch64 and run under qemu-aarch64 with
# KT_PRINT_DIFF=only — each comparison prints what lies between the run and the reference and judges nothing
# (determinism-relaxed D2). At the end the script counts the lines and prints the row of the design's table. A second
# reference is never stored from here.
#
# qemu is the measurement before an ARM runner exists, not the verdict: the ARM CI job runs the same tests natively
# (design D3). Under qemu there is no video adapter and no FFmpeg: the GPU cases and the cases that decode skip with
# their reasons printed.
#
# Usage:  scripts/aarch64-test.sh [nextest args…]              the measurement: with no args the three packages and
#                                                               the tests of design D2, their output kept
#         scripts/aarch64-test.sh --check [cargo check args…]  that the three packages and their tests TYPE-CHECK
#                                                               for aarch64 (no link, no run)
#
# The image is built from packaging/Dockerfile.aarch64 — an instrument of this one task, not a stage of the build
# container (whose whole text keys four caches of the CI). The cross build goes into target/aarch64-check: about 6 GB
# for the three packages' tests (the first run's number is written here by the measurement's commit). The door of that
# folder: the disk must have those 6 GB and the floor of 60 GB free (docs/orchestrator.md), or nothing is run —
# KT_AARCH64_TARGET_NEW=1 runs it on the caller's own responsibility for the disk.
# inside the machine's memory bound (found-defects 849): the script runs itself again through heavy.sh, in the user
# slice whose ceiling the OOM killer keeps to, so a run beside other sessions cannot take the desktop down. Exit 75
# is "not run": heavy.sh found no room for the container beside the other sessions' work.
# The lock: a run is a whole-crate one — the caller holds the heavy lock (flock on kinetren-heavy.lock,
# docs/orchestrator.md) around the call.
[ -n "${KT_HEAVY_INSIDE:-}" ] || exec "$(dirname "$0")/heavy.sh" "$0" "$@"
set -euo pipefail
cd "$(dirname "$0")/.." # src/

# the door of its own target (the header): the cross build's size and the disk's floor
NEED_GB=6
FLOOR_GB=60
AVAIL_GB="$(df -BG --output=avail . | tail -1 | tr -dc '0-9')"
if [ "$AVAIL_GB" -lt $((NEED_GB + FLOOR_GB)) ] && [ -z "${KT_AARCH64_TARGET_NEW:-}" ]; then
    echo "aarch64-test.sh: the disk has $AVAIL_GB GB free; the cross build is about $NEED_GB GB and the floor is $FLOOR_GB GB. Nothing is run. KT_AARCH64_TARGET_NEW=1 runs it on the caller's own responsibility for the disk" >&2
    exit 2
fi

if ! command -v docker > /dev/null; then
    echo "aarch64-test.sh: Docker is required" >&2
    exit 1
fi
IMAGE=kinetren-build:aarch64
docker build --network=host -t "$IMAGE" -f packaging/Dockerfile.aarch64 packaging

if [ ! -d fixtures/out ] && command -v ffmpeg > /dev/null; then
    bash fixtures/gen.sh
fi

# the three packages of design D2's tests, always; the tests themselves as the selection when the caller names none
PACKAGES=(-p kt-engine -p kt-fx -p kt-media)
TESTS=('test(/^t11_/) | test(/^t973c_/) | test(/^t1981_/) | test(/^t2171_/) | test(/^t2173_/) | test(/^t2315_/) | test(/^t2680_/) | test(/^t2317_/) | test(/^t2174_/) | test(/^t1019_/) | test(/^t1048_/) | test(/^t4180_/)')
if [ "$#" -gt 0 ] && [ "${1:-}" != "--check" ]; then TESTS=(); fi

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
set +e
"$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
    -e CARGO_BUILD_JOBS -e NEXTEST_TEST_THREADS -e CARGO_INCREMENTAL=0 \
    -v "$REGISTRY:/usr/local/cargo/registry" \
    -e CARGO_TARGET_DIR=/kt/src/target/aarch64-check -e RUSTFLAGS= \
    -e HOME=/tmp -e KT_PRINT_DIFF=only \
    "$IMAGE" cargo nextest run --target aarch64-unknown-linux-gnu --no-fail-fast --color never --success-output=final "${ARGS[@]}" "$@" 2>&1 | tee "$LOG"
rc=${PIPESTATUS[0]}
# the row of design D2's table: an audio line is `KT_DIFF audio <label> max … rms … dBFS lu … band … dB`, a frame
# line `KT_DIFF frame <label> worst … over1 …% mean …`, each measure its own field
awk -F'\t' '
    function num(s, p) { split(s, p, " "); return p[2] + 0 }
    $1 ~ /KT_DIFF audio/ && !seen[$0]++ {
        a++
        mx = num($3); rms = num($4); lu = num($5); band = num($6)
        if (mx != 0) am++
        if (mx > amax) { amax = mx; amaxl = $2 }
        if (lu > alu) { alu = lu; alul = $2 }
        if (band > aband) { aband = band; abandl = $2 }
        if (arms == "" || rms > arms) { arms = rms; armsl = $2 }
    }
    $1 ~ /KT_DIFF frame/ && !seen[$0]++ {
        f++
        w = num($3)
        if (w != 0) fm++
        if (w > fworst) { fworst = w; fworstl = $2 }
    }
    END {
        printf("the measurement (arm-build, design D2): audio cases %d of %d moved\n", am, a)
        printf("    largest max |Δ| %g (%s); largest LU %g (%s); largest band %g dB (%s); largest RMS %g dBFS (%s)\n", amax, amaxl, alu, alul, aband, abandl, arms, armsl)
        printf("    frames %d of %d moved; worst %g (%s)\n", fm, f, fworst, fworstl)
        if (a + f == 0) print "    NO KT_DIFF LINE WAS PRINTED: the run built nothing or the filter matched nothing — the log is the truth"
    }' "$LOG"
echo "aarch64-test.sh: nextest rc=$rc; the log: $LOG"
exit "$rc"
