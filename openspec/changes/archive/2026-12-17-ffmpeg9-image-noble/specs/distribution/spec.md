## MODIFIED Requirements

### Requirement: One build container, described by a committed file
The portable build SHALL be described by one committed Dockerfile
(`src/packaging/Dockerfile`) that pins an exact Rust toolchain version. The base of every
release image SHALL be Ubuntu 22.04 (glibc 2.35), and the Dockerfile SHALL hold one more
base, Ubuntu 24.04 by digest, for the test-only `ffmpeg-test` stage alone (found-defects 1187: the 22.04 image's software Vulkan — lavapipe on Mesa 23.2 / LLVM 15 — faulted in LLVM at a test process's exit; no such fault was seen on the 24.04 image, glibc 2.39). No
release image SHALL stand on the second base. Both bases SHALL be taken by digest, never by
the tag — each digest declared before the first `FROM`, or a `FROM` line cannot use it — and the toolchain pin SHALL be the same on both. The bases are guarded by t866 (`src/apps/kt-cli/tests/dist_guard.rs`), not by the guard's general list: the second base came with the FFmpeg 9 stage. `src/scripts/release-build.sh`,
`make` and the release workflow SHALL all build through this file. None of them may carry a second copy of the image recipe. The
delivery checks (no `libav*` in `ldd` of `kinetren`/`kt-cli`, the required `GLIBC_` at most
2.35) SHALL run inside the container, so the host needs only Docker, make, a POSIX shell and
git (git only for the version string; without it the version is `kt00.00.00-nogit`). The
host's `.cargo/config.toml` (mold) MUST NOT reach the container build. The produced tarball
SHALL be `src/target/dist-out/kinetren-<version>-linux-x86_64.tar.gz` with a `.sha256` next
to it, plus `LATEST` naming the version and the path.
Why: the image recipe used to live in a heredoc inside `release-build.sh`, and the checks
called `ldd`/`objdump` on the host. A newcomer without binutils, or a CI job that built the
image a second way, would get a different result from the one the owner checks. The bases are
taken by digest because the tag `22.04` moved upstream on 2026-12-16 and every stage built
again from the base (found-defects 853). The second base exists because the tests need a software Vulkan where no such fault was seen (found-defects 1187), and a release must not leave glibc 2.35 for that.

#### Scenario: The committed tree is consistent
- **WHEN** `src/scripts/dist-check.py --check` runs on the repository
- **THEN** exit 0: exactly one Dockerfile exists, both its bases taken by digest, each digest
  declared before the first FROM, both toolchain pins equal, the toolchain version in it the one CI installs, `release-build.sh`
  builds from that file and has no inline recipe, the Makefile
  has the targets `all build install run test clean help`, both workflows exist with the
  triggers and permissions required below, and the README's "Install" section shows
  `make` and `make install`
- **TEST** t834 (`src/apps/kt-cli/tests/dist_guard.rs`)

#### Scenario: The guard catches each class of drift
- **WHEN** it runs on a temporary copy where, one at a time, the Dockerfile's toolchain
  differs from CI's, `release-build.sh` has a heredoc `FROM`, a Makefile target is missing,
  the CI workflow uploads an artifact without `retention-days`, the release workflow
  triggers on something other than `v*` tags, the README's install section lost `make install`, the desktop
  entry starts `kt-app`, the tarball carries `kt-app`, a second Dockerfile appears, or the
  build container mounts `src/` alone (the GUI compiles in `docs/guide/*.md` from the repository
  root; with `src/` as `/work` every release build failed, 2026-10-31)
- **THEN** exit non-zero, and each violation is reported with its file
- **TEST** t835 (`src/apps/kt-cli/tests/dist_guard.rs`)

#### Scenario: The delivered binaries pass the delivery checks
- **WHEN** `release-build.sh` (or `make`) finishes
- **THEN** both binaries have no `libav*` in `ldd` and need at most `GLIBC_2.35`; otherwise
  the build fails and no tarball is left in `dist-out`
- **TEST** guard inside `src/scripts/release-build.sh` (invariant 10; media-index scenario
  "Release binary is not linked against libav*")

### Requirement: FFmpeg 9 on Linux is proven against a pinned source build
The Dockerfile SHALL have an `ffmpeg-test` stage, standing on the second base (`base-noble`,
Ubuntu 24.04 by digest) and never on `base`: its tests load the program's engines on a software Vulkan where no such fault was seen (found-defects 1187). It builds the SHARED libraries of FFmpeg
9.0.2 from the official source tarball `ffmpeg-9.0.2.tar.xz`, whose SHA-256 is committed next
to the recipe. The configuration is GPL with libx264, so the export cascade has its usual
software encoder, with zlib (the PNG decoder every distribution build has), and no programs or
docs are built. The libraries SHALL be registered with the container's dynamic linker, so the
program finds them by SONAME exactly as it finds a distribution's FFmpeg 9; the container holds
no other FFmpeg. The stage also carries nextest. `make ffmpeg-test`
(`src/scripts/ffmpeg-test.sh`) SHALL run the tests that load FFmpeg (the packages `kt-ffmpeg`,
`kt-media`, `kt-engine`, `kt-cli`) in that stage with `KT_EXPECT_FFMPEG_MAJOR=9`. The fixtures
are generated on the host, as for the Windows tests.
The CI workflow SHALL have a Linux job that does the same on every push and pull request,
under the CI rules: read-only permissions, no lasting uploads, and only a failure log with
`retention-days` of 3 or fewer. When `KT_EXPECT_FFMPEG_MAJOR` is set, a test MUST fail unless
the loaded FFmpeg is that major. The libraries of this stage MUST NOT enter a tarball, a zip
or a release. The headers vendored for FFmpeg 9 MUST come from the same pinned tarball.
Why: the owner chose to prove FFmpeg 9 on Linux with a build from the official source in
Docker (2026-10-26). The runner and the owner's machine have only FFmpeg 6.1, and prebuilt
Linux shared builds are git snapshots whose links get pruned, so they cannot be pinned by
hash. Without the expected-major check, a run with a broken folder would quietly load another
FFmpeg (or skip the FFmpeg tests) and still pass as an FFmpeg 9 proof. Building it ourselves
for tests does not break "no FFmpeg build of our own": nothing built here reaches a user. And
on the 22.04 base's software Vulkan (Mesa 23.2 / LLVM 15) test processes faulted in LLVM at
their exit — with the LLVM gate and without it, with the shadow device and without it
(found-defects 1187, 2026-12-17) — so the stage left that stack for the host's versions, where
the same tests are green for months; nothing built here reaches a user, so the release images
keep the base of glibc 2.35. What the CI's job no longer witnesses — the program's engines on
the 22.04 stack — is found-defects 1187's to name.

#### Scenario: The FFmpeg 9 run proves its major
- **WHEN** the tests run in the `ffmpeg-test` stage with `KT_EXPECT_FFMPEG_MAJOR=9`; then with the variable set to 9 and FFmpeg unreachable (`KINETREN_FFMPEG_SYSTEM=0`, no folder); then with the variable unset
- **THEN** the first run loads FFmpeg 9 (avcodec 63.x) by SONAME and the FFmpeg tests pass on it (t10, t21, t37, t112, t33, t796, t849); the second fails, naming the expected major and the search report; the third skips the check with a printed reason
- **TEST** t865 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`); the run itself is `make ffmpeg-test` and the CI job

#### Scenario: The FFmpeg 9 parts of the tree are consistent
- **WHEN** `src/scripts/dist-check.py --check` runs on the repository; then on temporary copies where, one at a time, a base is taken by the tag and not by the digest (either base: `base-by-digest`, `noble-base-by-digest`), the noble digest's ARG stands after the first FROM (`noble-arg-after-first-from`), a base's digest is not 64 hex digits (`noble-digest-not-a-hash`), the two bases' toolchain pins differ (`toolchain-differs-between-bases`), the Dockerfile lacks the `ffmpeg-test` stage or its SHA-256 check of the tarball, the vendoring script pins another version or hash than the Dockerfile, the Makefile lacks `ffmpeg-test`, the CI workflow lacks the FFmpeg 9 job or the job does not set `KT_EXPECT_FFMPEG_MAJOR`, or `release-build.sh` copies anything from the `ffmpeg-test` stage
- **THEN** the repository passes; each copy fails and the violation is reported with its file
- **TEST** t866 (`src/apps/kt-cli/tests/dist_guard.rs`)
