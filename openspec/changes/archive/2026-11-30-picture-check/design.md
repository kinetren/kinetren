# Design: picture-check

> DESIGN ONLY, revision 2 (2026-11-30), base `de970e81`: Q72 a with marker kinds (G5), Q73 a with a switch per check in a Compliance
> section (G6). Revision 1 (2026-11-20).

> Re-read 2026-11-25 against `fc60a5d9`: `kt_fx::audio::findings::{Finder, SoundSpan}`, `ExportStats.spans` and `render_dialog::sound_findings` (a row moves the playhead) exist. D3 uses that list: one `Finding` row type for both, the
> picture's spans beside the sound's. D2's statistics live in kt-engine's writer thread where `Finder` is fed.

## Context

- Loudness: measured in the export pass, reported by the render window (export spec, "Loudness is measured in
  the export pass, without master gain").
- The export's readback ring (export-readback): every composite arrives as RGBA bytes on the compose thread, in
  frame order through the writer (`export_pipeline.rs`); nothing the writer emits may depend on timing.
- Placeholders for missing media, `Missing` plugin slots (plugins spec), the conform rule (R.62), frame hold
  and still images (R.67), signed speed with 0 (R.57).

## D1. The edit lint (kt-model, instant)

`lint::check(project) -> Vec<Finding { kind, span, clip, note }>` over `effective_clips` of the root (reels as
instances):
- **Flash**: a picture piece on any picture track whose duration < `flash_frames` (default 2) frames and whose
  neighbours on the same track abut it (a cut leftover). A deliberately short generator (a flash effect) is
  reported too — a note, not an error.
- **Gap**: spans of the project range where no picture event is active on any track (it renders black).
- **Missing**: events on a placeholder source; slots of a `Missing` plugin.
- **Bars**: a picture event whose rule is fit and whose source aspect differs from the raster by more than 1 %
  (bars on the sides or top), with the bar width.
Pure, deterministic, O(events) through the existing per-element indexes (builder-cost-guard).

## D2. Export statistics (kt-engine)

Per collected frame (integer Rec.709 luma over every 2nd row/column):
- `black` = share of samples with Y < 20 ≥ 98 %;
- `freeze` = the frame's 64-bit hash equals the previous frame's AND the plan at that moment has no intended
  hold (no still source, no frame-hold event, speed not 0, no generator that is static by kind);
- `range` = share of samples with Y < 16 or Y > 235 (limited range) — over 1 % flags the frame;
- `flash` = the mean luma changes by more than 10 % of the range against the previous frame over more than a
  quarter of the frame area (a 4×4 block grid) in opposite directions within 0.5 s → one flash; > 3 flashes in any
  1 s window flags the span (the Harding/BT.1702 shape, simplified and stated as a warning).
Built (2026-11-30): the frame is reduced where it is on the host — the worker's RGBA, or the luma plane the device
converted (`FrameStats::of_planes`). A frame drawn into a device encoder's own surface never comes to the host: the card
reduces it (`submit_surface_measured`: `picture::reduced_size`, 128×72 at 16:9, 36 KB copied back beside the surface,
`FrameStats::of_reduced` over every pixel of it), and only that leaves the card; a frame composed again into its surface
is measured from the picture drawn. The reduction is an AREA mean: exact halvings (a bilinear tap at a ratio of 2 is
the mean of a 2×2 cell) while both sides stay twice the reduction's, then one step under a ratio of 2 whose taps touch
every pixel left (`check_steps`). A single resample at 15:1 read one pixel of 225, and a cursor, a typed word or a
pointer between its sample points made changing frames hash equal — "frozen" on a picture a person sees change
(spec-features' review, t3753b: a one-pixel dot in a column the single step never read). With means, the two ways
see the same changes; a span's edges can still differ by a frame between them, each way is the same on every run. An
executor that cannot reduce leaves the report unmeasured, said so, never "clean". The serial export
(`ExportOptions.serial`, the pipelined export's reference, reached by kt-cli `--serial` and tests only) measures
nothing: its report is unmeasured. "Intended hold" is read from the plan: `VideoRenderer::moving_at` lists the footage with a grid
of its own under the frame (a file's video; not a generator, a still, a placeholder or a reel's time) and its source
moment; a repeat is frozen only when that list moved and is not empty. A placeholder is then not frozen footage: the
edit check lists it as missing media. **Levels** are highlights above 235 only: a composite's 0 is the legal black once
encoded to the limited range, so "below 16" flagged every gap and fade.
A reducer turns flagged frames into spans (black and freeze ≥ 0.5 s; range ≥ 1 frame; flash as computed). The
numbers depend only on the frames (invariant 11: the same report every run), computed after the frame is
written, never steering anything.

## D3. The report

The render window's result shows "Picture" beside "Loudness": counts per kind; a list (kind, time, event name,
note); a click on a row moves the playhead and selects the event; "Mark all" (Q1 a) adds markers of kind Check of each check (D6, `marker-kinds`), one undo step, replacing that
check's former ones. Edit → "Check the edit" runs D1 and shows the
same list in the Diagnostics window's section "Edit check" (a section of an existing window, UI rule 22).

## D6. The Compliance section (G6) and the markers (G5)

The render window has a section **Compliance**: one checkbox per check, each with its rule in its hint and its last result beside
it — flash frames, gaps, missing media, missing plugins, letterbox by the fit rule, black spans, frozen spans, levels outside the
legal range, flashing (the photosensitivity rule), the loudness rows of `loudness-norms` (integrated, true peak, channels) and the
"past the end of its file" lines of `told-before-render`. A check that is off is not computed and not reported; the set is the
person's (`user_store`), with every check on, flashing included (his Q73 a: a warning, blocking nothing). "Mark
all" and a check's own "Mark" make `MarkerKind::Check { check }` markers (`marker-kinds`), and the next run of that check replaces
its markers only.

Built (2026-11-30): the Compliance card stands in the render window's card flow, a tick per check under Edit, Picture and
Sound (`compliance::CHECKS`), its rule as the hint and the edit's count beside it; the set is the workspace's
(`compliance_off`). An edit or picture check that is off is not computed. The sound's three rows ride the loudness meter's
one pass (`Finder`), which runs anyway: off, their rows are HIDDEN, not saved. The edit list is a function of the model's
revision, the checks off, the sources' facts (`Player::sources_epoch`: a size that arrives after the probe, a file that is
replaced), the missing set and the language: all five are its key (`CheckCache`), held as `Arc<[Row]>`, compared without a
copy. The render's list is made once when its result arrives (`render_found`) with the revision then; edited since, it
says its times are of that render.
**The checks keep the card's way** (spec-features' review, the owner's "Сделать сейчас" of the dma-buf way, kkt-26.11.20
line 21): a picture check measures on the card (D2), so a device export with the checks on still draws every frame into
the encoder's surfaces and the card says nothing extra before Render. Rejected: the upload way whenever a check is on
(it undid his choice for every render), and checks off by default on the surface way. One list body
(`findings_list`) for the render window and the Diagnostics window's Edit check section; "Mark all" covers every check
of its scope that is on, so a check with nothing found now clears its former markers.

## D4. Class walk — "a mistake a person ships because nothing said"

| Mistake | Found by | Here |
|---|---|---|
| loudness out of target | export (exists) | unchanged |
| flash frames, gaps | nothing | D1 |
| missing media / plugin | a notice at open (exists) | also in the list, at their time |
| bars from a wrong conform | nothing | D1 |
| black / frozen footage | nothing | D2 |
| illegal levels | scopes (change `scopes`) by sight | D2 measured |
| flashing | nothing | D2 |
| audio clipping | true peak at export (exists) | unchanged |

## D5. Idle

The lint runs when asked (or once when the render window opens); export statistics run inside an export only;
nothing at rest.

## Rejected

- **A pre-export pixel analysis of the whole edit by the live preview** — it would compose every frame on the
  display device; a low-size offline job may come later.
- **Auto-fixing** (closing gaps, deleting flash frames) — rule 20; ripple does it on the person's command.
