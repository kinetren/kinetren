# Design

Deltas only. The reasons of the download and of its window are in `openspec/specs/media-index/design.md` ("The
download tells everything") and `openspec/specs/ui-reach/design.md` ("The FFmpeg window's three states").

## D1. The download removes no version folder (found-defects 1047)

- **Today**, at the rename step of `download_and_install`: a `dest` that exists is removed whole, then the
  partial folder is renamed there. The removal meets a handle when a copy of the program has the DLLs of that
  folder loaded: Windows refuses it (they are mapped until that copy ends) after taking what no process holds —
  avdevice, avfilter, postproc, the licence; the rename then fails on the folder that stayed, and the person
  reads the system's words.
- **Here: a `dest` that is there when the unpacking ends is not touched.** The partial folder goes (this attempt
  leaves no trace, as a cancellation does), and the download answers `kept` — a third outcome beside installed
  and cancelled, a sentinel as `"cancelled"` is (the job's `Result<Installed, String>` stays: t848, t949 and
  the window read it).
- **Why keep-first, and not "install beside and take the old one at the next start".** The folder that appeared
  is the same pinned build (the button is offered only while the pin's folder is absent), put there by another
  copy's verified download, by the fetch script, or by a person. Nothing better can stand in its place. A taker
  at the next start would need a second folder name, the search's order changed and the paths of t848, t867,
  t949 and t864 re-pinned; and the first words of 1047's verdict were withdrawn for it (A9 of the review: a
  library a process has loaded stays mapped until the process ends).
- **The button's rule is unchanged** — offered while `pin_present` is false, a fact taken when the window opened
  or last rescanned. That rule is how the removal was reachable at all.

## D2. The window says, and does not act (the kt-app checklist, items 16 and 34)

On `kept`:

- the facts are forgotten: the pin's folder is there, so **Download** is gone, as after any download, and the
  block "what Download will do" with it;
- the line of D3 stands in the error style (the person asked for a download and it was not installed over that
  folder; WHAT is in the way is said), and nothing is shown as installed: no "Installed into", no "SHA-256 …
  matches", and **Open folder** shows a loaded FFmpeg's folder, else the download root (the rule of
  ffmpeg-download-window-info's D5 for "nothing installed");
- **no rescan by the program.** The person reads, then presses **Rescan**: FFmpeg is used now, or after a restart
  when one was already loaded (the loaded set stays for the process; the next start finds the folder). A rescan
  by the program would replace the line with "FFmpeg 9 loaded from …" in the same frame, and the person would
  never learn that the folder they have was not their download. The price is one press, in a race;
- the mirrors tried are cleared: "Tried:" is the list of a failure;
- **the judge of the folder that appeared is Rescan** (the review's B2). The program looks in nothing by itself: the
  person's press runs the search, which judges that folder as any other — a whole download of the pin is loaded; a
  folder of the pin's name that is not a whole download is the loader's answer after the press (under "Not used:",
  with its reason), as any other folder is.

## D3. The words — one key, `ffmpeg.kept`, in the five catalogues

`{0}` is the pinned version. Every value is at most 160 characters (the catalogues' limit: a reordered Arabic
paragraph cannot be re-wrapped); the button is named by each catalogue's own word for **Rescan**; Arabic carries
its own punctuation. t125, t100, t128 and t171 hold them (the scenario "The new texts are in every catalog and
every font"). The key goes into the catalogues with the code (t125 fails a key nobody calls).

| catalogue | value | characters |
|---|---|---|
| en | `FFmpeg {0} appeared in the download folder meanwhile. That folder is kept and is used; this download is not. Press Rescan, or restart if FFmpeg is loaded.` | 154 |
| ru | `FFmpeg {0} появился в папке загрузок. Она сохранена и используется, скачанное — нет. Нажмите «Искать снова» или перезапустите программу, если FFmpeg загружен.` | 158 |
| es | `FFmpeg {0} apareció en la carpeta de descargas. Esa carpeta se conserva y se usa; esta descarga no. Pulsa «Buscar de nuevo» o reinicia si FFmpeg está cargado.` | 158 |
| zh-Hans | `下载期间下载文件夹里出现了 FFmpeg {0}。保留并使用的是该文件夹，而不是本次下载。点“重新查找”；若 FFmpeg 已加载，请重启程序。` | 72 |
| ar | `ظهر FFmpeg {0} في مجلد التنزيل أثناء التنزيل. هذا المجلد محفوظ ومستخدم، وليس هذا التنزيل. اضغط «إعادة البحث» أو أعد التشغيل إن كان FFmpeg محمّلًا.` | 146 |

The line says both things the review asked for (D4): which folder is kept and used, and that this download is not.

## D4. Two questions of the review (2026-12-17): the copy just downloaded, and the folder the next start takes

- **The copy just downloaded.** When the download answers `kept`, the partial folder — the DLLs this attempt
  fetched, checked against the pinned SHA-256 and unpacked — goes with its archive, as after any failed or cancelled
  attempt (the requirement: an attempt leaves no trace). It is not kept: it is the same pinned build as the folder that
  appeared; a second copy would need a second name, and no later Download would use it, because the button is gone while
  the pin's folder exists. It is not used: not by this process (nothing is installed, `installed` stays `None`) and not by
  the next start (below). A fresh download comes only if the person removes the appeared folder by hand — with every copy
  of the program closed — and presses Download again.
- **Which folder the next start takes.** The search's order (`kt-ffmpeg` `search.rs`, `plan`: the person's saved choice,
  `KINETREN_FFMPEG_DIR`, on Windows `ffmpeg\` next to the exe, then the download root's version folders newest first
  (`download_dirs`), PATH, the known places): the next start takes `<root>\9.0.2` — the folder that appeared, whole; the
  copy that was just downloaded no longer exists. Before the fix, on Windows, the refused removal left that folder
  half-emptied (the files no process had loaded were gone) and the next start took THAT: FFmpeg 9 still loaded, for its five
  DLLs had stayed, without the licence and without avdevice, avfilter and postproc. On Linux the old code removed the folder
  whole and renamed the fresh copy into its place, so the next start took the fresh copy.
- **The window says both** (rule 16): the kept line names the folder that is kept and used, says that this download is
  not, and names what to do (D3).
- **Row 1250 — the second member of the class in this file** (the review's B1). The owner lock of found-defects 1044
  is reusable here. There a folder a process may hold carries a lock its owner holds for the folder's life, and a
  taker (`sweep_untitled`) takes the folder only when the lock is free. For a download: an attempt holds a lock from
  its first byte to its end — one lock file beside its archive and its partial folder, locked by the attempt's
  process — and `remove_stale` takes another attempt's leftovers only when that lock is free. A live download that
  stands still keeps its files, whatever its age; a killed one's are taken at the next download, lock file and all.
  One fix for both members of the class. The orchestrator's word of 2026-12-17: one change, one class — it rides
  here (D5).

## D5. A download holds its files by an owner lock (found-defects 1250)

- **The lock file.** `.download-<pid>.lock` beside the attempt's archive (`.download-<pid>.7z`) and its partial folder
  (`.partial-<pid>`). `download_and_install` makes it and takes its lock (`attempt_lock`: opened, `try_lock`) after
  `remove_stale` ran and BEFORE the first byte, and holds it until the attempt ended — its archive gone, its partial
  folder gone. Then the handle goes, then the file does: Windows removes no file this process holds a handle of, and a
  sweep that finds the lock free finds nothing left to take.
- **The sweep goes by attempt** (`attempt_of`: the archive, the lock or the partial folder of `<pid>`). Another pid's
  three entries go together when both hold: (a) its lock is free — `lock_free` opens the lock file and tries the lock,
  letting its own go at once; a lock file that cannot be opened is not known to be free and counts as held; no lock
  file (an earlier Kinetren's leftover) counts as free; (b) its lock file was untouched for `STALE_AFTER` — the entry's
  own time where there is none. The age stays, with another job: it guards a download that just began (its lock file is
  made a moment before its first byte, so it is fresh). The lock guards one that stands still, however old: before, a
  download that waited on a network for ten minutes lost its files to another copy's download, and failed at its end on
  Linux or lost them silently on Windows.
- **A file system that gives no lock** (`attempt_lock` answers `None`): the download goes on, and the age rule alone
  stands over its files, as before.
- **What a person meets.** A copy whose download waits on a slow mirror for an hour finds its files there when the
  network returns. No word of the interface changes.
- **The test**, t4803 (`src/apps/kt-app/src/ffmpeg_setup.rs`). The other copy is the test itself in a child process
  (the test binary with `--exact` and an environment variable, as `alone.rs` runs a test in a process of its own): it
  holds the lock, says so, and stands until its parent's pipe closes. (1) the lock held, the files half an hour old: all
  three stay; (2) the copy gone: all three go together; (3) an attempt that began a moment ago: nothing goes; (4) this
  process's own files: never; (5) an earlier Kinetren's leftover, without a lock file: its own age decides, as before.
  Red on the code before at (1): the held attempt's archive went at the first sweep.
- **What only wine shows.** Windows' lock is the handle's (`LockFileEx`): the sweep's probe is refused by the child's
  handle and takes nothing; and the lock file is removed only after every handle of it closed — the sweep's own probe
  included.

## Class walk — "the program removes what another copy of the program may hold"

| Place | Today | Here |
|---|---|---|
| `download_and_install`, the rename step | removes `<root>/<version>` whole | keeps it; the outcome is `kept` (D1) |
| `remove_stale` | removes `.download-<pid>.7z` and `.partial-<pid>` of another pid untouched for ten minutes, on the rule "a live download writes continuously": a download that waits on the network for longer than that writes nothing — on Linux its files go and it fails at its end, on Windows the removal is refused in silence | found-defects 1250, fixed here: an attempt holds an owner lock from its first byte to its end, and the sweep takes another attempt's leftovers only when that lock is free (D5; t4803) |
| the earlier pin's folder (`8.1.2\`) | never removed or replaced (the requirement); "delete the folder to remove it" is the person's act, said before the click | unchanged |
| this attempt's own archive and partial folder | removed by the process itself after its fetch and its extraction ended, their writers dropped | unchanged; `kept` removes the partial the same way |
| kt-ffmpeg | removes no folder; its decode marks are temporary files of this process, removed after use | unchanged |
| the untitled cache folder's carry (found-defects 1044) | the handle goes first (`Folder::release_owner`) | unchanged: the other member of the class, fixed |
| `sweep_untitled` | opens and locks each file before the folder is removed | unchanged; not needed here, because nothing is removed |

## Rejected

- **Ask the system whether the attempt's pid still runs** (found-defects 1250's first way). Pids are reused: a new
  process with a killed download's number would be taken for the download. A lock asks the holder itself.
- **Take the old folder at the exit of the process.** A library this process loaded is mapped until the process
  ends, and another copy may hold the folder: there is no moment at the exit when the files are free.
- **A taker at the next start, as `sweep_untitled` does it.** Right for a folder that must go, wrong for the
  pin's own folder: the new download would need another name, and the search, the fetch script and four tests
  would follow it (D1).
- **A rescan by the program on `kept`.** It solves the rare case in one frame less and hides what happened
  (D2).

## Not verified

- Built and run on the host (2026-12-17, branch `follow-ups-s28`): t4802 and t4803 red on the old product hunks,
  green after; the tests of the window and the catalogues 15 of 15; the whole of kt-app 960 of 960.
- The refusal of the removal on Windows itself was never run: row 1047 is by reading. What only wine shows: the
  kept path under Windows' file rules (the partial folder and the lock file are removed only after their handles
  closed), and the lock as the handle's (D5) — the sweep's probe refused by the child's handle, the lock file gone
  only after every handle closed. The wine run is the orchestrator's; its red needs no refusal (the old code removed
  the folder wherever it could).
