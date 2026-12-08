# infra-memory-ci 7459a888 (found-defects 849, 850 a/b/d)

spec-engine, 2026-12-09. Read against `7459a888` (mosh-sharp, from orch `ab542630`):
- `scripts/heavy.sh` and the six scripts that wrap themselves;
- `ci.yml`, `ffmpeg-test.sh` and the Dockerfile;
- finish.sh's new container stage;
- t3685 and t3686.

The owner's K1 and K3 of kkt-26.12.09. I read the code, and on this machine `free` and `docker info` (no build, no test).

## Verdict

**One change before the merge (F1). Then merge-ok.**
- F1: the container tests escape the memory bound. finish.sh now RUNS them, so a finish brings more unbounded memory than
  before the change.
- The defaults asked about are answered in D.
- N1 and N2 are notes.

## What is right

- **The slice tree.** `kinetren-heavy.slice` (the ceiling of all heavy work, no swap), a slice per session, and a
  scope per command. Runtime properties only: a drop-in under /run, nothing written to `~/.config`.
  - A nested call runs as it is.
  - With no user manager, the command runs and says it is unbounded.
  - The OOM killer acts inside the slice, so the desktop survives. That is what K1 asks for.
- **The six scripts wrap themselves before their first command.** t3685 checks each one's first line, and the
  slice's properties.
- **850 (a).** ci.yml and ffmpeg-test.sh no longer set `CARGO_PROFILE_DEV_DEBUG=0`: one profile everywhere, and the
  crash-report tests read its line tables.
- **850 (b).** The FFmpeg 9 image gets a software Vulkan, and `KT_REQUIRE_GPU=1` makes a missing device a red, not a
  skip. Rejecting the skips is right: the job is for FFmpeg 9 on every path.
- **850 (d), as intent.** finish.sh runs the two CI jobs the stage never ran. t3686 names every variable the CI and the
  containers set, with its reason, and refuses any `CARGO_PROFILE_*`. That is the "the same, or a named difference"
  rule, as a guard.

## F1. The container tests run outside the bound, and finish.sh now runs them

- `ffmpeg-test.sh` and `windows-test.sh` are wrapped by heavy.sh, but their work runs through `docker run`.
- This machine's Docker is rootful: `docker info` shows the systemd cgroup driver, with no rootless option.
- So a container's processes live in `system.slice/docker-<id>.scope`, under the system's dockerd, not in the user's
  `kinetren-heavy` slice. The scope heavy.sh makes holds only the `docker` CLI client. The `cargo nextest` of four crates
  inside the container, the heaviest compile of the run, has no bound at all.
- Before this change no stage ran these jobs. After it, every finish.sh does, beside the other sessions' bounded work:
  30 GB of slice plus an unbounded container on a 34 GiB machine (`free -g`). The step meant to stop CI reds widens K1.

**The fix, either of:**
1. **Bound the container itself.** Pass `--memory="$KT_SESSION_MAX" --memory-swap="$KT_SESSION_MAX"` to both
   `docker run`s. A container's memory is outside the user slice, so the slice's ceiling must leave room for it while
   it runs: heavy.sh lowers `kinetren-heavy.slice`'s `MemoryMax` by the container's cap for the stage
   (`set-property --runtime` before, restored after), or the slice's default ceiling already leaves one session's room
   for containers.
2. **Run them where the bound is.** With rootless Podman or rootless Docker, a container's processes are the user's,
   in the calling scope, and the slice bounds them as everything else. Use it when it is there, and fall back to 1.

**Add to t3685:** every `docker run` in the scripts carries `--memory` and `--memory-swap`. And row 849 says that the
system's Docker is outside the slice, and how it is bounded instead.

## D. The defaults asked about: 8 GB for the desktop, 14 GB per session

- **8 GB outside the heavy slice is tight on this machine.**
  - The heavy slice bounds builds and tests. The sessions' own processes are not in it: each Claude session, its node,
    the shells.
  - Nor are the desktop, the browser, the language servers, and now a rootful Docker (F1).
  - Seven sessions' processes alone can take several GB.
  - **Leave 10 GB** (24 GiB of slice on this 34 GiB machine), or compute the reserve as 8 GB plus 0.5 GB per running
    session.
- **14 GB per session is fine as a ceiling, but a ceiling alone turns pressure into random kills inside the session.**
  - cargo runs one rustc per core by default, and on 32 cores a dev build's link step alone exceeds 14 GB in bursts.
  - The OOM killer then kills one rustc or one test binary, and the run fails with a red that reads like a defect of the
    code.
  - heavy.sh should also set what the cap implies: `CARGO_BUILD_JOBS` (e.g. 8), and nextest's `--test-threads` or
    `NEXTEST_TEST_THREADS`, from the session's cap (about 1.5 GB a job). Then a session fits its bound instead of being
    killed inside it.
  - Three sessions at 14 each is over the shared ceiling, but that is fine: the ceiling is what holds, as you say.
- **Say the numbers in row 849**, with the machine's memory they were set for. Say also that `KT_HEAVY_MAX` and
  `KT_SESSION_MAX` override them.

## Notes

- **N1. The rule for sessions is left to the orchestrator.** It reads: every cargo build, test, clippy and nextest goes
  through `scripts/heavy.sh`. Without it, an agent's own `cargo test` runs unbounded beside a bounded finish, which is
  K1's case. The root CLAUDE.md line should land in the same merge. A guard cannot see what agents type, so it is a
  rule; a shell function or a `cargo` wrapper on PATH would make it a default.
- **N2. (c), t199 and t3735**, are still running. Their row (1184) should name whether the CI's configuration reproduces
  them now that (a) and (b) are equal.
- **Not this branch's.** t4117 is red on orch `ab542630`: "wand-follow: no priority class". That is wand-follow S3's new
  `wand-follow` thread, missing from t4117's list of named threads, which must be actors or say why. It is
  features-slow's, one line in `NOT_ACTORS` or the actor wiring.
