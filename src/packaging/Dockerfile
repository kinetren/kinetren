# The one build container of Kinetren (change github-ci-docker-build).
#
# Ubuntu 22.04 = glibc 2.35: a binary built here runs on any system with glibc
# >= 2.35 and the system FFmpeg 6/7/8/9 (loaded at run time, invariant 10 — no
# libav* linking, so no FFmpeg packages are needed to build).
#
# Used by src/scripts/release-build.sh, the root Makefile and the release
# workflow — never copy this recipe anywhere else. RUST_TOOLCHAIN must equal
# the value in .github/workflows/ci.yml; src/scripts/dist-check.py (t834)
# keeps the two equal. Bump both together.
#
# Stages (change windows-build): `base` is the Linux build; `windows-cross` adds the
# cross toolchain for x86_64-pc-windows-gnu (mingw-w64, clang for bindgen with
# the Windows target, zip, nextest for the archive); `windows` adds wine for
# running the Windows tests here (the CI job compiles in `windows-cross` and runs
# the archive on a real Windows runner: wine is most of the image, change ci-speedup);
# the last stage `linux` is what a plain `docker build` produces, so the Linux build is
# unchanged. Select the Windows image with `--target windows`. `ffmpeg-test` alone stands on
# its own base, `base-noble` (Ubuntu 24.04, found-defects 1187), never on `base`.
#
# The base is taken by digest, not by the tag (2026-12-16): the tag `22.04` moves upstream, and
# when it does every stage builds again from the base — the Windows image began with the toolchain,
# mingw and wine once more, at the mirror's speed; the CI's caches are keyed by this file, so the
# rebuild that follows is paid there too. A newer base is a change of its own, in a quiet window
# (once a stage is enough: the base's own fixes come only with a new digest). `docker pull
# ubuntu:22.04`, then `docker inspect --format '{{index .RepoDigests 0}}' ubuntu:22.04` prints
# `ubuntu@sha256:…`: what follows the `@` goes here. Try it first without touching the file:
# `docker build --build-arg UBUNTU_DIGEST=sha256:… --target windows -t kinetren-build:trial …`.
ARG UBUNTU_DIGEST=sha256:b000e69a50ff940390233025e7a337fb8469b509e2334fa4d018ac30f3e18cdb
# `UBUNTU_NOBLE_DIGEST` is the other base's (`base-noble`, the FFmpeg 9 test image's: found-defects 1187). An ARG
# is declared here, before the first FROM, or a FROM line cannot use it.
ARG UBUNTU_NOBLE_DIGEST=sha256:b70dd3c4c01054b2d52f59986b17a9b070612a0a8eee1bc8a8dde885bd120e18
FROM ubuntu:22.04@${UBUNTU_DIGEST} AS base
ARG RUST_TOOLCHAIN=1.97.1
ENV DEBIAN_FRONTEND=noninteractive
# binutils: the delivery checks (ldd, objdump -T) run inside this container,
# so the host needs nothing but Docker; shared-mime-info, xdg-utils: t935 builds a MIME
# database and asks it for the type of our `.ktren` (change i18n-gaps); libfile-mimeinfo-perl:
# the `mimetype` xdg-mime asks without a desktop (a Recommends of xdg-utils; t1060);
# libglib2.0-bin: `gio`, the oracle t935 asks as a file manager does (t1380)
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl ca-certificates build-essential pkg-config clang libclang-dev \
    libasound2-dev binutils shared-mime-info libglib2.0-bin xdg-utils libfile-mimeinfo-perl \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal \
    --default-toolchain "$RUST_TOOLCHAIN" --no-modify-path \
    && chmod -R a+w /usr/local/rustup /usr/local/cargo

FROM base AS windows-cross
# mingw-w64 links the exe and compiles the bundled SQLite; the PE delivery check
# uses x86_64-w64-mingw32-objdump.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
       gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 zip unzip p7zip-full gnupg \
    && rm -rf /var/lib/apt/lists/*
# the default toolchain is the pinned one installed by the base stage (an ARG
# does not cross stages, so it is not named again here)
RUN rustup target add x86_64-pc-windows-gnu \
    && chmod -R a+w /usr/local/rustup /usr/local/cargo
# nextest runs the cross-built tests under wine (`make windows-test`) and packs the archive
# the windows-latest CI job runs; the same version as the host's finish.sh
RUN curl -fsSL https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.146/cargo-nextest-0.9.146-x86_64-unknown-linux-gnu.tar.gz \
    | tar xzf - -C /usr/local/cargo/bin && cargo nextest --version
ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc \
    AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar

FROM windows-cross AS windows
# Wine 6.0 of jammy is too old for current std and nextest, so wine comes from WineHQ's
# repository for jammy.
RUN dpkg --add-architecture i386 \
    && mkdir -pm755 /etc/apt/keyrings \
    && curl -fsSL https://dl.winehq.org/wine-builds/winehq.key \
       | gpg --dearmor -o /etc/apt/keyrings/winehq-archive.key \
    && curl -fsSL -o /etc/apt/sources.list.d/winehq-jammy.sources \
       https://dl.winehq.org/wine-builds/ubuntu/dists/jammy/winehq-jammy.sources \
    && apt-get update && apt-get install -y --install-recommends winehq-stable \
    && rm -rf /var/lib/apt/lists/*
ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine \
    WINEDEBUG=-all

# The FFmpeg 9 TEST image stands on Ubuntu 24.04 (found-defects 1187, 2026-12-17): on its software Vulkan (lavapipe;
# today Mesa 25.2 on LLVM 20 — apt takes the day's pair, the job prints it in its first lines — the versions of the
# machine the stage's tests run on) no such fault was seen, where 22.04's (Mesa 23.2, LLVM 15) crashed test
# processes at their exit — one instruction of libLLVM-15 — with and without the LLVM gate and with and without
# the shadow device. Nothing built here is shipped: the release stages stay on `base`
# (22.04, glibc 2.35), whose lines are not touched — its layers are the release images' cache — so the toolchain's
# three steps stand twice. The base is taken by digest, as the other one (`ARG UBUNTU_NOBLE_DIGEST`, at the top
# of the file): `docker pull ubuntu:24.04`, then `docker inspect --format '{{index .RepoDigests 0}}' ubuntu:24.04`.
FROM ubuntu:24.04@${UBUNTU_NOBLE_DIGEST} AS base-noble
ARG RUST_TOOLCHAIN=1.97.1
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl ca-certificates build-essential pkg-config clang libclang-dev \
    libasound2-dev binutils shared-mime-info libglib2.0-bin xdg-utils libfile-mimeinfo-perl \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal \
    --default-toolchain "$RUST_TOOLCHAIN" --no-modify-path \
    && chmod -R a+w /usr/local/rustup /usr/local/cargo

FROM base-noble AS ffmpeg-test
# FFmpeg 9 on Linux, for TESTS only (change ffmpeg-9, design D5): shared FFmpeg 9.0.2 built
# from the official source tarball and registered with ldconfig, so `make ffmpeg-test`
# (scripts/ffmpeg-test.sh) and the `ffmpeg9` CI job find it the way a distribution's FFmpeg 9
# is found — by SONAME (libavcodec.so.63). The container has no other FFmpeg, and t865 fails
# unless 9 is what loaded. Nothing built here is shipped: release-build.sh never names this
# stage. The headers of vendor/ffmpeg-9 come from the same tarball — FFMPEG_VERSION/
# FFMPEG_SHA256 must equal the pin of scripts/vendor-ffmpeg-headers.sh (dist-check.py, t866).
# GPL + libx264: the export cascade's usual software encoder; zlib: the PNG decoder (every
# distribution build has it — the still fixtures need it); every other fixture decodes with
# native decoders. python3: kt-cli's repository guards run in the same nextest selection.
ARG FFMPEG_VERSION=9.0.2
ARG FFMPEG_SHA256=8c3850283eb25fa026482078a04051e0be17347b09ef81a0849bec15a96e002e
# mesa-vulkan-drivers, libvulkan1: a software Vulkan (lavapipe), so the export and probe paths the FFmpeg 9 tests run
# have the video device they need (invariant 7: an export with no device refuses); without it those tests failed here
# and passed in the stage (found-defects 850 b)
RUN apt-get update && apt-get install -y --no-install-recommends nasm libx264-dev zlib1g-dev xz-utils python3 \
    mesa-vulkan-drivers libvulkan1 \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL --retry 5 -o /tmp/ffmpeg.tar.xz \
       "https://ffmpeg.org/releases/ffmpeg-$FFMPEG_VERSION.tar.xz" \
    && echo "$FFMPEG_SHA256  /tmp/ffmpeg.tar.xz" | sha256sum -c \
    && mkdir /tmp/ffmpeg && tar xf /tmp/ffmpeg.tar.xz -C /tmp/ffmpeg --strip-components=1 \
    && cd /tmp/ffmpeg \
    && ./configure --prefix=/opt/ffmpeg --enable-shared --disable-static \
       --disable-programs --disable-doc --enable-gpl --enable-libx264 \
    && make -j"$(nproc)" && make install \
    && cd / && rm -rf /tmp/ffmpeg /tmp/ffmpeg.tar.xz \
    && echo /opt/ffmpeg/lib > /etc/ld.so.conf.d/ffmpeg9.conf && ldconfig \
    && ldconfig -p | grep -q 'libavcodec.so.63 ' \
    && ls /opt/ffmpeg/lib/libavcodec.so.63
# the same nextest as the `windows` stage and the host's finish.sh
RUN curl -fsSL https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.146/cargo-nextest-0.9.146-x86_64-unknown-linux-gnu.tar.gz \
    | tar xzf - -C /usr/local/cargo/bin && cargo nextest --version

FROM base AS linux
