## Decisions

**D1. Answers landed by the app, each with an owner.** `disk.rs`: a job runs on a lane, `land` gets `&mut KtApp` on the UI
thread. Whose an answer is says what becomes of it: the PROJECT's (missing sources, whether the render's file is there, the
recovery list) is dropped with the project and at the close — landed later, it rendered project B into the file chosen for A
or started a render in a closing program; the PROGRAM's goes on over another project; a WRITE (an export, the flight log, a
removal, Locate…) goes on and the close waits for it, one bound for all, questions dropped. Three lanes of class `Answer`: the
program's own files, the person's paths that are only asked about (a share that stands holds its own questions alone), what
the person writes. A click that waits for such an answer says so ("Looking whether the file is there…"), asks once, and its answer belongs to
the window as it was pressed: the settings closed meanwhile, it starts no render.

**D2. A write the person made goes through `later` and says when it did not land** (`later::save`, `failures`): the row
stands in the window at once, "Not saved: …" comes if it did not. Row 911 asked for a lane with an answer; this is one, and
the newest text of a file still wins over one waiting.

At a close the person's own is waited for as a Ctrl+S, what did not land is tried once more, and what is left is in the
journal; a failed write with a newer text of its file behind it is nobody's. The close has ONE moment (30 s) for the lock, the
save, the writes and the presets, which run beside each other: a dead share is not added to a save's bound. The writes are
waited for after the save, for the removal of the recovery it made stale is one of them. An unreadable file is moved aside by the write that lands, not by the first one asked.

**D3. The lock.** A Save As decides by the lock whose file it is (R.49), so it cannot write before the answer. It waits
beside the window, says "Saving when the project's lock answers…", and is a save in flight: another project and a close wait
for it, though the document may be clean. The claim has a lane of its own, behind no open, and names its file: an earlier
claim's answer is nobody's. After `LOCK_WAIT` (10 s) the save goes on as the owner's and the ask STAYS: a late `Owned` is
kept, a late `Busy` is said and asked about at the next save. At a close a file another copy holds is not written over.

**D4. A recovery file is removed only if it was not written since the removal was asked**, counted by the FILE, for the whole
process: revisions are an app's own, and the next project's app may write the same file.

**D4a. The placeholders a render names are those its own opening found** (`open_all` on the job), not the window's list, which
on a share that stands has not come yet.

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
- **A general "busy" mouse pointer** — the window is not busy; what waits says so where it was asked.
- **Reading the presets on their own thread at start** — the start reads its records before the first frame anyway.
