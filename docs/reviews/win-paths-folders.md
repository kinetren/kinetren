# Review: win-paths-folders, found-defects 1042–1048 — dde6d687c43ce5e480d7aeb9e815cff85cbc218f (features-slow; the work is 8b63eda3 on orch 0ab493f1)

Reviewer: spec. Scope: `git show 8b63eda3` (15 files, +335/−27). The merge dde6d687 adds nothing to it: its diff
against 0ab493f1 equals the commit's, line for line. Read only; nothing built or run. From an export of the
commit's `openspec/` (no checkout): `openspec validate win-paths-folders --strict` is valid, `--all --strict` 92 of
92. The interface is not touched (the What's new line tells of a folder's fate), so the UI checklist (1–43) does
not apply. The wine run on this sha is the orchestrator's and is not read here.

**Verdict: merge-ok dde6d687c43ce5e480d7aeb9e815cff85cbc218f.** For master, once the wine run shows the eight
green: the consequence that row 1044 and the What's new line claim (the folder gone on Windows) is seen by that
run alone. No blocker; nine advisories, and one defect found on the way.

## (a) `carry`'s order and the holders

- **The untitled path is the only one that removes, and it releases first.** `moves` is
  `src.place == Place::Untitled` (`src/libs/kt-media/src/cache_folder.rs:1260`): the carry removes no titled
  folder, and `release_owner` on one finds `None` (`:476-486`). The order at `:1303-1311`: forget (a later
  `Folder::open` no longer finds it), let the owner's handle go (`:444-447`), drop the carry's own reference,
  remove. `release_owner` takes the file out of the mutex and its guard ends before the file is dropped: nothing is
  held while the handle closes.
- **The owner's file is the only handle the process keeps in that folder for long** (by reading). The stores hold
  the `Folder`, not files: `MediaStore::open(root)` and `ReelStore::open(root, …)` go through `Folder::write` and
  `append`, which open and close at each call (`:589-662`); nothing in kt-media maps a file; `mark()` writes three
  small files and closes them (`:541-548`). After the release the removal meets only what is transient: a
  decoder's segment or copy, the drop cycle's `lock` — the design's "left to the system".
- **When such a holder is still open on Windows, the program says nothing:** `let _ =
  std::fs::remove_dir_all(&root);` (`:1310`), as before. The folder stays until the next start's sweep, which takes
  it (`sweep_untitled`, `:170-189`: the owner's file is there and its lock is free). D1 chose that on purpose. What
  it did not choose is the silence, and the spec's own "Why" names it as part of the defect ("and nothing said
  so"). Push the system's answer to the index lane's errors, as `carry`'s other errors go
  (`src/apps/kt-app/src/util.rs:162-164`), or into a `CacheFolder` trace event. (A1.)
- **Found on the way, not fixed (a row in features-slow's block, from 1049).** A write through a `Folder` that
  outlived its carry recreates the untitled folder WITHOUT an `owner` file.
  - `Folder::write` goes through `self.root` and `made()` (`:595-597`, `:665-669`); `mark()` makes the three marks
    and no `owner` (`:541-548`); the only writer of `owner` is `Folder::make` (`:476-486`).
  - `sweep_untitled` takes a folder only when its `owner` file opens and locks free (`:179-183`): one without the
    file is "a folder just being made" at every start, and is never taken. It stays for good.
  - The design's reassurance points at the same hole: "as after a Delete the person does by hand" — a write after
    that delete recreates the folder the same way, without an owner. So it was on every system before; this
    change reaches it on Windows too, where the folder used to stay whole and be swept.
  - It is small (what one late lane writes), permanent, and by a race at every first save: the app posts the carry
    and moves the lanes at the same moment (D1).
  - Fix, either way: a forgotten folder refuses to write (a `retired` flag read like `stale()`, `:590`,
    `:628-631`), or `made()` makes the `owner` file again for `Place::Untitled`. Test: a write after `carry`
    through the old `Folder` leaves nothing under the untitled name, or leaves an owner. (A2.)
- **The requirement promises one case more than the code.** "No file of a folder being removed SHALL stay open in
  the process at the removal" (the delta, `openspec/changes/win-paths-folders/specs/media-index/spec.md:6-8`),
  while the design leaves the drop cycle's `lock` in flight at the instant of the save. Either the carry takes the
  cycle's `lock` first, or the requirement says what the code does: the handles the program keeps go first; a
  decoder's file, the cycle's `lock` in flight and another program's are left to the system. (A3.)

## (b) The skips

Each is honest, and `KT_REQUIRE_GPU=1` turns each into a failure.

- t985 and t986 ask `layout_tests::no_device()` (`src/apps/kt-app/src/layout_tests.rs:21-29`): it installs the
  plugins itself (so t985's own line could go), skips with "skipped: no video device", and under `KT_REQUIRE_GPU=1`
  asserts instead.
- t3722's `pause-scan` takes the refusal in the command's own words, as t3821 and t964 take theirs
  (`src/apps/kt-cli/tests/cli.rs:1882-1892`). 1186's lesson was a text that never came; here a child that does not
  refuse must succeed, and `KT_REQUIRE_GPU=1` fails it. "skipped: pause-scan: …" says the reason.
- t2979 is compiled on Linux only (`src/apps/kt-app/src/plugins.rs:163`): kt-crash's handler is Linux's, so
  elsewhere there is nothing to test. The spec line that names it should say so
  (`openspec/specs/telemetry/spec.md:1007`). (A4.)
- No test is weakened. t3826's writer fails when it kept nothing, and the parent's claims stand (whole reads, one
  entry, no temporary file); t3310 still decodes a still on the processor; t3721 still checks that the choice wins,
  and adds the relative case.

## (c) The rows 1042–1048

True, one mechanism each, and each says what it rests on: the wine log's lines for the reds, "by reading" for
1047, the measurement for 1048.

- 1044: "red on the old code on Linux too, with the line commented" is a fair way to show a mechanism red. The
  consequence on Windows is the wine run's, and the row does not say that it is not seen yet. Add it when it is.
  (A5.)
- 1048 comes to orch as "open", its verdict "a line in t3685's guard holds it", and orch fixed the gate in
  2e214e7f with no such line. At the merge the row moves to `fixed`, and the promised guard line is added or
  dropped from its verdict. The proposal's Impact names rows 1042–1047; 1048 is recorded too. (A6.)

## (d) The change

Complete enough to archive after the wine run, with this:

- A7. Task 4.1 (`--check` in the worktree) can run now that orch's gate is fixed: merge orch in and run it, or let
  the wine run's compile stand for it and say so in the task. Task 4.3 already carries the archive and the "why"
  into `openspec/specs/media-index/design.md`.
- A8. The scenario has its TEST line and no PATH line. No guard asks for one (t3838 is kt-media's), but the
  scenario is a person's walk and What's new makes a claim a person can check by hand on Windows. One line: "save
  a project that had no name → the folder `untitled-…` is gone from the data folder's `project-caches`".

## (e) Row 1047

Recorded truly, by reading, as it says. `download_and_install` removes `<root>/<version>` whole and then renames
the new folder there (`src/apps/kt-app/src/ffmpeg_setup.rs:229-233`); kt-ffmpeg never unloads a library it loaded
(`:563`, `:670-671`); `remove_dir_all` takes what it can before it fails, so the folder may lose the files this
process does not load. Its class is 1044's. Two things for the verdict cell:

- A9. "Takes the old one at the exit" cannot work for the DLLs this process has loaded (they are mapped until the
  process ends) or another copy holds: the taker is a later start, as `sweep_untitled` does it (open and lock each
  file before removing). And the window should name what is in the way and the remedy (checklist 16 and 34): today
  "the system's words are all it says".

## Not verified

- The eight under wine; `--check` of this tree; the host runs (8 of 8, 141 of 141, the check, clippy) —
  features-slow's and the orchestrator's.
- That on wine no transient holder is open at the removal in t3838: the wine run's answer.
