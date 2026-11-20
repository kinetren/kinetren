---
id: F-EXP-010
title: Chapters from markers — in the file and as the description list a video site reads
status: candidate
priority: B
cost: M
category: export/pipeline
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26, kdenlive-26.08, shotcut-26.09]
we_have: no
crates: [kt-model, kt-ffmpeg, kt-media, kt-engine, kt-app, kt-cli, kt-otio]
invariants: [9, 10, 11, 12]
ui_rules: [13, 16, 17, 20, 21]
round: null
point: null
tests: []
depends_on: [F-EXP-006]
checked: 2026-11-20
---

# F-EXP-010 — Chapters from markers — in the file and as the description list a video site reads

## Essence

A long video is watched in pieces: a viewer jumps to "Export" or skips the "Intro". Two different things
carry those pieces. A player (VLC, mpv, QuickTime, a TV) reads CHAPTERS written into the container — MP4/MOV
chapter tracks, Matroska `Chapters`. A video site reads neither: YouTube builds its chapters from a list of
timestamps typed into the video's DESCRIPTION. An editor that has markers on the timeline already holds both:
each chapter is a moment and a title. The owner's channel (`docs/ktprompts/kkt-26.11.20-channel.txt`) needs the
second form for every long video and has no tool for either.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026.0 | markers and regions | markers can be listed and exported as a text/CSV (Edit Details), and DVD Architect reads them as chapters; no MP4 chapter writing and no description list [NOT VERIFIED live] |
| Adobe Premiere | 26.x | a Chapter Marker TYPE (Comment / Chapter / Segmentation / Web Link) | chapter markers go into QuickTime (MOV) exports; H.264 MP4 does not carry them — a Community Expert, 16.02.2023: "PR will NOT embed markers in H.264 files"; File → Export → Markers writes a text list to paste by hand |
| DaVinci Resolve | 21 | "Chapters from Markers" on the Deliver page | MP4 or QuickTime; the person picks ONE marker COLOUR in a drop-down, and only markers of that colour become chapters (third-party guides; a Blackmagic forum thread reports a MOV that sometimes gets the chapters and sometimes not, 19.1.4) [NOT VERIFIED against the manual] |
| Final Cut Pro | 13.0 (guide) | a Chapter Marker — a marker TYPE, orange | "To change the marker to a chapter marker, double-click it"; a thumbnail pin "appears 11 frames after the chapter marker" and picks the poster frame; chapters are written into shared files and read by QuickTime Player, iPhone, Apple TV, DVD/Blu-ray players (Apple guide) |
| After Effects | 26.x | composition markers | not an output path for chapters; markers carry cue points for Flash-era formats only [NOT VERIFIED live] |
| Kdenlive | 26.08 | guides with categories | "Add option to export guides as FFmpeg chapter file" (commit 2023-07-28, Kdenlive 23.08, bug 451936): the person then muxes it with the ffmpeg command line; no chapters in the render itself |
| Shotcut | 26.9 | markers | File → Export → Markers as Chapters writes a `.txt` to "copy, and paste into the YouTube description" (Shotcut's own forum answer, 02.02.2024); no chapters in the rendered file |

## The trick behind it

**1. Two consumers, two forms, and a video site reads the one that is NOT in the file.** Every editor that
writes container chapters (Premiere into MOV, Resolve, FCP) leaves the YouTube viewer without chapters: the
Apple discussion of 04.10.2025 — "YT and Google Drive don't seem to support embedded chapter markers", and the
reply sends the person to the description. Every editor that writes the description list (Shotcut, Kdenlive's
text export) leaves the file without chapters. The cheap complete answer writes BOTH from one source: the
markers.

**2. The description form has rules, and a list that breaks one is silently ignored.** YouTube's help (read
2026-11-20): "Make sure that the first timestamp you list starts with 00:00", at least three timestamps "listed
in ascending order", and "The minimum length for video chapters is 10 seconds". A list that breaks any rule
does not give fewer chapters — it gives none, and the site says nothing. None of the tools above checks the
rules; Shotcut's answer names no rule at all.

**3. Which markers are chapters is the real design question.** A timeline's markers are mostly NOT chapters:
"cut here", a sync point, a note to a colleague, a pause found by analysis. Premiere and FCP solve it by a
marker TYPE; Resolve by a COLOUR chosen at delivery; Shotcut and Kdenlive by taking every marker or guide (and
the person deletes the noise from the text by hand). Ours already has markers made by the program itself
(change `picture-check` plans "check: black" range markers, `subtitles-and-text-editing` plans "pause" and
"filler" ones): "every marker" would put them into the viewer's chapter list.

**4. A region render shifts every chapter, and the first one must still be at zero.** A file made from a range
starts its clock at the range's start; markers outside fall away, the rest move back by the range's start, and
the chapter in effect at the range's start is the one the file opens with — at 00:00.

## Pros

- One source (the markers) for both the player and the site; nothing typed twice, nothing drifts after a
  re-cut: markers move with the edit.
- The rules are checkable before upload: the program knows the lengths exactly.
- Container chapters cost nothing at render: a few dozen bytes in the header.

## Cons

- A chapter flag on markers is a new project field: the file format version moves for projects that use it.
- MP4 chapters are written by libavformat as a QuickTime text track plus a Nero `chpl` atom; some players read
  one form, some the other, and a site ignores both.
- The description list depends on rules a site can change without notice; the check must say which rule it
  holds the list to.

## What users say

> The problem is that PR will NOT embed markers in H.264 files.
> — Stan Jones (Community Expert), 16.02.2023, https://community.adobe.com/questions-729/possible-to-embed-chapter-markers-into-h264-1398450

> YT and Google Drive don't seem to support embedded chapter markers.
> — BenB, 04.10.2025, https://discussions.apple.com/thread/256156030

> As far as I know, there is currently no way to render the final movie with guides as chapters.
> — mau, 26.03.2022, https://bugs.kde.org/show_bug.cgi?id=451936

The owner, `docs/ktprompts/kkt-26.11.20-channel.txt`: every video exists as a short reel and an extended version
("типо короткие рилсы ютуба и расширенная версия ролика"); "всё остальное - делай спеки".

## How it fits Kinotrain

### What already exists

- Markers with a name and a note (`src/libs/kt-model/src/project.rs` `Marker`; marker-notes, format 5); the
  marker's right-click menu in `src/apps/kt-app/src/timeline.rs` ("Note…", "Delete marker").
- The in-process muxer (`src/libs/kt-ffmpeg/src/muxer_impl.rs`): file metadata (`title`, `comment`) set on the
  format context before `avformat_write_header`; the output probe `probe_output` reads them back.
- The render range (whole project or the region) in `src/apps/kt-app/src/render_dialog.rs`.
- OTIO markers carry the note as `comment` and keep foreign `metadata` (`src/libs/kt-otio/src/convert.rs`).

### What is missing

- A way to say which markers are chapters; chapters in the muxer; the description list and its rule check.

### What hinders

- Invariant 9/10: chapters must be written by the loaded libavformat (no external `ffmpeg`, no metadata file),
  with allocation through libavutil so `avformat_free_context` can free them.
- Invariant 11: chapter bytes come from the model only (no wall clock, stable ids).

### Which invariants it touches

- **9, 10** — in-process, through the run-time FFmpeg; **11** — the same chapters, the same bytes; **12** — a
  chapter marker draws like any marker, nothing at rest.
- UI rules 13 (no new strip), 16 (a rule broken is an error naming the chapter), 17 (menu and gesture make the
  same chapter), 20 (nothing is moved or added by itself), 21 (the industry name "Chapter").
- CAPABILITY: openspec/specs/export/

## Estimate

| What | Answer |
|---|---|
| Scope | M — the marker flag and its UI; the muxer and the description list |
| Where | kt-model (flag, command, format), kt-ffmpeg (chapters before the header, probe), kt-engine (export option), kt-app (menu, render window, copy), kt-cli, kt-otio (metadata) |
| Project format | yes, by content: a project with a chapter marker takes the next free version |
| Tests | t4150–t4159 (`openspec/changes/chapters-from-markers`) |
| Depends on | F-EXP-006 (render settings) |
| Breaks compatibility | no: a project without chapters keeps its bytes |

## Verdict

Take it, designed in `openspec/changes/chapters-from-markers/`: a marker becomes a chapter by a choice (the owner
picks the form — a marker kind as Premiere/FCP, or every named marker), the render writes the chapters of its
range into MP4/MOV/MKV through libavformat, and "Copy chapter list" puts YouTube's description form on the
clipboard after checking its three rules and naming what breaks them. Shorts carry no chapters; with the future
`edit-versions` the chapters belong to the long cut.

## Sources

- YouTube Help, "Video chapters": https://support.google.com/youtube/answer/9884579 (read 2026-11-20)
- Final Cut Pro User Guide 13.0, chapter markers: https://support.apple.com/guide/final-cut-pro/verc9cacc031/mac (read 2026-11-20)
- Adobe Community, "Possible to embed Chapter Markers into H264 ?": https://community.adobe.com/questions-729/possible-to-embed-chapter-markers-into-h264-1398450 (read 2026-11-20)
- Apple Community, "How to keep FCP chapter markers when video is uploaded?": https://discussions.apple.com/thread/256156030 (read 2026-11-20)
- KDE bug 451936 "Rendering with chapters", fixed in 23.08: https://bugs.kde.org/show_bug.cgi?id=451936 (read 2026-11-20)
- Shotcut forum, "Create chapters in clip like youtube": https://forum.shotcut.org/t/create-chapters-in-clip-like-youtube/42810 (read 2026-11-20)
- Resolve "Chapters from Markers": third-party guides found by search (premiumbeat.com, mediazilla support); the
  Blackmagic forum refuses this environment (HTTP 403) [NOT VERIFIED against the manual]
- FFmpeg 8 headers vendored in `src/libs/kt-ffmpeg/vendor/ffmpeg-8/include/libavformat/avformat.h`: `AVChapter`
  (id, time_base, start, end, metadata) and "nb_chapters should normally be initialized before write_header"
