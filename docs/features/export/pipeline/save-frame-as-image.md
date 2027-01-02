---
id: F-EXP-011
title: Save the current frame as a picture — the thumbnail from the edit itself
status: candidate
priority: B
cost: S
category: export/pipeline
editors: [premiere-26, resolve-21, fcp-12, vegas-pro-2026, shotcut-26.09, kdenlive-26.08]
we_have: partial
crates: [kt-engine, kt-app, kt-cli]
invariants: [5, 7, 11, 12]
ui_rules: [10, 13, 17, 19, 22, 23]
round: null
point: null
tests: []
depends_on: [F-PRJ-006, F-PRJ-001]
checked: 2026-11-20
---

# F-EXP-011 — Save the current frame as a picture — the thumbnail from the edit itself

## Essence

The frame under the playhead is written to a picture file — PNG or JPEG — at the full size of the
edit (or a chosen size). Its uses: the video's thumbnail (the owner's channel: every video and its
Short need a cover, `docs/ktprompts/kkt-26.11.20-channel.txt`), a still for documentation, a frame to
show in a bug report. The picture must be THE frame the render writes at that moment — not a
screenshot of the preview, which is scaled, overlaid with handles and maybe at a lower quality.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| Adobe Premiere | 26.x | Export Frame | a camera button under the Program Monitor (not on the bar by default — added through the button editor), Shift+E / Ctrl+Shift+E; a small dialog: name, format (JPEG, PNG, TIFF, …), path, a checkbox "Import into project"; the format last used is preselected |
| DaVinci Resolve | 21 | Grab Still → Export | a right click on the viewer → Grab Still puts the frame into the Gallery; from there right click → Export (DPX, TIFF, JPEG, PNG, …). Also "Export Current Frame as Still" on the viewer. The still's size is the timeline's resolution, capped by output scaling |
| Final Cut Pro | 12.3 | Save Current Frame | a Share destination, hidden by default — added in Settings → Destinations; File → Share → Save Current Frame, the file type in its Settings tab |
| VEGAS Pro | 2026.0 | Save Snapshot to File | a button on the preview toolbar; the size and quality FOLLOW THE PREVIEW SETTING — at Preview (Half) the file is half size; "Best (Full)" gives the project resolution |
| Shotcut | 26.9.27 | Export Frame | File → Export → Frame (Ctrl+Shift+E); for years it wrote the frame at the PREVIEW SCALING resolution, not the project's (forum thread 2023) |
| Kdenlive | 26.08 | Extract Frame / Extract Frame to Project | from the monitor's menu; the second variant adds the picture to the bin |

## The trick behind it

**1. The trap every editor fell into: the frame is taken from the PREVIEW, not rendered.** VEGAS's
snapshot follows the preview quality ("set preview to Best (Full) first" is the forum's standing
advice; a 2009 thread measured the file at 1280×720 and the clipboard copy at 1290×720 for the same
project, and HDV 1440×1080 in the clipboard against 1920×1080 in the file); Shotcut's Export Frame
wrote at the preview-scaling size until users asked for "native resolution instead of Preview Scaling
resolution"; Resolve's still is capped by the output scaling as well as the timeline size. The common
mechanism: the cheap path reuses what the viewer already composited, and the viewer is allowed to be
smaller, faster and different. The only honest source is the render path itself at the output size —
then the thumbnail is the frame the viewer of the video will see, byte for byte.

**2. The thumbnail is a deliverable, so it belongs next to the render, not in a screenshot tool.**
Premiere hides the button, FCP hides the destination: both treat it as a rare utility. For a channel
it is a deliverable of every video, PAIRED with the render — same name scheme, same overwrite
question, same "what is rendered: which version, which format". A 9:16 Short needs a vertical cover
and the long video a 16:9 one, so the frame is of the version and format being worked on.

## Pros

- The cover is made in the program, from the very edit (the owner's rule: everything for the
  channel is made inside Kinetren).
- The frame equals the render's frame — no surprise between what was approved and what is uploaded.
- With edit versions and frame formats, the long video's and the Short's covers come from the same
  place.

## Cons

- A rendered frame costs a composite at full size: on a heavy moment it takes as long as one export
  frame, not as long as a screenshot.
- A still needs the device the render needs: with no device it is refused, as an export is.
- A frame with motion blur or a transition mid-way may not be a good cover — the program does not
  choose for the person.

## What users say

> Don't forget to set preview to Best (Full) first before taking snapshot.
> — a moderator's advice, VEGAS forum, quoted in the search index on 2026-11-20 (the forum moved to
> forum.borisfx.com and the thread did not open), https://www.vegascreativesoftware.info/us/forum/poor-quality-of-snapshots--134749

> saving it as a file gave me the output size in square pixels instead of the project size.
> — minidv2dvd, VideoHelp forum, 14.07.2009, https://forum.videohelp.com/showthread.php?p=1894337

> I’m having an issue where exporting an image is being exported at the preview scaling resolution
> — John_K, Shotcut forum, 09.02.2023, https://forum.shotcut.org/t/export-frame-at-native-resolution-instead-of-preview-scaling-resolution/37651

> Timeline should be in the same resolution.
> — Ola Haldor voll, Creative COW (Resolve), 13.12.2011, https://creativecow.net/forums/thread/exporting-full-quality-resolution-stillsae/

## How it fits Kinotrain

CAPABILITY: openspec/specs/export/ — the design is change `save-frame` (2026-11-20).

- **No user command today.** The program renders frames to pictures only for itself: the welcome
  window's project poster (`render_poster` in `src/apps/kt-app/src/reel_preview.rs`, 320×180, written
  by `write_poster` in `src/apps/kt-app/src/welcome.rs` with the `image` crate's PNG) and the reel
  strip. Both use the offline side engine and may take the preview's held picture (`fit_poster`) —
  right for a poster, wrong for a deliverable (trick 1).
- **The render path gives one frame already.** `render_raw_video_range_with` in
  `src/libs/kt-engine/src/export.rs` composes RGBA frames by the one plan (`VideoRenderer::frame_plan`,
  invariant 7) on the export's `VideoGpuExec`, refuses with no device ("no video device"), composes an
  incomplete frame again before writing it; a one-frame range is the still. No wall clock (invariant 11).
- **Offline sources** (invariant 5): opened for the job, not shared, finite and cancellable — the
  export's and the poster's rule.
- **Entry points**: the preview's right-click menu (`preview_menu_ui` in `src/apps/kt-app/src/app.rs`),
  File → Export (beside "OTIO"), a key in `src/apps/kt-app/src/controls.rs` (`Cmd`), and
  `kt-cli frame` in `src/apps/kt-cli/src/main.rs` (the probe/preview/pause-scan argument style).
- Idle (invariant 12): nothing runs until pressed.

## Estimate

| What | Answer |
|---|---|
| Scope | S — one stage: a still function over the export pass, the encoder, three entry points, the CLI |
| Format | none (the project file does not change) |
| Depends on | F-PRJ-006 and F-PRJ-001 only for WHICH raster — the still takes the shown target from them when they exist |

## Verdict

Take it (owner, 2026-11-20: "everything else - do the specs", the channel's cover). The frame is rendered
by the export's own pass at the target size, never taken from the preview; PNG and JPEG; WebP not in
the first stage (the `image` crate encodes WebP lossless only, and the thumbnail platforms named take
JPEG and PNG). Design in `openspec/changes/save-frame/`.

## Sources

- https://forum.videohelp.com/showthread.php?p=1894337 (accessed 2026-11-20)
- https://forum.shotcut.org/t/export-frame-at-native-resolution-instead-of-preview-scaling-resolution/37651 (accessed 2026-11-20)
- https://creativecow.net/forums/thread/exporting-full-quality-resolution-stillsae/ (accessed 2026-11-20)
- https://www.vegascreativesoftware.info/us/forum/poor-quality-of-snapshots--134749 (search index 2026-11-20; redirects to forum.borisfx.com)
- https://helpx.adobe.com/premiere-pro/using/video/export-still-image-video.html (search index 2026-11-20; the page did not open from this environment)
- https://support.apple.com/guide/final-cut-pro/vered8cd32f6/mac (search index 2026-11-20)
- Code: `src/libs/kt-engine/src/export.rs`, `src/apps/kt-app/src/{reel_preview.rs,welcome.rs,app.rs,controls.rs}`, `src/apps/kt-cli/src/main.rs`.

What could not be verified: Premiere's exact shortcut per platform and the size its Export Frame
writes (Adobe help does not open from here); FCP's still size rule (Apple's guide does not state it).
