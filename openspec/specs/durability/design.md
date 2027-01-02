# Keeping the work safe — the reasons

## Read first: passages later changes superseded (spec-health audit, 2026-11-20)

The sections below keep the reasons as they were written. These passages describe a state the code
no longer has; the spec's requirements and the code are what hold now.

- **A second copy's recovery** is `<name>.recovery.kt.<pid>.kt`, not `.otio`.
- **The journal keeps a fan of four previous runs**, not one `.log.1`.
- **`WAIT_BG`** is gone: tests wait with `kt_time::test_deadline()` (t1671).
- **A software-rendered kt-app** counts as a load of about seven (live-check), not nine; Windows
  directory sync is write-through (spec), not deferred.
- **Opening a project builds nothing on the UI thread** (scheduler-followups); "opening still builds
  on the UI thread" is history.

## What hurt and for whom

Feature reconnaissance found 47 of the editor's own defects, and most of them were about LOSING WORK, not about missing features: autosave wrote OVER the user's file (exactly one state existed on disk, so there was nowhere to roll back to); `write + rename` without a single `fsync` anywhere in the tree (after a power cut the project file in place could be left zero bytes long); a refusal by the revision guard looked like success (the unsaved-changes asterisk went out, and there was no file with the edits); two copies of the program silently overwrote each other; a panic left neither a report nor a record; recovery was offered only "if the project was not found"; and "New"/"Open"/the window close button asked nothing.
Separately, events born from an edit went into the file without an envelope (name, markers, material timecode), and in a foreign editor the two halves of one cut stood in different coordinate systems.

Asked direct questions, the owner answered with decisions: autosave no longer writes to the user's file; only an explicit save changes the project; on startup unsaved work is offered for recovery; the lock is placed on the project file, not on the program. And three times he repeated "you did not verify it" — the harness and the model prove nothing; a live scenario and the rebuilt binary it runs prove it.

## Decisions and why

- **One home for atomic writing in kt-otio.** The GUI and kt-cli write a project with one code path: "write and flush tmp → rename → flush the directory". The order is everything the function exists for; it is verified by injecting faults into the file system, because kernel fault injection depends on the machine (ext4 hides the difference via `auto_da_alloc`), and the test must turn red when the lines are swapped.
- **A failure to sync the directory is degradation, not an error.** exFAT, network shares, non-unix systems; the caller gets `dir_synced == false` and warns once per session.
- **The outcome of a write is a type with two branches.** The three callers have three different reactions to `SkippedNewerOnDisk`, and forgetting one is impossible by construction.
- **There are two revision guards.** The project and the recovery are different targets with different bars; a single mutex for both made the next Ctrl+S "stale".
- **Recovery sits next to the project, with the suffix appended to the FULL name.** The same logic as for tmp: `with_extension` collides `film.otio` and `film.mp4.otio`.
- **The lock is `flock` on a named file in the data directory.** Against three alternatives at once: a global lock breaks live scenarios and "a second window on another piece"; a lock on the project's inode falls off after the first atomic `rename`; a file with a pid and `O_EXCL` is not released by the kernel after `SIGKILL` and leaves a permanent lock. The lock file is not deleted in `Drop` (a third process would slip in between `unlink` and someone else's `open`).
- **A second copy is not forbidden; it degrades honestly.** Its own tmp with a pid, its own recovery, a warning with the number of the other process, one question at the first Ctrl+S.
- **Recovery candidates are chosen by mtime, strictly newer than the project.** Otherwise after every Ctrl+S the program would offer to recover what is already in the file. Unnamed work has nothing to compare against, so it is always offered. Recovery puts the work into the editor and does not consume the source: the rule "is repeatable".
- **The unsaved-work guard has three answers.** "Do not save" and "Cancel" are different things; a `bool` lost the edit on the "Cancel" button. "Save and continue" does not continue when the write fails — otherwise the guard would itself cause the loss it was set up to prevent. This is a deliberate reversal of the earlier verdict "we don't ask": that verdict was valid only while autosave wrote over the file.
- **`Drop` is the last line; the hook is diagnostics only.** `Drop` catches re-creation of the application in place and unwinding from a panic (`panic = "unwind"` is kept deliberately); the hook writes a report and does not touch the model (invariants 2 and 6). The `dist` profile keeps `debug = 1` with `strip = "debuginfo"`: a report made of bare addresses is theatre; the cost was measured (+0.77 MiB in the tarball).
- **The journal is for what nobody can be shown.** A window's `on_exit` has no UI; stderr with `Terminal=false` goes nowhere; the journal does not duplicate the notification bell.
- **Event numbers are a session mark, not "max + 1".** Undoing a birth does not roll back the mark: the number had already lived, and an envelope may have been written under it. The format is not touched — the class lives inside the session.
- **The model reports kinship.** `apply_batch` returns pairs "child ← parent"; for derived events without an explicit parent there is a note command `NoteBirth` in the same package, so that kinship survives undo together with the edit. A guess from outside after renumbering is impossible.
- **References to material are a property of the media.** `available_range` describes the file, not the event; the media level is the fallback path for born events, and it does not overwrite the clip's own envelope.
- **The workspace layout is in `user_store`; in `.otio` it is passthrough.** Byte stability is intact, old builds read the same data, and migration is simple: an empty store yields to the file, without a single line of code.
- **`finish.sh` and the live scenarios are part of the contract.** The script rebuilds what the owner runs, prints the version, runs `live-check.sh`, and takes the stage verdicts from cargo. There is a live scenario for each point of the complaint, asserting a consequence from the point of a person's action.

## Rejected and why

- **A single running instance of the program** — breaks live scenarios (kt-app under Xvfb in parallel) and the legitimate "opened a second time to look at another piece".
- **A lock file with a pid and `O_EXCL` instead of `flock`** — the kernel does not release it; after the first `terminate()` from the scaffold it leaves a permanent lock (this class already cost a round).
- **A lock on the project file itself** — an atomic `rename` swaps the inode, so the protection would vanish after the first Ctrl+S.
- **Kernel fault injection to check the sync order** — the result depends on the machine's configuration, not on the code.
- **Refusing a write when the directory sync fails** — refusing to save where saving works (exFAT, shares).
- **One mutex guard for the project and for recovery** — background writing raised the bar and cancelled an explicit Ctrl+S.
- **Two answers in the unsaved-work dialog** — "Cancel" became "Do not save".
- **Clearing `Retained` when a clip is deleted** (instead of non-repeating numbers) — deletion is rolled back by undo, a cleared envelope is not.
- **Moving `ClipExtra` into the model** — kt-model keeps the rule "not raw JSON", and `ClipEvent` is cloned on hot paths.
- **Distributing markers at a cut** — a cancelled cut would return the parent without the markers that went to the children; the writer distributes them.
- **Versions inside `metadata.kt`** — the end of byte stability of the round trip and a format version bump; a ring of named versions is a separate feature (`docs/features/project/history/versions-and-snapshots.md`).
- **Faking the autosave timer from inside for a live scenario** — the program checked would not be the one the user runs; instead, `KT_AUTOSAVE_SECS`.
- **"Fixing" `Clip.enabled` along the way** — it is not broken: another's disabled clip already goes through verbatim; a "class of problems" ≠ "squeeze everything indiscriminately".
- **The "normalize to −23" button and automatic linking of synchronized pairs** — decisions for a person, not for the program (a neighbouring wave of the same round).

## Non-obvious details

- The order of syncs and the tmp name live in `write_atomic_with` / `atomic_tmp_path` (`src/libs/kt-otio/src/io.rs`); the `AtomicFs` trait exists only for injection into t351/t353 (`src/libs/kt-otio/tests/io.rs`), and the expectations substitute the pid rather than hardcode it. The GUI wrapper `write_project_atomic` in `src/apps/kt-app/src/app.rs` is thin; there is no second writer in the tree.
- `write_project_guarded` (`src/apps/kt-app/src/app.rs`) takes the mutex via `unwrap_or_else(|e| e.into_inner())`: under the lock lies a single number, which stays intact after someone else's panic, while an `unwrap` in `Drop` during unwinding would mean `abort`.
- `KtApp::save` (`src/apps/kt-app/src/app.rs`) removes ONLY the file from `recovery_written`; the former unconditional `remove(autosave_path())` killed the unsaved work of a second copy.
- The `autosave_due` gate (`src/apps/kt-app/src/app.rs`): not during a drag and not during playback, but after two intervals it writes anyway — losing edits is worse than a single flicker. It starts only from `dirty_content`; a project "as on disk" without a viewport (`set_ui_state(None)`) does not count as a reason (t360).
- `dirty_content` is raised only by the `apply*`/`undo`/`redo` wrappers (`src/apps/kt-app/src/app.rs`); a direct `self.model.apply*` bypassing them does not move `model_rev`, and autosave then considers the edit saved (t200). Live paths send the command only when the value has really changed.
- `on_exit` (`src/apps/kt-app/src/app.rs`) first waits for the background write (up to 5 s), then writes recovery rather than the project; a clean exit calls `drop_own_recovery`. In the harness the `Drop` boundary is disabled by the field `recovery_on_drop` — otherwise a hundred and fifty test applications would scatter files into the shared data directory; t372 enables it explicitly.
- `recovery_target` (`src/apps/kt-app/src/app.rs`) for a second copy (`lock_holder.is_some()`) mixes in the pid and keeps the `.otio` extension — otherwise the candidate would not be found by the scan at startup.
- `recovery_candidates_at` (`src/apps/kt-app/src/app.rs`) compares mtimes STRICTLY; filesystem mtime granularity can be one second, so t367 moves the project 600 s back, and the time-based selection leaves t365.
- The lock: `lock_file_for` (`src/apps/kt-app/src/project_lock.rs`) hashes the absolute path (`/w/./film.otio` == `/w/film.otio`); `flock` is recursive per descriptor — the second copy in the test takes a NEW descriptor. `Unavailable` (no data directory) — we work as the owner, but without a guarantee.
- kt-cli `write_project` (`src/apps/kt-cli/src/main.rs`) — a preflight by the lock with a pid, refusal without `--force`, and the same `write_atomic`; kt-cli has neither an asterisk nor a dialog, so there is nothing to prevent silent overwriting.
- The journal (`src/apps/kt-app/src/journal.rs`): rotation in one step into `.log.1`, without a fan of numbers; the "black box" is kept in a global slot SEPARATE from the application, and the report `kt-app-crash.txt` moves to `.seen` via `rename` — so a crash message is one, and the last report is always in place. Tests t374/t375 work on explicit paths and an explicit dump: the data directory and the slot are one per process, while the tests run in parallel.
- `FlightRecorder` (`src/libs/kt-engine/src/flight.rs`) reads the ring via `into_inner` of a poisoned mutex — the hook is called exactly when someone is already panicking, possibly under this lock (t373).
- `next_clip_id`/`bump_clip_hw` (`src/apps/kt-app/src/app.rs`) — the single home of number arithmetic; t379 (`src/apps/kt-app/src/layout_tests.rs`) scans the UI files for "`c.id.0` + `max()`" by the idiom of t273 and fails on any copy of its own.
- `inherit_extras` (`src/apps/kt-app/src/app.rs`) does not touch a child that already has its own envelope, and takes pairs from `Births` (`src/libs/kt-model`); `KtApp::apply` goes through `apply_batch`, so the kinship path is one and a single cut is not an exception.
- Markers in a child's envelope — ALL of them; the distribution across the material window is done in the writer (`src/libs/kt-otio/src/lib.rs`, `save_project`); foreign markers of an unknown schema pass through as they are — their range cannot be read.
- `Retained.media: HashMap<MediaId, MediaRefs>` (`src/libs/kt-otio`) — the fallback path of references for born events; t378 guards that it does not overwrite the clip's `media_references`/`active_media_reference_key`.
- `user_store::{load_workspace_at, save_workspace_at}` (`src/apps/kt-app/src/user_store.rs`): a store of a future version is read, `is_readonly()`, and is not overwritten; the program holds the store it READ, and the store itself refuses to write. In `.otio`, `ui_passthrough` (`src/apps/kt-app/src/app.rs`) writes exactly what was read.
- `#[cfg(test)]` in the middle of `src/apps/kt-app/src/app.rs` cuts off the directory scanners (`font_tests::sources()` reads the file up to the first such line) — keep the test wrappers at the very end of the file (a trap found at t125 in this wave).
- The wait deadlines for background writes in tests are 60 s, not 5 (`WAIT_BG`, `src/apps/kt-app/src/layout_tests.rs`): under a full parallel run the autosave thread honestly waits in the queue longer, and tests were failing from machine load.
- The live scenarios `src/scripts/live/recover.py` and `unsaved.py` read the clips of the LIVE model and the button rectangles of modal dialogs from the geometry dump (they are absent from the accessibility tree); `unsaved.py` sets `KT_AUTOSAVE_SECS=600` so that the guard is checked, not the background write; `src/scripts/live-check.sh` gives the run its own `XDG_DATA_HOME` — the journal, locks and unnamed recovery do not reach the home directory. Before analysing a "regression": `pkill -f target/debug/kinetren` (until 2026-10-22 the binary was called kt-app), because hung copies hold ALSA.
- `src/scripts/finish.sh`: the stage output goes to a file, and the verdict is the cargo return code (`if cargo test | tail` was always green — the pipeline status is given by `tail`); there are three flags, each naming its own stage; a red run prints the names of the failed tests and `target/finish-*-fail.log`. Edits to the tree during a run show as red under someone else's name. `SIGBUS` without a single line of test on the first `cargo test -p kt-app` after relinking means the binary was swapped under a mapped image (the working tree is on `/media`); restart it.
- `KtApp::save` for eframe storage (`src/apps/kt-app/src/app.rs`) stays cheap (storage lines): a synchronous project write from there every 30 s dropped the FPS to zero.
## R.68: the cost of verification is named, parallelism is allowed with a mechanism

- **Numbers first.** The owner's claim ("the tests in finish.sh… take a very long time") was examined by measurement, not guesswork: a verification cycle takes 1368 s (22.8 min) on 32 cores, of which live scenarios take 982 s (72 %), the workshop run 357 s (26 %), the build 28 s, and SIMD 1 s. Until then no stage named its own cost, so there was nothing to say about WHAT to speed up.
- **Only the wrapper prints the stage header** (`stage`/`stage_log` in `src/scripts/finish.sh`); it also measures and writes `target/finish-times.txt`. Otherwise a stage could be quietly taken out of the budget by printing its header past the measurement — the same class as "red under someone else's name" (R.55) and "the verdict at `tail`" (R.58). The guard is `finish-budget.py --check-script`, test t800.
- **The budget prints, it does not cut.** 300 s is the owner's bar; an overrun is marked together with the most expensive stage, but the run is NOT made red by it: the rule "tests from the specs are not weakened" outweighs the budget, otherwise the bar would start dropping checks.
- **The workshop run is a script stage**; a separate stage for the kt-gpu crate was removed as a duplicate of this run (ten seconds for what the workshop has already run). The SIMD stages remain: they have their own environment (`KT_REQUIRE_SIMD=1`, `KT_SIMD=0`) and cost a couple of seconds for all four.
- **Parallelism was allowed by the owner together with the mechanism** that closes the reason for the ban in R.59 §468: a worker has its own screen, its own storage and its OWN bench directory, and a red scenario is rerun ALONE — the verdict counts only the second failure, and the rerun is printed (a silent rerun would turn flakiness into invisibility). Tests t801, t802.
- **A shared bench directory cost a whole run.** The first version of the worker put the command channel and the geometry dump into a shared `target/live-out/bench`, and the workers opened each other's projects: 42 of 50 scenarios turned red, and it looked like "parallelism breaks everything". Isolation must cover EVERY shared file, not only the screen and the storage.
- **The load of one kt-app in software rendering is about nine** (measured in R.68, `uptime` with one worker), so the number of workers is computed from the cores with this divisor and a ceiling; `KT_LIVE_WORKERS=1` returns the former single run.
- **The 300 s bar is not reached, and this is a NUMBER, not an excuse.** The total of the cycle at the end of R.68 is **643 s** (1368 s at the start of the round): live scenarios 424 s (66 %), workshop run 215 s (33 %), build and SIMD 2 s each. Two floors are visible right in the table. The first is the workshop run: 215 s with nextest on 32 cores, and stage 5 does not reduce it, but slightly increases it (the checks that moved over live in it). The second is the fixed cost of a live scenario: starting the project in the bench, waiting for the view, screenshots — about 10 s even for a scenario without a single gesture (`ruler`: 11.7 s with zero gestures), i.e. 45 scenarios cost ≈ 450 s sequentially and ≈ 115 s on four workers before the first click. 215 + 115 = 330 s is the arithmetic floor under the CURRENT mechanics. The revision of the set (stage 5) does not move it by construction: it changes WHAT is checked, not how much one gesture costs.
- **Stage 5 is about the quality of the set, not about minutes.** Moving six scenarios over removed 175 s of sequential live time, and closing the gaps added ≈ 140 s of new live checks (23 places a person never reached with the mouse even once): 1677 → 1582 s sequentially, 423 → 424 s by the clock. This is an honest trade-off, and it is recorded here so that the next round does not look for speed-up where there is none: what gets cheaper is not the set but the gesture mechanics (the fixed pauses of `click`/`key`/`type_text` and the pair `xwd`+`convert` on every pixel read — see "Deferred").
- **mold — at the owner's direct request; the gain was measured on site**: an edit of the kt-app source plus build and linking — 40 and 36 s against 50 and 46 s with GNU ld (about 21 % on the most frequent action). The shipping configuration does not see it: `scripts/release-build.sh` clears `RUSTFLAGS` in the Ubuntu 22.04 container, where gcc 11 and mold are not installed — the development accelerator has no right to become a condition of building what is shipped to people.

## Deferred

- **The gesture mechanics in the live run is the next and largest lever (R.68).** Waiting for a frame is built (`wait_frame`, `wait_seen`, `settle`) and works for the probes, but the gestures THEMSELVES still sleep for fixed durations: `click` — 0.2 s for raising the window plus 0.35 s, `key` — 0.6 s, `type_text` — 0.65 s per character, `drag` — about 2.4 s; `focus()` is called on EVERY gesture, although `raise_once` for "only when the window changes" already exists. The guard `live-sleeps.py` skips them: each pause has a reason stated in words. Next to it is pixel reading: `pixel()` does `xwd` plus two `convert` calls on every access, and `pixel_settled` repeats this until the picture changes. By the order of magnitude for the current set this is hundreds of seconds of sequential time; it must be touched BY MEASUREMENT, not by eye.
- **A ring of copies with a limit, named versions and a history panel** — F-PRJ-002 (`docs/features/project/history/versions-and-snapshots.md`); today there are two states on disk (the project and recovery), and no ring.
- **Honest degradation of directory sync on Windows** — now the `Unsupported` branch covers non-unix systems by the same path, with no separate check.
- **An estimate of export time in the audio phase by a sliding window** — the subject of the `export` capability; noted in the note on cancelling long operations.

## R.70: recovery writes its own format

Autosave wrote 115 MB every half minute not because it was badly built, but because the project lived in the exchange format and the body of the reel was repeated in every instance. The recovery file is now of THE SAME format as the project (`<full name>.recovery.kt`; unnamed — `autosave-project.kt` in the data directory): on the measurement scene it is orders of magnitude smaller than the exchange file and is written in milliseconds (t815). The suffix is still appended to the FULL name (the lesson of t150: `film.kt` and `film.mp4.kt` do not collide). The mechanics are untouched: atomic replacement, two revision guards, "one's own recovery removes only its own", the `Drop` boundary, and the lock — the live `recover.py` and `unsaved.py` give the same verdicts on `.kt`. The single home of atomic writing stays in kt-otio; kt-model is responsible for the TEXT.

## The data directory moved from `kinotrain` to `kinetren` (2026-10-21)

`journal::data_dir()` is the single resolver, and it moves the former directory once: a rename, or a copy through a staging directory that leaves the former one in place. When both directories exist, the new one wins and nothing is merged, because a merge could resurrect deleted presets or stale locks (t830). The move runs before eframe starts, because eframe's storage (app id `kinetren`) lives in the same directory. A stale binary still named `kinotrain` re-created the old folder during the live check — that is the "rebuild what you run" trap. `kt-cli` also looks at `kinotrain/locks` for an older app that has not migrated yet (t831).

## Windows: data directory, lock and atomic replace (windows-build, 2026-10-26)

- **Data directory** (`src/libs/kt-dirs`, one resolver for kt-app and kt-cli): the former
  fallback `"."` put the data into the working directory on Windows (no `HOME`) — `System32`
  from Explorer — and the migration of the former name would have renamed any such folder found
  there. Now `%APPDATA%\kinetren\data` (eframe's own directory, passed as `persistence_path`),
  `%LOCALAPPDATA%\kinetren` for downloads, the temp directory with a notice when nothing
  resolves, the migration only on Linux (t851). `KINETREN_DATA_DIR` redirects it on every OS
  (tests and live runs).
- **Revision of "flock on an adjacent file":** the decision stands — a kernel lock on a named
  file in the data directory — only the mechanism is per OS: `std::fs::File::try_lock`
  (flock / `LockFileEx`). On Windows the lock had been a stub that said "free". A Windows lock is
  mandatory, so the pid also goes into `<name>.pid` (only information; the kernel lock holds),
  and the key folds case and the `\\?\` prefix (t852).
- **Atomic replace on Windows**: `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)` retried on a
  sharing/access/lock violation within ~1 s (antivirus, sync clients, editors); write-through
  counts as the directory sync (t853). Rejected: `ReplaceFileW` (fails when the target does not
  exist yet), an unbounded retry (a stuck editor would hang the exit save).

## Posters of recent projects (welcome-window-and-tour, archived 2026-10-30)

Moved here from the archived change's design (its task 7.2).

### D5. Posters: rendered at save/close by the offline path, stored in the data directory
On a successful Ctrl+S of a named project and on closing a named project, a poster job is queued:
the same offline single-frame render the reel-preview service uses (own short-lived sources, the
`frame_plan` composite, paused during playback), at the playhead or at a tenth of the length, scaled
to 320×180, written as PNG to `<data_dir>/posters/<xxh3(canonical path)>.png` by tmp + rename. Not
into the sidecar: the sidecar is the project's content cache next to the project; a poster is the
program's list decoration and must not appear in the person's folder. The welcome window loads the
finished PNGs on a helper thread and uploads textures when they arrive (one repaint each, invariant
12); a missing poster is a placeholder with the project's initials. Clearing the list deletes only
poster files the list owns.

## ci-green-again (2026-11-01): live guards apart, canonical paths without `\\?\`

t801 and t802 ran in parallel against one `target/live-guard`, and `live-check.sh` deletes
`verdicts/` at its start — right for a run, wrong for two runs sharing a folder; each guard now
owns `target/live-guard-<test>`. On Windows `std::fs::canonicalize` spells `\\?\C:\…`, which the
welcome card showed (t986 on windows-latest). `kt_dirs::canonical` drops the verbatim prefix only
where the plain spelling names the same file (drive/UNC, shorter than `MAX_PATH` — the `dunce`
rule, written out instead of a dependency); `plain_path` is pure over `Os`, so t1062 holds it on
Linux. `locks::key` keeps its own strip: it also folds case for a key never opened. Details:
`openspec/changes/archive/2026-11-01-ci-green-again/design.md` (D3, D5).
## The crash window lives in a supervisor process; the journal is per run (render-crash-and-recovery)

The owner's crash of 2026-10-31 (kkt-26.11.01 item 9) showed four gaps at once, and his answer of
2026-11-01 set the shape: "I want the crash window right after the crash, not who knows when".

- **Why a second process.** A dying process cannot draw reliably: the panic hook runs on the thread
  that failed, inside the event loop that is unwinding, and a segfault, an abort or the OOM killer's
  SIGKILL never reach a hook. `kinetren` therefore starts itself as a watched child and the first
  process — which initialises nothing until the child ends — opens the window. Rejected: a window
  from the hook (appears sometimes, which is worse than never), systemd-coredump/WER (a dump for a
  developer, one OS each, no recovery), a separate `kinetren-crash` binary (a second file to ship
  and version in every package, while the main binary already links the window's eframe, fonts and
  catalogs). On Linux the child dies with the supervisor (`PR_SET_PDEATHSIG`); on Windows a killed
  supervisor leaves the editor unwatched, nothing lost. SIGTERM/SIGINT/SIGHUP are requests to stop,
  not crashes. The window marks the report `shown:`; the next start still takes it for telemetry but
  does not ring the bell twice. The window never writes eframe's storage (it would overwrite the
  editor's window geometry) and reads the language from `app.ron` as text.
- **Why Recover builds a new editor.** Swapping only the model left the player with the previous
  document's sources at the same media numbers — the first media sync after an open only snapshots
  paths — so the restored edit played the lesson's generators under the lesson's name, lock and
  save target. Recover now goes through `open_loaded` + `replace_with`, as an Open. The sandbox
  had come back at start because `save()` stored it as `last_project` while the imported document
  was unnamed; a sandbox is neither stored nor read back.
- **Why the journal is per run.** The owner could not tell the crashed run's lines from the others:
  the journal appended across runs in UTC without saying so. Each start moves the previous run into
  a fan of four, opens with a header (version, OS, FFmpeg major, pid, local time with offset), and
  every line carries local time with its offset (`localtime_r`/`GetTimeZoneInformation`, no chrono).
  A live bench lesson: a NEW process replays the last bench command it finds (its counter starts at
  zero) — a scenario that restarts the editor overwrites a `crash` with a `noop`.

### Tests never reach the person's data directory (render-finish-crash, 2026-11-02)

Until 2026-11-01 the tests wrote into the owner's real `~/.local/share/kinetren`: the journal was full
of `RENDER render log not written (/tmp/kt-t959-…)` lines and rotated his records away (the record of
his render crash among them), next to 7934 lock files, a recovery file and a workspace written by
tests. The earlier guards were per site (`recovery_on_drop = false`, a temp `workspace_file`, a
`cfg!(test)` render log dir, `KT_USER_STORE_DIR`) and every new site missed. The redirection now sits
at the root: with `cfg!(test)` `journal::data_dir()` answers the absolute `KINETREN_DATA_DIR` if set
(the supervisor tests start the test binary as a child with their own folder) or
`<temp>/kt-test-data-<pid>`, made once per process; folders of dead test processes are swept on the
first call (Linux). The FFmpeg download root follows it in a test build. Rejected: `set_var` of
`KINETREN_DATA_DIR` at the first call (races every `getenv` of the parallel tests; `unsafe` in edition
2024 for that reason), and test detection inside kt-dirs (`cfg(test)` is per crate; a runtime guess
goes stale silently). t1310 checks the outcome (a unique journal line lands in the test's journal, not
the person's); t1311 forbids direct requests of the person's directories in kt-app outside the
resolver. kt-cli only reads the data directory, and its tests that touch it give the process its own.

## A background preview is not an edit (readme-shots-showcase, archived 2026-11-03)

The README pipeline's welcome step picked a template over the untouched showcase and got "save
your changes?" with `dirty_content` false. The reel preview service set `dirty_ui` each time a
render arrived (since R.56), and three readers trust that flag: the unsaved-work guard, the 30 s
recovery write and the write on exit. So every project with a reel asked a question about nothing
and left a recovery file that the next start offered to restore (the probe reproduced exactly
that). A finished preview now asks for one repaint and touches no dirty flag (t1413, red on the old
line). The other writers of `dirty_ui` were read: each follows a person's gesture (bin layout and
groups, region and loop, band expand/collapse, the meters' width, the geometry frame toggle,
detach, the automation axis) or the lesson sandbox, which never reaches Recent or recovery. Rule:
work the program does by itself never sets a dirty flag; it asks for a repaint.

## The native-crash report (segv-crashes)

The owner, kkt-26.11.08 H5: "the crash is meagre" — a SIGSEGV's report named the signal and a log of one
header line. The panic hook never runs for a signal, and the supervisor sees only its number, so the
record is written AT the signal by `kt-crash`'s handler: async-signal-safe (system calls and static
buffers; libgcc's unwinder primed at install), bounded by an alarm, re-raising so the death stays
what it was. Names come later from a healthy process (the supervisor, the next start, kt-cli's own
`crash-report` child) — `addr2line` allocates. No alternate signal stack: Rust's is too small for the
unwinder and the drivers' threads have none, so a stack overflow ends without the report. A minidump
with a ptrace-ing supervisor was rejected: exact, but a dependency family we do not have offline and
a remote unwinder. The window shows the run's telemetry-journal lines: since telemetry-journal
`kt-app.log` holds warnings only, and the owner's report showed exactly its empty tail. Details and
the walk of every native path: the archived change `segv-crashes`, design D1–D2.


### The first panic keeps the report (segv-crashes follow-up, 2026-11-09)

The live `render` scenario's report held only "panic in a destructor during cleanup": the render
threads panicked one after another (nine reports in 10 ms) and the hook rewrote `kt-app-crash.txt`
each time, so the EGL error that started it all was gone and the last word was the unwind's. The
first panic of the process now writes the report and later ones add a short section (time, thread,
message) under it; a lock keeps the first writer whole. The same mechanism, walked: the native-crash
report has one owner by design (`OWNER`, the first signal wins); the supervisor appends its native
section to a fresh panic report instead of replacing it; kt-cli's panics print to stderr, which
keeps every one. t2089.

## Ctrl+S and media gestures off the UI thread (one-scheduler, 2026-11-09)

Ctrl+S wrote and synced twice on the UI thread (6.7 s on a busy disk, row 98); a file dropped on
the timeline was opened twice there, and Undo of its arrival joined a decoder there (row 148). They
run on the scheduler's `save` and `media` lanes; the UI takes the answer within `ANSWER_GRACE` (3 ms,
the test bound under `cfg(test)`, as `COMPOSE_GRACE`) or in a later frame. A save supersedes only a
queued save of the same file (a global key let two tests cancel each other's). The asterisk clears
only if no edit came while the file was written. `kt_time::block` counts what is left (t2236): the
opening of a project still builds and opens on the UI thread (row 270).

### Save-then-act: what waits for a save waits for its write (orch stage 9, 2026-11-09)

The live `lessons` walk went red twice: "Next lesson" on an edited lesson copy called `save()` and
then `start_go`, whose guard found the unsaved flags still up and asked "Unsaved work" over the
program's own copy. The mechanism, a CLASS: since one-scheduler `save()` POSTS the write and returns;
the flags fall only when `take_saved` takes the answer, within `ANSWER_GRACE` (3 ms) or in a later
frame. Any caller that reads the flags, or leaves the project, right after `save()` acts before the
write. The harness hid it: under `cfg(test)` the grace is the test's bound, so the answer always
landed inside `save()` (t1095 green, the window red). The new tests set the UI thread's grace to zero
(`app::set_save_grace`) and so meet the window's later frame.

The rule: a caller that saves and then acts calls `save_then(p)`. The action is kept in
`KtApp::after_save` and run by `take_saved` when the write reports `Wrote` — through `guard_unsaved`
again, so an edit made during the write is asked about. `SkippedNewerOnDisk`, an error, a cancelled
Save As and "Don't save" on the busy-project question drop it: a failed save never goes on to leave
the work. Nothing waits on the UI thread (`kt_time::block` stays at zero, t2236). `on_exit` drops a
waiting action before it takes the last answer: there is no window left to open anything in.

Checked, every caller of `save()`/`save_as()` and every reader of the flags after a save:

- `answer_ask(Ask::Unsaved(p), Yes)` — "Save and continue" before New, Open, Import older, a dropped
  project, a start tile or recent card (`Pending::Start`), Quit. It checked the flags right after
  `save()` and silently stayed (the action never ran in the window). Now `save_then(p)` (t2306).
- `lessons.rs` "Next lesson" on a dirty sandbox — `save()` then `start_go`: the reported red. Now the
  lesson goes into `start.pending` and `save_then(Pending::Start)` (t2305).
- `guard_unsaved` itself — a gesture after a Ctrl+S still writing asked about work being saved. When the
  save in flight is of the current revision the action now waits for it (t2307); a failure drops it.
- `answer_ask(Ask::SaveOverLock, Yes)` — the second `save()` after the busy-project question: the
  action waiting from "Save and continue" now survives the question and runs after this write;
  "Don't save" drops it (before, it was lost either way).
- Save As (`save_as`, menu and `Cmd::SaveAs`) — a cancelled dialog drops a waiting action; nothing
  follows Save As itself.
- Ctrl+S, the toolbar's save button, File › Save (`toolbar.rs`, `Cmd::Save`) — nothing follows them.
- The window's close (`close_requested` → `guard_unsaved(Quit)`) — goes through the answer above; when
  the write lands `quit_confirmed` is set and `wake::now` brings the frame that closes.
- `on_exit` — already waits for a save in flight (`take_saved(30 s)`) before deciding the recovery
  file; the window is gone, so it is not a UI wait.
- Autosave (`autosave_rx`) — writes the recovery file and never clears the flags; it meets the save by
  `write_project_guarded`'s revision guard, untouched.
- `welcome.rs` start tiles, recent cards and Locate — through `start_go` → `guard_unsaved`, covered.
- `bench_open` (the live rig's open) — saves nothing, asks nothing.
- Render/export — saves nothing first; `open_lesson` writes a fresh lesson copy with
  `write_project_atomic` before opening it (a new file, no flags involved).
- Tests' helpers — the harness tests that `save()` and then read the file (t2236, t370, t815 …) stay
  right: under `cfg(test)` the answer is taken inside `save()`.

## Opening a project stands nothing (scheduler-followups, 2026-11-14, found-defects 270, 252)

- **What hurt.** The new app's constructor opened every source (FFmpeg probe and sidecar) and built
  the player's first version on the UI thread; replacing the app joined the closed player's threads
  and decoders there. On the heavy showcase the window stood for seconds.
- **The shape.** Every UI open path posts `ask_open` (the file read, a lesson's copy written, on the
  `media` lane) and lands in `take_opening`; the player is `new_deferred` (its first version on its own
  thread) with no source, and `begin_load` posts the sources' opens (`MediaThen::Load`); the lock is
  claimed after the swap; the closed app goes to an `app-drop` thread after dropping its lock in place.
  The lane is FIFO, so an edit's sync during the load runs after the load (t2332).
- **Rejected:** `Option<Player>` on the app (hundreds of reads, a new state each could get wrong); a lane
  job for the drop (a decoder's last span would hold the next open's job).
- **Not taken here** (found-defects 370, 371): the conveniences' small writes (recent list, flight log,
  recovery list) and the program's start read stay on the UI thread.
- **Ctrl+S (252)** was already off the UI thread since one-scheduler; t2333 proves it under a disk
  writer. Measured: live `open_heavy` reads `block.ui` 0 across File › Open of the heavy showcase.

## A GPU error never ends the program (gpu-errors-survive, 2026-11-15)

The owner's kt26.11.10 died on a maximize while a region looped (kkt-26.11.15 N1): egui's
`Surface::configure` waits for the device to go idle and refuses when another thread submitted
meanwhile — the preview's present on the same device — and with no uncaptured-error handler on any
device wgpu's default handler panicked. Every device is now watched (`kt_gpu::errors::watch`, errors
written to the journal), a frame's own errors are caught by thread-local scopes, and a refused
reconfigure holds the display's submissions for two UI frames. The walk of every device and
submission path, and why a lock around eframe's resize or a `catch_unwind` were rejected:
`openspec/changes/archive/2026-11-15-gpu-errors-survive/design.md`. On GL the surface never reports
`Outdated`, so up to a second of frames is lost until the window manager's next configure event
(found-defects 672). Live `resize_loop` meets the race through the bench's `gpu_busy`.

## On GL only the UI thread calls into the window's device (gl-context-holder, 2026-11-16)

Stage 15's finish.sh lost three live scenarios at one second in egui's paint: "Could not lock adapter
context" — wgpu-hal gles holds the adapter's ONE context lock through every call (a link, a variant
compile at a draw, a fence wait, a Mesa disk-cache read) and panics the waiter after six seconds. The
window's device had callers besides egui (the preview's compose, the display engine's build, the warm
worker), and one stalled by the system ended the program. On GL the preview now composes on a GL
device of its own and shows its bytes; our calls into a GL device queue at its gate first (the
six-second panic hits any waiter); who holds a device is recorded (`kt_gpu::holds`) and listed in a
panic report. Reasons, the walk of every path into the window's device and what was rejected:
`openspec/changes/archive/2026-11-16-gl-context-holder/design.md`.

## The process ends before the native libraries' destructors (found-defects 784/785)

Mechanism. A kt-app test process died after its test passed — "double free or corruption" (SIGABRT)
or SIGSEGV, always in a whole-run under load, never alone (rows 695, 784, 785; row 172 before them).
`exit` runs the hooks registered before it, newest first, and among them are the destructors of the
native libraries the process loaded: libLLVM under llvmpipe (every wgpu device on a machine without a
card, the test machines included), a GPU driver's C++ statics, a libva driver. The threads a bounded
close leaves behind (`kt_time::shutdown` gives up after 2 s and names them: a player's compose or
prefetch pass, a reel strip or poster job on a scheduler lane, the render-ahead producer, the export's
workers) still draw, compile or decode inside those libraries then; a destructor frees what they use.
kt-gpu's `exit` hook (row 172) waited only for the work marked `Busy` — warm-ups and compiles — and
llvmpipe runs submitted work on its own threads after `submit` returns, so no guard could cover a draw.
No report of the crash itself exists: the native-crash handler went into the test processes after the
last one (row 784), and 100+ runs under gdb did not die; the mechanism is the one rows 172 and the
editor's own forced exit (`exit_watch`) already named.

Decision. `kt_time::shutdown::end_before_libraries` registers (glibc `on_exit`) an end that runs the
program's own last steps (`before_exit`: the GPU's background work waited for and the pass timings
written, then the trace and C's stdio flushed) and `_exit`s with the status `exit` was given. It is
registered after each native library loads, so it stands before that library's destructors: nothing a
library frees at exit is the program's, and the memory goes with the process. Rejected: waiting for
every thread at exit (the close is bounded on purpose, a hung driver must not keep the process); a
`Busy` guard on every submit (llvmpipe works after `submit`; a poll at exit would race new submits).
On Windows nothing changes (no `on_exit`; llvmpipe/libLLVM is the Linux case).

Class walk — every place that loads a native library with destructors, and its registration:
wgpu devices — display, headless, export, compute, D3D12 (`kt_gpu::errors::watch`, which every
device passes, kt-app's display included); FFmpeg's libraries (`kt_ffmpeg` after the load); libva
drivers (`hw_device_opened`: the encoder's device, the segment decoder's, the report's); the sound
server's client (cpal → ALSA → PipeWire: kt-app `audio_out` at the first open); eframe's windowing
libraries (loaded before the display device, which registers after them). Not native or without
destructors: SQLite (bundled, static), the fonts, our own Rust (statics are never dropped).

## own-data-dir (2026-11-24, found-defects 829)

- The rule stands where the directory is resolved (`kt_dirs::tool_dir`), not at each launch: `cli.rs` set
  `XDG_DATA_HOME` per test and forgot it in most, the scripts set none, and a developer's hand sets none ever. A
  `[env]` table in `.cargo/config.toml` covers only what cargo starts, not the scripts and the hand runs, and would move
  the data of `cargo run -p kt-app`.
- The PROGRAM is not moved by where it was built: the owner runs `target/debug/kinetren` (finish.sh prints it). Its runs
  by rigs are told by the rig's own variables, and refused without a directory.
- Class walk — who of ours writes there: kt-cli (the two places, `set_cache_dir` and `set_data_root`); kt-app's tests
  (their own temp folder since render-finish-crash, t1310/t1311); the live rig and the readme shots (`XDG_DATA_HOME` in
  `kt_live`/`worker`, now enforced by the program); kt-gpu's and kt-media's tests (folders of their own). A session's
  `XDG_DATA_HOME` does not redirect a tool: it may be the person's real directory.

## The interface waits for no small file (disk-and-map-waits, 2026-11-24, found-defects 833, 830)

The journal's lines and the store's small files are written by threads of their own; a read of a small
file sees what is on its way, because File → Open builds a new app that reads the workspace again. The
evidence and the walk of every file kt-app writes: the archived change's D1–D4. Presets still write on the
UI thread (found-defects 1002): their error is shown, so they need an answer, as Ctrl+S has.

## The person's choices in the start record are written soft (2026-12-08, found-defects 1169, spec-engine's M3)

`start.json` holds the person's own choices (the shared cache folder, the persistent cache's mode, the language, the
controls style) next to conveniences (whether the welcome window opens, the last template). It is written as a
convenience: off the UI thread, unsynced, flushed at a normal close within its bound. So a kill of the program within
seconds of a change, on a disk busy enough to hold the write, loses that change: stage 27's live `cache_folder` ended
its process right after unticking "One cache folder for every project", and the restart cached into the shared folder.

Kept so, for now: a normal close, a logout's SIGTERM with its grace, and a crash after the write landed all keep the
choice; what is lost is the newest change before a kill, and the person sees it at once (the choice shows as it was) and
makes it again. Writing the record as `later::save` (synced, waited for at the close, a failure said) would close the gap
at the cost of a sync per change; that is the step if a person loses a choice this way. The live scenarios read the
consequence (the file) before ending the process.
