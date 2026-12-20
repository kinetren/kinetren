# Proposal: windows-check-refuse-warnings

> fx-graph, 2026-12-20. The propose only, written while the finish run of stage 29 holds the machine: no cargo, no
> container (the orchestrator's order of 12:40). A change of the build's doors: `src/scripts/windows-test.sh`,
> `src/scripts/finish.sh`, the repository guard and its tests, words in three documents. No product code, no line
> in What's new. Found-defects 1253's class; the orchestrator's decision of 09:50 and 11:30
> (`docs/build-queue.md`). The numbers are not taken before the apply: tests t4653–t4655, row 1208.

## Why

`scripts/windows-test.sh --check` — the only compile of `cfg(windows)` code on this machine — said 18 warnings of
kt-app on 2026-12-20 and nothing counted them (found-defects 1253): the product build's 11 and the test build's 7,
dead code standing where only a build nobody reads compiles it. The warnings were taken out (features-slow's
`win-check-warnings`, orch `a7e3e48f`): each item took the `cfg` of the code that alone uses it. The mechanism
stays: the check's exit code does not depend on its warnings, so the next one of weight stands in the list and is
read as one of them. A list of warnings that no guard counts is not a check. The orchestrator's decision: the
Windows type-check takes `-D warnings` after stage 29, so that the list becomes a check.

The class was walked through every door where rustc compiles (design.md, "The class"). The three full builds for
Windows — the run under wine, `--sh` when its command compiles, the CI's `windows-build` — cannot take the token
now: each prints a rustc warning in every unit it links, `linker stderr: corrupt .drectve at end of def file`
(rustc's `linker_messages`, warn by default; mingw's linker's own words): 136 in the wine job of stage 28's third
run, 206 in the CI job's first. With `-D warnings` every unit of those builds would fail. The type-check links
nothing and never sees it. So the token goes into the type-check alone, and the linker's list is a row of its own
(1208): the cause is to be found, and after its cure the same token goes into the three builds. The Linux doors —
clippy in the CI and in a session, `cargo check` and the test builds — have the same shape and are not here.

## What Changes

- `scripts/windows-test.sh --check`: its container passes `RUSTFLAGS=-Dwarnings` where it passed an empty
  `RUSTFLAGS` — the variable that keeps the host's mold setting out of the container now carries one flag. The
  command exits with cargo's code on the first crate that has a rustc warning for the Windows target, each warning
  printed as an error with its file and line; a clean tree exits 0 as before. The arguments a caller adds after
  `--check` narrow what is checked and turn nothing off; the script gives no key to allow warnings. The run under
  wine and `--sh` are not touched (the Why).
- `finish.sh`: a stage of its own, "Windows type-check" (`scripts/windows-test.sh --check`), right after the build
  of what the user runs, with a line of its own in `target/finish-status` — `win-check`, ok, red or not-run with
  its reason — and a WARNING at the end that names it. The master merge reads it with the other lines
  (docs/orchestrator.md).
- Guards, so it cannot come back quietly: `dist-check.py` reads the `--check` container's own lines (comments
  dropped) and is red when the token is out; t4653 gives the script's own value to the host's rustc on a file with
  a warning line and on a clean one — red on the old script, green on the new, with no Windows; t4654 is the drift
  cases of the guard; t4655 runs finish.sh's status block as the script writes it and reads `win-check` in each of
  its states; t3686's table names both values of `RUSTFLAGS` with their reasons.
- Words: found-defects 1253's class closed for the type-check by this change; row 1208 — the linker's warning in
  every linked unit of the Windows builds (found by the walk); `CLAUDE.md` and `docs/orchestrator.md` where the
  Windows check is described.

## Capabilities

### Modified Capabilities

- `distribution`: two requirements are added — "The Windows type-check refuses a rustc warning" (the `--check`
  container of `scripts/windows-test.sh`; the guards that keep it) and "finish.sh names the Windows type-check
  among its jobs" (the stage, its line in `target/finish-status`, its three states). The Windows type-check had no
  requirement of its own: it came with the move to ZCode (`a7be1946`) as a script's key and a line in `CLAUDE.md`.

## Impact

- Files: `src/scripts/windows-test.sh`, `src/scripts/finish.sh`, `src/scripts/dist-check.py`,
  `src/apps/kt-cli/tests/dist_guard.rs` (t3686's table; t4653, t4654, t4655), `docs/found-defects.md` (row 1253's
  last cell; row 1208), `CLAUDE.md`, `docs/orchestrator.md`; at the archive `openspec/specs/distribution/spec.md`
  and its `design.md`. The workflow is not touched.
- What turns red at once: nothing in the type-check — it says 0 warnings on orch after `a7e3e48f`
  (`fs-w24-d1.log`). Said as a reading, not as a run: the apply's first run says it (design.md, D6). clippy is not
  rustc: this change gives clippy no flag and touches none of its warnings.
- Price: finish.sh is longer by the stage's seconds — about two minutes the first time in a tree (the whole graph's
  metadata for Windows, about 1 GB of disk, and once more when the token lands: cargo keeps each unit's rustflags
  in its fingerprint), then 4–24 s of cargo by three logs and the container's start around them (my whole run:
  16 s wall). The CI costs nothing more: it is not touched.
- The owner's word is not asked: nothing of his that he set changes, and the decision is the orchestrator's
  (`docs/build-queue.md`, 09:50 and 11:30). `docs/user-feedback.md` gets no entry: he said nothing of compiler
  warnings. Not here: the three full builds and the release builds (row 1208), the Linux doors, the Flatpak build,
  `cargo doc` (no door builds it).
