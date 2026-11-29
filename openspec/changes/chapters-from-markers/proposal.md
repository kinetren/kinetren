# Proposal: chapters-from-markers

> DESIGN ONLY (spec session, 2026-11-20). Code starts on the owner's word after his answers to the
> questions at the end. Tests reserved: t4360–t4369. Note F-EXP-012. Registry row:
> `kkt-26.11.20-channel-index.md` C7.

## Why

The owner is starting a YouTube channel whose videos are made entirely in Kinetren
(`docs/ktprompts/kkt-26.11.20-channel.txt`, 2026-10-31): "Суть в том что эти самые ролики сделаны в этом же
редакторе..."; each video exists twice — "типо короткие рилсы ютуба и расширенная версия ролика" (2026-11-20),
and "всё остальное - делай спеки". An extended tutorial is watched by chapters: "Intro", "Import", "The cut",
"Export". YouTube shows chapters only from a timestamp list in the video's description and ignores chapters inside
the file (F-EXP-012 trick 1); players (VLC, mpv, QuickTime, TVs) read the file's chapters.

Today (read on `17b2e017`): markers carry a name and, since marker-notes, a multi-line note
(`src/libs/kt-model/src/project.rs` `Marker`, What's new kt26.11 "Markers carry notes"); nothing turns them into
chapters. The muxer writes only `title` and `comment` metadata (`src/libs/kt-ffmpeg/src/muxer_impl.rs` ~683); no
chapter list can be copied; the person types timestamps by hand and learns from YouTube's silence that one chapter
was shorter than 10 seconds.

## What Changes

- **Chapter markers** (Q1): a marker becomes a chapter by a choice in its right-click menu ("Chapter", a check
  item); a chapter marker is drawn with its own flag on the ruler; its name is the chapter's title. Moving,
  copying, pasting and undo carry the choice.
- **The chapter list of a range**: chapter markers of the root timeline in the render range, shifted to the
  range's start; the chapter in effect at the range's start opens the file at 00:00; markers outside the range
  are dropped; each chapter ends where the next begins or at the range's end.
- **Chapters in the file**: the render writes the list into MP4, MOV and MKV through the loaded libavformat
  (`AVChapter` before the header; invariant 9/10); a render setting `chapters` (on by default, acts only when
  chapter markers exist); WebM as the test finds it (D4).
- **"Copy chapter list"**: YouTube's description form (`00:00 Intro`, one per line) on the clipboard, from the
  render window (the range it renders) and from a marker's right-click menu (the whole project or the region).
  The list is checked against YouTube's three rules — the first at 00:00, at least three, each at least 10 s —
  and each break is named with its chapter and time; nothing is moved or added by itself. A missing chapter at
  the start offers "Add a chapter marker at the start", a gesture.
- **kt-cli**: `kt-cli chapters <project.kt>` prints the list and the findings; `export --set chapters=off`.

## Capabilities

### Modified Capabilities

- `export`: chapters in the output file; the chapter list of the render range and its rule check; kt-cli.
- `project-format`: the marker's chapter flag raises the file by content; OTIO carries it in `metadata["kt"]`.
- `ui-reach`: the marker menu's "Chapter", the chapter flag drawing, "Copy chapter list", the render window line.

## Impact

- kt-model: `Marker.chapter: bool`; `Command::SetMarkerChapter { at, on }`; `chapters::list(project, range)` and
  `chapters::youtube_text`, findings; `has_chapter_markers()`; the format version by content.
- kt-ffmpeg: `OutputFormat.chapters: Vec<OutChapter { start, end, title }>` (ticks relative to the file start);
  `av_mallocz` in the required table (present in libavutil 6–9); chapters set on the format context before
  `avformat_write_header`; `OutputProbe.chapters` read back.
- kt-engine: the export builds the list for its range into `format.chapters` (`chapters` key of the text form).
- kt-app: the marker menu item, the flag drawing, the render window's Chapters line and Copy button, findings,
  the "Add a chapter marker at the start" action, i18n ×5.
- kt-otio: `metadata["kt"]["chapter"] = true` on the marker, read back.
- kt-cli: the `chapters` subcommand.
- Format: the next free `.kt` version by content (`has_chapter_markers()`); the plain reader refuses such a file
  in an older build; no import-door fix (older files have no flag). A "What OTIO export loses" row (design).
- Idle: a chapter marker draws like a marker; the list is built when the render window opens or Copy is pressed.

## Questions to the owner

(Q89 of `docs/owner-checks.md`; re-read 2026-11-29.)

**Q1. Which markers become chapters?** Your words: each video is "расширенная версия ролика" for YouTube; the
chapter list must come from the timeline. Today a marker has a name and a note; the program itself will also put
markers on the timeline (the planned picture check's "check: black", the planned subtitles' "pause" and
"filler"), and your own markers mark cuts and sync points.
- (a) **A marker is a chapter when you tick "Chapter" in its right-click menu; a chapter marker has its own flag on
  the ruler** (*recommended*: only what you chose reaches the viewer's list; one click per chapter; Premiere and
  Final Cut Pro work this way). Costs a new field in the project file (the version moves for projects that use it).
- (b) Every marker with a name is a chapter: nothing to tick, but every named working marker — "cut here", a sync
  point, the program's "pause" markers — appears in the viewer's chapter list unless you delete or rename it
  before the render (Shotcut and Kdenlive work this way).
- (c) Markers of one colour you choose in the render window are chapters (Resolve): our markers have no colour you
  can set today (a colour only comes from foreign files), so a marker colour picker comes first.
