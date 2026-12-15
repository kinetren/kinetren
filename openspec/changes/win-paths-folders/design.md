# Design

## Context

See proposal.md — Why. The eight reds come from the Windows job's log of stage 28 (`finish-s28d.log`, orch
01616524) and were read, not run: the wine run is the orchestrator's (found-defects 851: one Windows target on
the machine). Five mechanisms, one found-defects row each:

| row | mechanism | whose defect |
|---|---|---|
| 1042 | a pure plan judges a path by the HOST's rules; the test's path was absolute only on POSIX | the test |
| 1043 | a replace of an open file is refused under wine; the writer took "not kept" for a crash, and said nothing | the test |
| 1044 | a removal meets a handle of this process; Windows removes no such file | the program |
| 1045 | a test needs a video device and skips nowhere | the tests |
| 1046 | a test assumes the Linux host (a program of its PATH, a Linux-only facility) | the tests |

## Goals / Non-Goals

**Goals:**
- The eight tests are green under wine on real claims — none of them is weakened to pass.
- The program's defect (1044) is fixed at its mechanism, and the rule it broke is written as a requirement.
- Every class is walked across the workspace; what was checked is listed here.

**Non-Goals:**
- Making wine behave like Windows where they differ (wine refuses a replace of a file opened with shared
  deletion; real Windows allows it): the tests take the system's answer.
- Found-defects 1047 (the FFmpeg window's Download over a loaded folder): recorded with its fix sketched, for
  the orchestrator's verdict.

## Decisions

### D1. The carry lets the owner's lock go itself (1044)

`Folder` keeps the owner lock of an untitled folder in a `Mutex<Option<File>>`, and `carry` calls
`release_owner()` before it drops its own reference and removes the folder.

- **Why not only `drop(src)`, the first sketch:** in the program the folder is held at the first save by more
  than the carry — `DiskStore::folder` (the disk tier), the heard mix's folder, a copy's `CopySource`, the
  wand-follow store, the index's `MediaStore` and `ReelStore`. The app posts the carry to the index lane and
  moves the lanes to the new folder at the same moment (`KtApp::save`), so whether the old store is gone when
  the carry reaches the removal is a race. Dropping one reference fixes the test and leaves the program to
  timing; the lock is the one handle the carry can let go for everybody, since all holders share one `Folder`.
- **Why not retry the removal until it succeeds:** the folder is on its way out; what another process or a
  decoder keeps is the system's answer, and `sweep_untitled` of the next start takes what stays (as after a
  crash). A retry loop on the index lane would wait for a decoder the person may keep for an hour.
- **Why no seam to emulate Windows's refusal on Linux:** a test through an emulation tests the emulation. The
  test asserts the mechanism the removal depends on — the owner's handle is let go — which is red on the old
  code on Linux too (shown: the line commented, t3838 red with "the owner's handle stayed open"); the
  consequence, the folder gone, is seen by the OS that refuses (wine, the windows-latest job).
- **What it does not change:** a lane that still holds the old `Folder` reads what it still finds there; a
  late `Folder::open` of the untitled path makes a fresh folder with a lock of its own, as File → New after a
  save always did (t3838's last lines).

### D2. The tests take the system's answer (1043, 1045, 1046)

- **t3826:** `Folder::write` documents a refused write as "not kept". The writer counts refused writes and
  fails only when it kept nothing, so the test cannot pass on a writer that wrote nothing; both streams of the
  child are piped, because libtest prints a test's panic into its captured STDOUT and the child's stdout went
  to nowhere (found-defects 1185 had piped stderr only). The claims stay: what is read is whole, one entry is
  there at the end, no temporary file stays.
- **t985, t986** start with `layout_tests::no_device()`, the seam more than fifty kt-app tests use; it fails
  under `KT_REQUIRE_GPU=1`, so a GPU runner cannot skip.
- **t3722** keeps its folder's claims for `demo` and `render`; the `pause-scan` run accepts the device's
  refusal in the command's own words, as t3821 does, and `KT_REQUIRE_GPU=1` fails it.
- **t3310** writes its still with the `image` crate (a dependency of kt-app with the `png` feature): the
  scenario's claim is that a still decodes on the processor.
- **t2979:** its module is `cfg(all(test, target_os = "linux"))`, as kt-crash's own tests are at their crate.

### D3. t3721 gives the host a path the host finds absolute (1042)

`resolve` and `tool_dir_of` judge `KINETREN_DATA_DIR` by the host's `is_absolute()` on purpose: it is a real
variable of the machine that runs the program. `resolve`'s rule of the planned OS (`posix_abs`) is for
`XDG_DATA_HOME` and `HOME`, which a fake `Env` answers for another system. The test now gives a path under the
host's temp folder and checks that a relative choice is ignored.

## The class walks (by reading, 2026-12-15)

**1042 — a path given to a rule of the host.** kt-dirs' two `is_absolute()` sites (`resolve`, `tool_dir_of`)
keep the host's rule. kt-app `journal.rs` reads the real variable. Tests: t851 builds the override from
`temp_dir()` for both planned OSes; `rig_without_data_dir` judges no path; no other test gives a POSIX literal
to a host-rule check (kt-dirs, kt-app, kt-cli, kt-media grepped for `KINETREN_DATA_DIR` literals).

**1043 — a replace over an open file.** One test puts two processes on one entry (t3826). In the program an
entry appears by a rename (`Folder::write`, `append`'s file is never replaced), and a refusal is `IndexError` to
the index lane: the file is indexed again, the error is said. The project file, the recovery file and the start
record are written tmp + rename by Rust handles; on real Windows a reader that shares deletion (every handle of
ours) does not block the replace.

**1044 — a removal that meets a handle of this process.** Every `remove_file`, `remove_dir`, `remove_dir_all`
and every rename over a file outside tests was read (about 160 sites; the rest are tests' temp folders).

*The handle goes first, already:*
- `kt-ffmpeg::DecodeMark::drop` ("Windows removes no open file": the file is taken out of the guard, then
  removed) and `take_decode_marks` (`drop(f)` before `remove_file`);
- `telemetry::register_instance`: a leftover lock file is removed after `drop(f)`;
- `kt-media::segment::Writer::drop`: the muxer is dropped before its file is removed;
- the trace's `Writer::open`: the current segment is let go (`self.seg = None`) before `prune` runs, and the
  prune keeps room for the segment about to open;
- kt-engine's copies (`copies.rs`): `remove_file(…).is_ok()` and only then `gone`;
- `cache_folder::sweep_untitled`: the `owner` file's handle ends with the match arm that locked it, before
  `remove_dir_all`.

*Never removed while held:* the project lock (`ProjectLock::drop`: "The file is NOT deleted", the race of two
processes on one name); the cache folder's `lock` (a drop cycle's own file, never a target).

*Guarded against an open folder:* `adopt_former` and `drop_former_if_unused` return early when
`Folder::peek` finds the folder open in this process; a refused rename there is tolerated.

*Temporary files:* removed after the writer that failed is dropped (`write`, `write_test`, the carry's
`.carried` file, `index.rs`, `still.rs`, `export.rs`, kt-otio's `io.rs`, kt-gpu's pipeline cache, the segment
writer's failed open, the download's archive and `.partial` folder).

*Left to the system, checked:* a copy or a segment a decoder of this process holds on Windows — the removal
is refused and skipped (`let _ =`), the stamps are kept or dropped accordingly, and the next drop cycle's
recount or the next open's cleanup (`DiskStore::open`) takes the file; the cache folder's `lock` held by a drop
cycle in flight at the instant of the first save — the folder then stays until the next start's sweep, as a
crashed session's does; a keyed still the person has open in another program; a recovery file; the old
SQLite sidecar ("a locked one is left alone", t3832).

*Found by the walk:* `ffmpeg_setup::download_and_install` removes `<root>/<version>` while five of its DLLs may
be loaded by this copy or another — found-defects 1047, open.

**1045 — a test that needs a video device.** In kt-app the tests that queue a poster are t985 (poster half),
t986 and t3642; t3642 is the same class and was red in the same run (fx-graph's set). In kt-cli the commands that
compose (`preview`, `firstframe`, `passcost`, `fusecost`, `pause-scan`) refuse with "no video device"; their
tests were green under wine.

**1046 — a test that assumes the Linux host.** kt-crash's tests are `cfg(target_os = "linux")` at their crate;
the repository guards that start python3/bash/sh skip where the binary is missing (green under wine); kt-engine's
two runs of the `ffmpeg` binary (`export_options.rs`, t2792, t4127) were green under wine.

## Risks / Trade-offs

- [The owner's lock is let go while a lane still uses the untitled folder] → that lane reads what it finds, as
  after a Delete the person does by hand ("A folder the person deleted while the program runs is made again by
  the next write"); the folder was on its way out anyway, and this process's own sweep never touches its own
  untitled name.
- [A skip hides a broken path on a machine without a device] → `KT_REQUIRE_GPU=1` turns every skip of 1045 into
  a failure, as it does for the other fifty.
- [The wine run is the orchestrator's: nothing here ran under wine] → the wine request names the eight tests;
  a red is read there, on this branch.
- [The Windows compile was not proved in this tree] → `windows-test.sh --check` could not start on 2026-12-15:
  heavy.sh's gate for a container stage waited on the slices' page cache and exited 75 (found-defects 1048). The
  change touches no platform-specific code (a `Mutex<Option<File>>`, the `image` crate, a `cfg` on a test module),
  and the orchestrator's wine run compiles the tree first; a compile error there is fixed on this branch.
