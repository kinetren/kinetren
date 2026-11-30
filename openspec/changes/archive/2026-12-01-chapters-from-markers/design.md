# Design: chapters-from-markers

> DESIGN ONLY, revision 1 (2026-11-20), base `17b2e017`. Q1 in `proposal.md`; the default follows the
> recommended option (a).

## Context

Read on `17b2e017`:

- **Markers** (`src/libs/kt-model/src/project.rs` `Marker { t, duration, name, color, note }`): identity by `t`
  (`normalize` dedups by tick); a range marker's name shares one namespace with areas (`SetMarkerName` refuses a
  taken name only for RANGE markers; point marker names may repeat); `color` only round-trips foreign OTIO files
  ("the UI draws in its own style") — no command sets it; `note` raised the file to format 5
  (`PROJECT_FILE_VERSION_NOTES`).
- **Commands**: `AddMarker`, `RemoveMarker`, `SetMarkerName`, `SetMarkerNote`, `MoveMarker` (`Marker { t: to,
  ..moved }` — fields ride along), `SetMarkerDuration` (`model.rs` ~1951–1994, 2635–2660).
- **The marker's right-click menu** (`src/apps/kt-app/src/timeline.rs` ~7070): "Note…", "Delete marker"; names are
  drawn on the time caption row (rule 13).
- **The render range** (`render_dialog.rs`): the region unless "whole project"; the export renders the ROOT
  document even when the person stands inside a composition (`render_dialog.rs` ~774); kt-cli has no region
  (export spec "Render range — up to the edit length; the region is GUI-only").
- **The muxer** (`src/libs/kt-ffmpeg/src/muxer_impl.rs`): `OutputFormat { …, title, comment }` set with
  `av_dict_set` on `(*fmt).metadata` before `avformat_write_header`; Matroska/WebM written with
  `AVFMT_FLAG_BITEXACT` (t2805); `probe_output` (the tests' reader) reads `title`/`comment` back. The vendored
  headers of every major (6–9) carry `AVChapter { id: int64, time_base, start, end, metadata }`,
  `AVFormatContext.chapters/nb_chapters` ("nb_chapters should normally be initialized before write_header") and
  `av_mallocz`.
- **OTIO** (`src/libs/kt-otio/src/convert.rs` ~232): our markers → `Marker.2` on the root stack with `comment` =
  the note and the foreign `metadata` kept.
- **YouTube's rules** (Help "Video chapters", read 2026-11-20): "Make sure that the first timestamp you list
  starts with 00:00"; at least three timestamps "listed in ascending order"; "The minimum length for video
  chapters is 10 seconds". The page names no timestamp format and says nothing of Shorts.

## Goals / Non-Goals

**Goals:** one source (markers) for the file's chapters and the description list; the rules checked and every
break named; region renders correct; deterministic bytes; a project without chapters unchanged.

**Non-Goals:** chapter thumbnails (FCP's pin — YouTube picks its own); uploading or editing a YouTube description
(no network work); reading the chapters of imported source files (D10, noted); DVD/Blu-ray menus.

## D1. A marker of kind Chapter (Q1 a, revision 2026-11-30)

A chapter is a marker of `MarkerKind::Chapter` (change `marker-kinds`, the owner's G5 and G18). The marker's menu "Kind › Chapter"
(`SetMarkerKind`) makes one, one undo step. Both point and range markers may be chapters; a chapter starts at the marker's `t` (a
range marker's length is not the chapter's end — chapters tile the time). Moves, copy and paste carry the kind because they clone
the marker. The pennant drawing and the Show menu are `marker-kinds`' D3. The former design's boolean `Marker.chapter` and its
command do not exist.

Built (2026-11-30): `marker-kinds` landed first and already carries the kind, its menu item (Kind › Chapter), its pennant,
the format version by content (`has_marker_kinds`, format 12) and the OTIO door (`metadata["kt"]["kind"]`, t4401): D7
needs nothing more and its tests t4365/t4366 are not taken (the numbers return to the block). One path lost the kind:
`ops::paste_block` re-made a marker by `AddMarker` + name + note, so a pasted chapter came in as Mine; it now sends
`SetMarkerKind` for a person's kinds (Chapter, Section) and leaves a program's kind (Check, Speech) as Mine, since a
paste is not a run of a check (t4360).

## D2. The chapter list of a range (kt-model, pure)

```text
chapters::list(project: &Project, r0: Tick, r1: Tick) -> ChapterList
ChapterList { items: Vec<Chapter { start: Tick, end: Tick, title: String, marker: Tick }>, findings: Vec<Finding> }
```

- Chapter markers of the ROOT timeline, by `t` (markers of compositions are not chapters: the render renders the
  root document).
- The last chapter marker with `t ≤ r0` opens the list at `start = 0` (the chapter in effect at the range's start);
  those with `r0 < t < r1` follow at `t − r0`; markers at or after `r1` are dropped.
- `end` = the next item's start, the last one's = `r1 − r0`.
- Title = the marker's name; an empty name gives "Chapter N" (its 1-based place) and a finding `Untitled`.
- Pure and O(markers); the same list for the render window, the clipboard, the muxer and kt-cli (rule 17).

## D3. YouTube's form and its rules

`chapters::youtube_text(&ChapterList) -> String`: one line per chapter, `"<time> <title>"`, LF line ends, UTF-8.
Time = the chapter's start floored to whole seconds; `mm:ss` (`00:00`) when the range is shorter than an hour,
`h:mm:ss` for every line otherwise (the first line `0:00:00`) — the help's own example form starts "00:00".
Findings, each naming the chapter and its time (rule 16), computed on the WRITTEN whole seconds (what the site
sees):
- `NoChapterAtStart { first }` — no chapter marker at or before the range's start; the list starts at `first`.
- `TooFew(n)` — fewer than three chapters.
- `TooShort { title, at, secs }` — a chapter shorter than 10 s (two markers within one second are both too short).
- `Untitled { n, at }`.

The list is produced even with findings (the person may want it for another site); the window shows the findings
in the error style above the button with the line "YouTube will not show chapters until these are fixed". Nothing
is moved, merged or added by itself (rule 20). For `NoChapterAtStart` the window offers "Add a chapter marker at the
start" (an `AddMarker` + `SetMarkerKind(Chapter)` at `r0` named "Intro", one undo step — a gesture). The rules live in
one table `chapters::YOUTUBE_RULES` with the help page's address and the read date: when the site changes them, one
place changes.

## D4. Chapters in the file (kt-ffmpeg, invariant 9/10)

`OutputFormat.chapters: Vec<OutChapter { start: i64, end: i64, title: String }>` in ticks from the file's start;
empty = nothing written (the former bytes). Before `avformat_write_header`:
`(*fmt).chapters = av_mallocz(n × ptr)`, each `av_mallocz(sizeof AVChapter)` with `id = i + 1` (non-zero, stable —
Matroska's chapter UIDs come from it under BITEXACT), `time_base = 1/90000`, `start`, `end`, `metadata["title"]` by
`av_dict_set`; `nb_chapters = n`. `avformat_free_context` frees them (allocated by libavutil, so no Rust allocator
crosses the boundary). `av_mallocz` joins the REQUIRED table (`api.rs`): it exists in every libavutil 6–9 (checked
in the vendored `mem.h`), so no hardware-style optional table is needed (kt-ffmpeg CLAUDE.md).

What each container gets (to be confirmed by t4363 reading the file back on every major the CI builds):
- **MP4** — libavformat's mov muxer writes a QuickTime chapter text track and a Nero `chpl` atom; QuickTime/Apple
  players read the first, VLC/mpv either. The extra text track is written only when chapters exist.
- **MOV** — the chapter text track.
- **MKV** — the `Chapters` element; deterministic with BITEXACT and our ids.
- **WebM** — if libavformat keeps chapters in WebM the test pins it; if it drops them the render window says "WebM
  keeps no chapters" in the Chapters line and the list can still be copied.

`probe_output` gains `chapters: Vec<(start_s, end_s, title)>` for the tests.

Built (2026-11-30): MP4, MOV, MKV and WebM all carry the chapters read back by our own reader, two runs byte-equal,
`chapters=off` and a project without chapter markers the former bytes (t4363 on this machine's FFmpeg; a container
whose encoder this FFmpeg lacks is skipped and said). WebM keeps them, so the render window names no container. In MP4 and MOV libavformat's mov muxer writes the
chapters twice: as a QuickTime chapter TEXT TRACK (one more stream, a `text` data track that is not default, named by
the video track's `tref`/`chap`), which QuickTime and Apple players read, and in MP4 also as a Nero `chpl` atom, which
VLC and mpv read; a player that lists streams may show the text track as a data stream, none plays it as subtitles. A
file without chapters has neither (the former bytes, t4363). Read on this machine's FFmpeg with `ffprobe` and the
atoms of a two-chapter MP4 (2026-12-01). The
setting's text writes `chapters=off` only when off: every former preset reads and writes as before.
`ExportStats.chapters` counts what the file got; `export::out_chapters` is the one call the muxer config and the render
window share. The render setting `chapters=on|off`
(text form key, default on — rule 4; it acts only when the range has chapter markers).

## D5. The render window and the menus

- The render settings' File group gains one line (rule 13, not a new section): "Chapters: 7 from markers ·
  [✓] in the file · Copy chapter list", with the findings below it in the error style when any; disabled with
  "no chapter markers in this range" when the list is empty.
- The finished render's summary: "Chapters: 7 written" and the same Copy button (the list of the range rendered).
- The marker's right-click menu: "Chapter" (a check item) and "Copy chapter list" (the region if one is set, else
  the whole project — the item says which: "Copy chapter list (region)" / "(whole project)", rule 18).
- Copy puts the text on the clipboard and the status hint says "Chapter list copied: 7 chapters" (rule 10).
- Rule 17: the menu, the render window and kt-cli all call `chapters::list` and `youtube_text`.

## D6. kt-cli

`kt-cli chapters <project.kt>` prints the YouTube text on stdout and each finding on stderr, exit 0 (findings are
not errors of the tool). `kt-cli export` writes the chapters of the whole project (kt-cli has no region) unless
`--set chapters=off`.

## D7. Project format and the doors

- `.kt`: `chapter` raises the file to the next free version by content (`has_chapter_markers()` in
  `version_for`, ordered as the existing chain); a project without chapter markers is byte-identical. An older
  build refuses it naming the version (as notes did, format 5) — it would otherwise drop the flags on save. The
  import door needs no fix: no older file carries the flag.
- OTIO: the export writes `metadata["kt"] = { "chapter": true }` on the `Marker.2`, merged with the foreign
  metadata the marker keeps; the import reads it back. Row for "What OTIO export loses" (the parent copies it):

  | planned: chapters-from-markers (design 2026-11-20) | Chapter markers (a marker's `chapter` flag: the marker becomes a chapter of the rendered file and of the copied description list) | The marker is written as an ordinary `Marker.2`; the flag only in its `metadata["kt"]`; a foreign editor sees a plain marker and makes no chapter of it |

## D8. Interactions

- **edit-versions** (future, `kkt-26.11.20-channel-index.md` C8): two cuts of one project, the Short and the long
  version. Chapters belong to the cut whose timeline holds the chapter markers — the long one; the Short's cut has
  none, so its render writes none and its Copy is disabled. If edit-versions makes a version a region of another
  rather than its own timeline, D2's region rule gives the right list; this change needs nothing from it.
- **frame-format-variants**: all formats of one cut share the markers, so "render all formats" writes the same
  chapters in each file.
- **picture-check** ("check: …" range markers) and **subtitles-and-text-editing** ("pause", "filler"): their
  markers are not chapters under Q1 (a); under Q1 (b) they would be — the reason (a) is recommended.
- **loudness-norms** (built; it replaced the withdrawn `loudness-target`): none (the sound pass does not read markers).

## D9. Callers walk — every consumer of markers

- kt-model: `model.rs` commands (validation ~1951–1994, apply ~2635–2660), `ops.rs` block copy (~259), paste
  (~498–509), nest import report (~1896); `project.rs` `normalize`, `taken_names`, `has_marker_notes` (the new
  `has_chapter_markers` beside it), `Marker::at/named`; `demo.rs`.
- kt-app: `timeline.rs` (drawing on the ruler, the marker menu ~7070, the note editor ~5843–5926, drag/move), `app.rs`
  (navigation to the previous/next marker, 15 reads), `render_dialog.rs:710` (the file name from a matching range
  marker — unchanged), `morpher_editor.rs` (marker references for ranges — unchanged), `lessons.rs` (lesson
  markers — not chapters), `telemetry.rs:1992` (marker names never leave the machine — the flag is a bool, the
  guard holds).
- kt-otio: `convert.rs` (export ~232, import of `Marker.2`), `schema.rs` `Marker`.
- kt-cli: `showcase.rs` (builds markers — not chapters), the new `chapters` subcommand.
- Every place that clones a `Marker` carries the flag; every place that BUILDS one (`Marker::at`, `Marker::named`,
  OTIO import, paste of foreign blocks) starts it false — t4360 walks the copy, paste, move and undo paths.

## D10. Class walk — "a timeline fact the delivered file drops"

The mechanism: the edit holds a structure a viewer would use (where the parts begin, what they are called), and
the delivery path writes only picture and sound. Where it can act:

| Place | Today | Here |
|---|---|---|
| markers → chapters of the file | dropped | D4 |
| markers → the description list | typed by hand | D3 |
| marker notes | dropped | stay dropped: no container or site has a per-chapter description; a note is the editor's remark |
| project/region name → file metadata title | the file NAME takes the region's marker; `title` is a render field | unchanged (render-settings already offers `title`) |
| captions → subtitle stream / sidecar | change `subtitles-and-text-editing` | that change |
| frame formats → several files | change `frame-format-variants` | that change; chapters ride along (D8) |
| the exchange file (OTIO) | markers kept, no chapter notion | D7 metadata |
| imported files' own chapters (a screen recording with chapters, a podcast with chapters) | `FfmpegSource` does not read `nb_chapters`; the chapters are lost on import | NOT taken here: "chapters of a source as markers on drop" is a later item for the media bin, noted for F-EXP-012's next revision |
| a nested composition's markers | not chapters of the root render | by design (D2): a composition's parts are not the video's parts |
| kt-cli | no access to markers | D6 |

## D11. Idle

The flag draws as part of the existing marker paint (no new layer, no per-frame allocation — invariant 12). The
list is built when the render window opens and when a marker changes while it is open (O(markers)); Copy builds it
once. Nothing runs at rest; t2813 (the render window open at rest) is extended to a project with chapter markers.

## D12. What's new (planned line)

"Markers can be chapters: pick Kind › Chapter in a marker's menu, and the render writes chapters into MP4, MOV and MKV;
"Copy chapter list" gives the list for a YouTube description and says which chapter breaks YouTube's rules."

## Rejected

- **Writing chapters through a metadata file and the `ffmpeg` binary** (Kdenlive's route) — invariant 9.
- **Chapters in the trailer** — the mov muxer supports it, but the header form is the documented normal one and
  the list is known before the first frame.
- **Silently fixing the list** (moving a too-short chapter, inventing "Intro" at 00:00) — rule 20; the person sees
  the break and fixes the markers, or presses the offered action.
- **Sending the list to YouTube** — no account work in the program (F-COL notes: network features need a user
  account).
