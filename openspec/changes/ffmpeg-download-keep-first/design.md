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
- the mirrors tried are cleared: "Tried:" is the list of a failure.

## D3. The words — one key, `ffmpeg.kept`, in the five catalogues

`{0}` is the pinned version. Every value is at most 160 characters (the catalogues' limit: a reordered Arabic
paragraph cannot be re-wrapped); the button is named by each catalogue's own word for **Rescan**; Arabic carries
its own punctuation. t125, t100, t128 and t171 hold them (the scenario "The new texts are in every catalog and
every font"). The key goes into the catalogues with the code (t125 fails a key nobody calls).

| catalogue | value | characters |
|---|---|---|
| en | `FFmpeg {0} appeared in the download folder during the download; that folder is kept as it is. Press Rescan to use it, or restart if FFmpeg is already loaded.` | 157 |
| ru | `FFmpeg {0} появился в папке загрузок при скачивании; папка сохранена как есть. Нажмите «Искать снова» или перезапустите программу, если FFmpeg уже загружен.` | 156 |
| es | `FFmpeg {0} apareció en la carpeta de descargas durante la descarga; esa carpeta se conserva. Pulsa «Buscar de nuevo» o reinicia si FFmpeg ya está cargado.` | 154 |
| zh-Hans | `下载期间下载文件夹里出现了 FFmpeg {0}；该文件夹保持原样。点“重新查找”使用它；若 FFmpeg 已加载，请重启程序。` | 64 |
| ar | `ظهر FFmpeg {0} في مجلد التنزيل أثناء التنزيل؛ حُفظ هذا المجلد كما هو. اضغط «إعادة البحث» لتستخدمه، أو أعد التشغيل إن كان FFmpeg محمّلًا بالفعل.` | 143 |

## Class walk — "the program removes what another copy of the program may hold"

| Place | Today | Here |
|---|---|---|
| `download_and_install`, the rename step | removes `<root>/<version>` whole | keeps it; the outcome is `kept` (D1) |
| `remove_stale` | removes `.download-<pid>.7z` and `.partial-<pid>` of another pid untouched for ten minutes, on the rule "a live download writes continuously": a download that waits on the network for longer than that writes nothing — on Linux its files go and it fails at its end, on Windows the removal is refused in silence | not changed; found-defects 1250 (open): a fix asks the system whether that pid still runs, or each download holds an owner lock as the untitled cache folder does |
| the earlier pin's folder (`8.1.2\`) | never removed or replaced (the requirement); "delete the folder to remove it" is the person's act, said before the click | unchanged |
| this attempt's own archive and partial folder | removed by the process itself after its fetch and its extraction ended, their writers dropped | unchanged; `kept` removes the partial the same way |
| kt-ffmpeg | removes no folder; its decode marks are temporary files of this process, removed after use | unchanged |
| the untitled cache folder's carry (found-defects 1044) | the handle goes first (`Folder::release_owner`) | unchanged: the other member of the class, fixed |
| `sweep_untitled` | opens and locks each file before the folder is removed | unchanged; not needed here, because nothing is removed |

## Rejected

- **Take the old folder at the exit of the process.** A library this process loaded is mapped until the process
  ends, and another copy may hold the folder: there is no moment at the exit when the files are free.
- **A taker at the next start, as `sweep_untitled` does it.** Right for a folder that must go, wrong for the
  pin's own folder: the new download would need another name, and the search, the fetch script and four tests
  would follow it (D1).
- **A rescan by the program on `kept`.** It solves the rare case in one frame less and hides what happened
  (D2).

## Not verified

- Nothing is built: the change was written in a window without builds (2026-12-17). The red of t4802 on the old
  code is the apply phase's.
- The refusal of the removal on Windows was never run: row 1047 is by reading. The wine job will run t4802,
  whose red needs no refusal (the old code removes the folder wherever it can).
