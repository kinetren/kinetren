# Review: the base image by digest — b588031ccab971f7714b9c39a332bd0da5055c4b (the orchestrator's tooling, on orch)

Reviewer: spec. Scope: `git show b588031c` — one file, `src/packaging/Dockerfile`, +8/−1. Read only; nothing of
the product built or run. For (1) and (3) two read-only queries to Docker Hub's registry; for (2) the repository's
own static guard, `src/scripts/dist-check.py --check`, on an export of the commit: exit 0. The build with every step
CACHED is the orchestrator's.

**Verdict: merge-ok b588031ccab971f7714b9c39a332bd0da5055c4b.** No blocker; four advisories.

## What holds

- **The form.** `ARG UBUNTU_DIGEST` before the first `FROM` is a global arg, and this `FROM` is its only use
  (`Dockerfile:25-26`). A name with a tag and a digest builds by the digest.
- **The digest is what the comment says.** The registry answers `application/vnd.oci.image.index.v1+json` for
  `sha256:b000e69a…`: twelve manifests — linux/amd64 `sha256:b682e31…`, linux/arm64/v8 `sha256:2926e8e…`, arm/v7,
  ppc64le, riscv64, s390x, and six attestations. The tag `22.04` answers another index today, `sha256:f8094bc5…`
  (amd64 `sha256:9040fa52…`, arm64 `sha256:47728673…`): the move the commit met, confirmed.
- **Why a moved tag rebuilt everything.** No script passes `--pull` (`release-build.sh:73`, `windows-test.sh:44`,
  `ffmpeg-test.sh:28`, `wine-shot.sh:40`; `ci.yml:216`, `:298`), so the tag was resolved against the registry at the
  build, and the first layer's key changed with its answer. With a digest the key is the content.
- **The class.** `ubuntu:22.04` is named in this file alone: the scripts, the workflows, the Makefile and the guides
  walked by grep.

## (1) The CI's jobs

Right for all of them:

- `ffmpeg9` and `windows-build` (ubuntu-24.04): the image tar is keyed by the file's hash. It misses once, and the
  build pulls by digest.
- The release workflow builds through `release-build.sh` on every tag: the release is built where the tests were —
  the pin's gain, not only its price.
- aarch64: no such job in `ci.yml` yet. `arm-build` (design; tasks open) plans "an aarch64 stage in
  `packaging/Dockerfile` (Ubuntu 22.04 arm64 base)" on `ubuntu-24.04-arm`. The pinned index serves linux/arm64/v8:
  the same line needs nothing there.
- The price is one: the base no longer updates itself. It is a build and test container, its layers are not shipped,
  and the `apt-get install` lines still take the archive of the day a stage is built (A1 says when to take a newer
  one).

## (2) The guards

None reads the base's `FROM` line. `dist-check.py` matches `^ARG RUST_TOOLCHAIN=x.y.z` (`:128`), the stages
`base AS windows-cross`, `windows-cross AS windows`, the last `base AS linux` (`:307-313`), and the
`^FROM base AS ffmpeg-test` stage (`:389`); the first `FROM` is matched by none. On an export of the commit: exit 0.
The tests that read the tree through it are t834 (`src/apps/kt-cli/tests/dist_guard.rs:29`), t835 (`:122`), t866
(`:284`) and t1421 (`:1094`); there is no t977 in the tree. `release-build.sh:73` builds through
`-f packaging/Dockerfile` and reads nothing from the file.

## (3) The way a newer base is taken

Right in substance: the recipe prints the tag's digest, the change is one of its own, and the window is quiet. Three
things are missing from it (A1).

## Advisories

- A1. `src/packaging/Dockerfile:23-24`. (a) The inspect prints `ubuntu@sha256:…`: what follows `@` goes here. (b) A
  trial first: `--build-arg UBUNTU_DIGEST=<the new digest>` under another tag builds every stage from the new base
  and leaves the file alone. (c) When: say it — the base's own fixes come only with a new digest; once a stage, before
  any run, is one rule. And "the CI's caches, keyed by this file, go with it": a key names the file, not the base; what
  followed the tag was the content a restored cache had been built on.
- A2. `src/scripts/dist-check.py:126-131` — the pin has no guard. `RUST_TOOLCHAIN` and the FFmpeg tarball have theirs;
  one more regex (the first `FROM` carries `@${UBUNTU_DIGEST}`, and `ARG UBUNTU_DIGEST=sha256:` with 64 hex), a case
  in t835 and a line in `distribution`'s requirement. One edit otherwise puts the hour back.
- A3. The executors' branches carry the old line until they merge orch: a container run in such a worktree
  (`windows-test.sh`, `ffmpeg-test.sh`) still resolves the tag and pays the rebuild. A line in the next briefs: merge
  orch before a container run, or run it from the orch tree.
- A4. A row for the record: the move of 2026-12-16, its cost (87 packages in 110 s before the stop; an hour or more
  a job), the two digests and the fix. The comment holds the why; the row holds the date and the numbers.

## Not verified

- The build with every step CACHED: the orchestrator's.
- The four CI caches: their one miss and the rebuild on the runners.
- That Docker Hub keeps the pinned index pullable. If it ever goes, every build fails loudly, and A1's way takes the
  new one.
