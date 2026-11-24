## Decisions

**D1. One lane, answers landed by the app.** `disk.rs`: `self.disk(job, land)`; `land` gets `&mut KtApp` on the UI thread.
Class `Answer` (a play does not hold it), a lane of its own: an open standing on a network disk does not hold a preset. A
new project's app takes the asks over; the close waits for them within `CLOSE_WAIT`.

**D2. A write the person made goes through `later` and says when it did not land** (`later::save`, `failures`): the row
stands in the window at once, "Not saved: …" comes if it did not. Row 911 asked for a lane with an answer; this is one, and
the newest text of a file still wins over one waiting.

**D3. The lock.** A Save As decides by the lock whose file it is (R.49), so it cannot write before the answer. It waits
beside the window, says "Saving when the project's lock answers…", and after `LOCK_WAIT` (10 s) is what a lock that cannot
be had is today: the person works as the owner. A late answer is dropped, and the lock it took with it.

**D4. A recovery file is removed under the recovery's own guard** and only if nothing newer was written while the removal
waited: off the UI thread the removal could otherwise overtake an autosave.

**D5. The FFmpeg window drew with a disk call every frame** (`folder_to_open` asked `is_dir`); what it shows of the disk is
asked once and after every search. Until the disk answers neither Download nor Open folder is offered.

**D6. The class, walked.** Every disk call of kt-app's product code, by t3730's scan (also our own functions that reach the
disk, and the opens of media). Moved here: presets ×2, the last render settings, Locate… and Rescan (they open libraries),
Open folder (five places: a folder made, a process started), the flight log, the OTIO export (an fsync nobody had listed),
the recovery list, the removal of a recovery file, the lock at a Save As and at the start, the missing sources of the render
settings (a stat per media), the question about an existing render file, the finished file's size, the recent projects'
presence (12 stats), the system's fonts (the list reads every font folder, a family its file). What stays: the program's
start before its first frame, the close's bounded threads, /proc, and threads of their own — each a row of the list.
Not of this class, seen on the way: `muxer::availability()` at the render settings opens a hardware device on the UI thread
(once per process) — found-defects 1003. The native file dialogs block by their nature.

**D7. A title's face (837).** `kt_text::face_key`: 0 for the vendored face, its own value for a substitution, the file's
bytes and the face's place in it for a system family, hashed once. It stands in `gen_rev`, so the source's identity and the
renderer's `src_rev` agree; a title in the vendored face keeps its revision, and its frames on disk stay. The reel strip's
key takes it too. `download-library` 4.1 adds its pack to the same place: `face_key` is what it extends.

**D8. The verdict (907).** Six of the eight raised already (`Live.__exit__`); `masks` and `geomctl` called `done()` and
dropped what it returned. `kt_live.FAILED` collects what any check printed, and an `atexit` ends such a process with 1
whatever its last line did; the scenarios return their verdict all the same, and `live-sleeps.py` refuses one that does not.

## Rejected
- **A general "busy" cursor** — the window is not busy; what waits says so where it was asked.
- **Reading the presets on their own thread at start** — the start reads its records before the first frame anyway.
