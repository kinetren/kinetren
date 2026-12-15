#!/usr/bin/env bash
# The workspace tests for Windows, under wine, in the `windows` stage of the build
# container (change windows-build): `make windows-test`.
#
# wine is the fast local loop, not the verdict — the windows-latest CI job runs the same
# tests on real Windows (mandatory locks, rename semantics, WASAPI, the CRT's math).
# Tests that cannot run there skip themselves with the reason printed (GPU, Xvfb, the
# repository guards that call python3/bash).
#
# The fixtures (src/fixtures/gen.sh) are generated on the host — the container has no
# ffmpeg binary; without them the fixture tests are skipped or fail with the reason.
#
# Usage:  scripts/windows-test.sh [nextest filter args…]      the tests, built into target/win-container
#         scripts/windows-test.sh --check [cargo check args…]  that the workspace and its tests COMPILE for Windows
#         scripts/windows-test.sh --sh <a command>            the command in the same container, under wine
#
# A test build for Windows is 49 GB, and the disk has room for one: the orchestrator's tree (found-defects 851). A
# session that changes a test for Windows proves the compile in its own worktree with --check (target/win-check: the
# metadata of a check, a few GB) and the orchestrator runs it under wine on that sha, in the tree that has the target.
# --sh runs a command there after a run built the tests (the wine prefix, the Windows FFmpeg and the target are the
# run's): to look at a device, a prefix or an exit code under wine.
# inside the machine's memory bound (found-defects 849): the script runs itself again through heavy.sh, in the user
# slice whose ceiling the OOM killer keeps to, so a run beside other sessions cannot take the desktop down
[ -n "${KT_HEAVY_INSIDE:-}" ] || exec "$(dirname "$0")/heavy.sh" "$0" "$@"
set -euo pipefail
cd "$(dirname "$0")/.." # src/

if ! command -v docker > /dev/null; then
    echo "windows-test.sh: Docker is required" >&2
    exit 1
fi
IMAGE=kinetren-build:windows
docker build --network=host --target windows -t "$IMAGE" -f packaging/Dockerfile packaging

if [ ! -d fixtures/out ] && command -v ffmpeg > /dev/null; then
    bash fixtures/gen.sh
fi

UID_GID="$(id -u):$(id -g)"
# the crates.io registry cache: the host's, or a volume handed to this user (cargo-registry.sh)
REGISTRY="$(scripts/cargo-registry.sh "$IMAGE")"
# The REPOSITORY is mounted at /kt and the build runs in /kt/src: compile-time paths
# (env!("CARGO_MANIFEST_DIR")) become /kt/src/…, so tests reaching the repository root
# (../../..) find it, and on the Windows CI runner a junction D:\kt → the checkout makes the
# same paths valid there.
# the system's Docker runs the container outside the user slice (found-defects 849, the review's F1): bounded by its
# own --memory, and the heavy slice gives that much up while it runs
# the session's bound, never more than the machine's heavy slice can give up (a balloon may have made it small)
CMAX="$("$(dirname "$0")/heavy.sh" --container-size)"
if [ "${1:-}" = "--check" ]; then
    shift
    "$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
        -e CARGO_BUILD_JOBS -e CARGO_INCREMENTAL=0 \
        -v "$REGISTRY:/usr/local/cargo/registry" \
        -e CARGO_TARGET_DIR=/kt/src/target/win-check -e RUSTFLAGS= \
        -e HOME=/tmp \
        "$IMAGE" bash -c "set -euo pipefail
scripts/fetch-ffmpeg-win.sh
cargo check --target x86_64-pc-windows-gnu --workspace --all-targets $*"
    exit $?
fi
if [ "${1:-}" = "--sh" ]; then
    shift
    "$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
        -e CARGO_BUILD_JOBS -e NEXTEST_TEST_THREADS \
        -v "$REGISTRY:/usr/local/cargo/registry" \
        -e CARGO_TARGET_DIR=/kt/src/target/win-container -e RUSTFLAGS= \
        -e WINEPREFIX=/kt/src/target/wineprefix -e HOME=/tmp \
        -e KT_FFMPEG_WIN_DIR=/kt/src/target/ffmpeg-win/9.0.2 \
        -e 'KINETREN_FFMPEG_DIR=Z:\kt\src\target\ffmpeg-win\9.0.2' \
        "$IMAGE" bash -c "set -euo pipefail
scripts/fetch-ffmpeg-win.sh
$*"
    exit $?
fi
"$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
    -e CARGO_BUILD_JOBS -e NEXTEST_TEST_THREADS \
    -v "$REGISTRY:/usr/local/cargo/registry" \
    -e CARGO_TARGET_DIR=/kt/src/target/win-container -e RUSTFLAGS= \
    -e WINEPREFIX=/kt/src/target/wineprefix -e HOME=/tmp \
    -e KT_FFMPEG_WIN_DIR=/kt/src/target/ffmpeg-win/9.0.2 \
    -e 'KINETREN_FFMPEG_DIR=Z:\kt\src\target\ffmpeg-win\9.0.2' \
    "$IMAGE" bash -c "set -euo pipefail
scripts/fetch-ffmpeg-win.sh
cargo nextest run --target x86_64-pc-windows-gnu --workspace --no-fail-fast $*"
