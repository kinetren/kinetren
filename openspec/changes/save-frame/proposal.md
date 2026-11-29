# Proposal: save-frame

> DESIGN ONLY (spec session, 2026-11-20). Code starts on the owner's word after his answers to the
> questions at the end. Tests reserved: t4350–t4359.

## Why

The owner's channel (`docs/ktprompts/kkt-26.11.20-channel.txt`, `docs/user-feedback.md` 2026-11-20):

- 2026-10-31: "Суть в том что эти самые ролики сделаны в этом же редакторе..." — every video is made
  entirely inside Kinetren; a missing production tool is a feature of the program.
- 2026-11-20: "всё остальное - делай спеки", and every video exists as a Short and an extended version
  — each needs a cover picture (a 9:16 one for the Short, a 16:9 one for the video), and the guide and
  the site need stills of the program's results.

Today there is no command to save a frame. The program renders frames to pictures only for itself: the
welcome window's 320×180 project poster (`reel_preview::render_poster`, `welcome.rs` `write_poster`) and
the composition strips. Note F-EXP-011: every other editor's frame grab once came out at the PREVIEW's
size (VEGAS, Shotcut, Resolve capped by output scaling) — the trap to avoid.

## What Changes

- **Save frame as image**: the frame the preview shows is RENDERED by the export's own pass at the full
  size of what is shown (the version, the frame format, or the composition entered) — the same bytes a
  render writes at that moment — and saved as PNG (default) or JPEG.
- **Sizes**: full size, half size, and 1280×720 for a 16:9 picture larger than that (a common thumbnail
  size); any size of the same proportions from `kt-cli`.
- **Where**: the preview's right-click menu, File → Export → "Frame as image…", a key (Ctrl+Shift+E where
  the key style leaves it free), all three one command; `kt-cli frame`.
- **Name and overwrite**: `kt-<project>[-<version>][-<format>][-<marker>]-<time>.png` like render
  names; an existing file is asked about as the render asks (Replace / Choose another name).
- **No device, no frame**: as an export, the still is refused with no video device and says so.
- Nothing runs until pressed.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `export`: a still is a one-frame range of the export's video pass; PNG/JPEG encoding without a clock;
  `kt-cli frame`; the still's file name and overwrite question.
- `ui-reach`: the preview menu item, the File → Export item and the key reach one command.

## Impact

- kt-engine: `still` module — `render_still` (a one-frame range of the export's serial video pass) and
  `encode_still` (PNG/JPEG through the `image` crate, already in the dependency tree of kt-app; pure
  Rust, no FFmpeg, so the core rule holds).
- kt-app: the command `Cmd::SaveFrame` and its keys per style, the preview menu, File → Export, the job,
  the name, the overwrite question, the hint; i18n ×5.
- kt-cli: `frame <project.kt> <time_s> <out.png|.jpg> [--size WxH] [--format NAME] [--version NAME] [--force]`.
- Format: none. OTIO: nothing.
- Idle: nothing until pressed; the job opens its own sources and closes them.

## Questions to the owner

(Q90, Q91 of `docs/owner-checks.md`: Q1, Q2 below; re-read 2026-11-29.)

**Q1. Should a saved frame also land in the project's bin?** Your words: the videos are made "в этом же
редакторе". Today nothing is saved; a frozen moment inside the edit is already possible without a file —
an event at speed 0 holds its frame and keeps its effects live (R.57).
- (a) **Only the file** (*recommended*): you get the picture on disk for the cover or the guide; the bin
  does not grow with every cover try. If you want the picture in the edit, you drop the file in.
- (b) **The file and a picture card in the bin** (Premiere's "Import into project", Kdenlive's "Extract
  frame to project"), by a second menu item "Save frame and add to bin". Costs one more item in two
  menus; a freeze made this way no longer follows later edits of that moment.

**Q2. What does the picture hold where nothing covers the frame?** Today a render writes black there
(a video file has no transparency).
- (a) **Black, as in the render** (*recommended*): the picture is exactly what a viewer of the video sees;
  covers on video sites are shown without transparency anyway.
- (b) **Transparent in PNG** (JPEG stays black): a title or a plate saved this way can be laid over
  other pictures in the guide or the site. The saved PNG then differs from the rendered frame where the
  frame is empty, and a mistake (an uncovered corner) becomes invisible on a white page.
