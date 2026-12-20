# Proposal

## Why

Found-defects 1047 (the walk of win-paths-folders, 2026-12-15; its reach read again on 2026-12-17). In the
FFmpeg window (View → FFmpeg…), a Download that ends after the folder of its own version appeared in the
download folder removes that folder before it renames the new one there. On Windows the removal is refused
while a copy of the program has the DLLs of that folder loaded (they stay mapped until that copy ends), and
it may already have taken the files no process loads (avdevice, avfilter, postproc, the licence); the rename
then fails on the folder that stayed, and the window says only the system's words. The button is offered only
while the pinned folder is absent, so the removal is reached when the folder appeared after the window's fact
was taken: two copies of the program downloading at once, the fetch script, or a person. It is the class of
found-defects 1044 — a removal that meets a handle.

## What Changes

- **The download removes no version folder.** When the folder of the pin's name is there at the moment the
  unpacking ends, it stays whole: the temporary folder goes, nothing is installed, and the download answers
  "kept".
- **The window says what is in the way and what to do** (the kt-app checklist, items 16 and 34): one line in
  the error style — "FFmpeg 9.0.2 appeared in the download folder meanwhile. That folder is kept and is used;
  this download is not. Press Rescan, or restart if FFmpeg is loaded." — with no "Installed into" block and
  the Download button gone, as after any download. The program does not rescan by itself: the person reads,
  then acts. One catalogue key, in the five catalogues.
- **Specs:** `media-index`'s Download requirement gains the rule and its scenario; `ui-reach`'s "The FFmpeg
  window tells what the download does, how fast, and where it went" gains a third "after" with its scenario.
- **Fixed here as the class's second member (found-defects 1250):** `remove_stale` took the files of another
  copy's download that stood still for ten minutes. A download now holds an owner lock from its first byte to
  its end — the lock of found-defects 1044, reused — and another copy's sweep takes a leftover only when that
  lock is free.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `media-index`: the requirement "Downloading the pinned FFmpeg build from inside the program (Windows)" — the
  final name's folder is never removed or replaced by the program; a scenario of the folder that appeared
  meanwhile (t4802); a download's temporary files are held by an owner lock, and a scenario of the download
  that stands still (t4803).
- `ui-reach`: the requirement "The FFmpeg window tells what the download does, how fast, and where it went" —
  the window's line for a folder that appeared meanwhile, with its PATH (t4802).

## Impact

- `src/apps/kt-app/src/ffmpeg_setup.rs`: `download_and_install` (the rename step; the attempt's owner lock),
  `remove_stale` (by attempt, by the lock), the window's `poll` (the `kept` outcome); `disk_tests.rs` names the
  two new functions among the download's job. kt-ffmpeg is not touched: the folder that appeared is the pin's
  own folder, found by the search as any download is.
- The catalogues: one key, `ffmpeg.kept`, in `src/apps/kt-app/i18n/{en,ru,es,zh-Hans,ar}.toml` (the words are
  in design D3; t125, t100, t128 and t171 hold them).
- Tests: t4802 (`src/apps/kt-app/src/reach_tests.rs`) and t4803 (`src/apps/kt-app/src/ffmpeg_setup.rs`) are
  new; t848, t867, t949, t950–t953 stay as they are.
- `docs/found-defects.md`: rows 1047 and 1250 (open → fixed at the apply); row 1044's verdict names where its
  lock is reused; a line in What's new.
