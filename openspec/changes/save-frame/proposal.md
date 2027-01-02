# Proposal: save-frame

> DESIGN ONLY (spec session, 2026-11-20). Code starts on the owner's word after his answers to the
> questions at the end. Tests reserved: t4350–t4359, t4392–t4394.

## Why

The owner's channel (`docs/ktprompts/kkt-26.11.20-channel.txt`, `docs/user-feedback.md` 2026-11-20):

- 2026-10-31: "The point is that these very videos are made in this same editor..." — every video is made
  entirely inside Kinetren; a missing production tool is a feature of the program.
- 2026-11-20: "everything else - make the specs", and every video exists as a Short and an extended version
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
- Format: a still card's origin (`still_of`, D13) by content. OTIO: the origin in `metadata["kt"]`.
- Idle: nothing until pressed; the job opens its own sources and closes them.

## The owner's answers (2026-11-30, `docs/ktprompts/kkt-26.11.30.txt`)

- Q90, line 25, whole: "item 2. but I dislike the dumbness that it will not follow; can one not make an _additional_ option
  of synchronization? like you take a freeze frame and somehow say that it needs to be taken with synchronization if anything. and one can set an automatic
  synchronization and one can set a manual one, like clicking somewhere. and there is also the classic freeze frame without synchronization. only without
  piling up in the ui." — row G20: design D9 (revision 2026-11-30).
- Q91, line 26, whole: "Black, as in the render (rec.)" — option (a), row G21.
