#!/usr/bin/env bash
# The FFmpeg tests against FFmpeg 9 on Linux, in the `ffmpeg-test` stage of the build
# container (change ffmpeg-9, design D5): `make ffmpeg-test`, and the `ffmpeg9` CI job.
#
# The stage builds shared FFmpeg 9.0.2 from the official source tarball into /opt/ffmpeg and
# registers it with ldconfig: the tests find it as a distribution's FFmpeg 9 is found, by
# SONAME, and KT_EXPECT_FFMPEG_MAJOR=9 makes t865 fail unless FFmpeg 9 is what actually
# loaded — a run that silently fell back to another FFmpeg (or skipped) is not an FFmpeg 9
# proof. The tests run INSIDE the container: the libraries link the container's libx264.
#
# The fixtures (src/fixtures/gen.sh) are generated on the host — the container has no
# ffmpeg binary.
#
# Usage:  scripts/ffmpeg-test.sh [nextest filter args…]
# inside the machine's memory bound (found-defects 849): the script runs itself again through heavy.sh, in the user
# slice whose ceiling the OOM killer keeps to, so a run beside other sessions cannot take the desktop down
[ -n "${KT_HEAVY_INSIDE:-}" ] || exec "$(dirname "$0")/heavy.sh" "$0" "$@"
set -euo pipefail
cd "$(dirname "$0")/.." # src/

if ! command -v docker > /dev/null; then
    echo "ffmpeg-test.sh: Docker is required" >&2
    exit 1
fi
IMAGE=kinetren-build:ffmpeg-test
# the CI job loads the image from its cache (keyed by the Dockerfile) and says so
if [ -z "${KT_FFMPEG_TEST_IMAGE_READY:-}" ]; then
    docker build --network=host --target ffmpeg-test -t "$IMAGE" -f packaging/Dockerfile packaging
fi
EXPECT="${KT_EXPECT_FFMPEG_MAJOR:-9}"

if [ ! -d fixtures/out ] && command -v ffmpeg > /dev/null; then
    bash fixtures/gen.sh
fi

UID_GID="$(id -u):$(id -g)"
# the crates.io registry cache: the host's, or a volume handed to this user (cargo-registry.sh)
REGISTRY="$(scripts/cargo-registry.sh "$IMAGE")"
# the repository at /kt and the build in /kt/src, as for the Windows tests: tests that reach
# the repository root (../../..) find it
# the system's Docker runs the container outside the user slice (found-defects 849, the review's F1): bounded by its
# own --memory, and the heavy slice gives that much up while it runs
# the session's bound, never more than the machine's heavy slice can give up (a balloon may have made it small)
CMAX="$("$(dirname "$0")/heavy.sh" --container-size)"
# KT_GPU_SHADOW=0: this job runs without the shadow (found-defects 1187). On the image's software device every engine
# that is not opened for an export takes one — a second device whose worker compiles pipelines beside the frames —
# and with it the job's test processes faulted at their exit: twice in the run of 2026-12-17, with the LLVM gate
# merged (the same instruction of libLLVM-15 both times); the stands of 1187 saw no fault in 64 runs without it.
# The job then witnesses the export engines as the product's export opens them (it opens no shadow) and its other
# engines without the shadow the product's preview has on a computer without a graphics card: about the closing of
# an engine WITH a shadow on this Mesa and LLVM the job says nothing — row 1187 names what is left without a
# witness. A test that needs the shadow skips with its reason under the switch (as t4552 does).
"$(dirname "$0")/heavy.sh" --yield "$CMAX" docker run --rm --memory="$CMAX" --memory-swap="$CMAX" --network=host -u "$UID_GID" -v "$PWD/..:/kt" -w /kt/src \
    -e CARGO_BUILD_JOBS -e NEXTEST_TEST_THREADS \
    -v "$REGISTRY:/usr/local/cargo/registry" \
    -e CARGO_TARGET_DIR=/kt/src/target/ffmpeg-test-container -e RUSTFLAGS= \
    -e CARGO_INCREMENTAL -e HOME=/tmp -e KT_REQUIRE_GPU \
    -e KT_EXPECT_FFMPEG_MAJOR="$EXPECT" \
    -e KT_GPU_SHADOW=0 \
    "$IMAGE" \
    cargo nextest run -p kt-ffmpeg -p kt-media -p kt-engine -p kt-cli --no-fail-fast "$@"
