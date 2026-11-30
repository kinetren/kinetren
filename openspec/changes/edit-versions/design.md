# Design: edit-versions

> DESIGN, revision 2 (2026-11-30), base `de970e81`. The owner's G14. Builds on `frame-format-variants` (implementation-ready: formats
> of one cut, `Project::in_format`, per-event framings, title refit) and `shared-events`.

## Context

- Compositions (`Sequence`, `src/libs/kt-model/src/project.rs`): own tracks, raster, fps, published parameters; no markers, no length;
  entered through the composition path; "Remove unused reels" removes one placed nowhere (`ops::remove_unused_sequences`).
- `frame-format-variants` D1–D3: `Project.formats`, `ClipEvent.framing` (offset, zoom, turn, rule, crop, hidden per format),
  `Project::in_format` (a derived project), titles keep their share of the short side and wrap at 0.9 of the width.
- Titles' placement rows are fractions already (`pos_x`, `pos_y`, `size` of the short side); picture events' Geometry is in canvas
  fractions with a conform rule (R.62); masks and effect centres are fractions of their stage.
- His markers inside compositions show the project's (kkt-26.11.29 F8, a defect being fixed): a composition has no markers of its own.

## D1. A version is a deliverable composition

`Sequence.deliverable: Option<Deliverable { limit: Option<Tick>, formats: Vec<FormatId> }>`. A deliverable:
- has its own raster (9:16 by default for "Short"), markers (`Sequence.markers`, the fix of F8 is the same field) and length limit;
- is never removed as unused, and its bin card carries a "Deliverable" mark;
- is listed in the render window beside the project; "Render" inside it renders it (today it says the whole project is rendered).
No version switch exists: standing in a deliverable is standing in a composition.

## D2. Make a version

"Make a version…" (the selection's menu, the region's, the bin's empty space): a name, a frame (9:16, 1:1, 4:5, 16:9, custom), a limit
(none, 60 s). It creates the deliverable and fills it with the chosen events as SHARED pieces: each maximal run of the selection on
one track becomes a composition placed both where it was (the main edit renders the same before and after: the reel rule) and in the
deliverable, in order, butt-joined. "As copies" in the same dialog places copies instead. One undo step. A later "Send to ▸" on a
selection does the same into an existing deliverable.

## D3. The context of a frame

`Context { w, h, safe: Rect /* fractions */, format: Option<FormatId>, deliverable: Option<SeqId> }`. The context of the root is the
project's frame (or the frame format shown); a deliverable's is its raster; a composition placed inside another takes the context of
the place it is rendered in — so a shared piece placed in the main edit and in the Short is resolved twice, once per frame.
`Project::in_context(ctx)` = `frame-format-variants`' `in_format` generalised: the same derived project, resolved where the instance's
content is expanded (the reel machinery), keyed by the context (the key's extra of its D0.6).

## D4. Relative units and anchors (any picture event)

- Placement rows take a unit: frame fraction (today's default), short-side fraction, safe-area fraction, pixels of the output.
- `EventGeometry.anchor: Option<Anchor { to: Frame | Safe, corner: 9-point, margin: f64 /* short-side fraction */ }>`: the event's
  box is placed at the corner with the margin; its own offset applies on top. A lower third anchored bottom-left of the safe area sits
  there in 16:9 and 9:16 with no fix. Any kind: a clip, a still, a generator, a composition instance, a title.

## D5. Text rules (every text: titles, subtitles, counters)

In a derived project: `size` keeps its share of the short side; lines wrap inside the safe width (`kt_text::wrap_lines`); a floor
`min_size` (default 2.6 % of the short side, about 28 px at 1080 short side — the readable size of platform guides, set per title) shrinks
the wrap width before the size; a box that would leave the safe area is moved inside it. A title whose text cannot fit at the floor is
flagged in the render list ("does not fit in Short") — never silently cut.

## D6. Context overrides and variables

`ContextOverride { ctx: FormatId | SeqId, … }` is `frame-format-variants`' `Framing` with the context widened (a deliverable or a
format) and its fields widened to any row (a value or a curve), plus `hidden`. Formulas get `w`, `h`, `aspect`, `short`, `safe_x`,
`safe_y`, `safe_w`, `safe_h` (`LAYER_VARS` extended). An override is set by editing the event while standing in that deliverable or
format with "Only here" on (the Geometry node's switch); without it an edit is the shared one.

## D7. Class walk — "a value in pixels or in the main frame that another frame breaks"

| Place | Today | Adaptive here |
|---|---|---|
| titles: size, wrap, position | short-side size, no wrap, frame fractions | D5 rules, anchor |
| subtitles (`subtitles-and-text-editing`) | its own line layout | D5 rules, anchored to the safe area bottom |
| shapes and plates (lower third, progress bar) | frame fractions | anchor to safe area |
| a clip's Geometry (picture in picture, crop) | canvas fractions, conform rule per format | anchor, override per context |
| masks | stage fractions | follow the event (unchanged), override per context |
| effect centres (radial blur, flare) | stage fractions | unchanged (already relative) |
| cameras (Pan 3D) | one field of view | keep horizontal or vertical coverage per aspect (an override or a rule) |
| event grid, tiles | integer cells | override per context (cell counts) |
| safe-areas generator | the frame's | the context's (follows) |
| transitions' direction | frame fractions | unchanged |
| a tracker-driven placement (`point-tracker`) | a link | a link per context (follow the subject in the Short) |
| sound | — | no frame: unchanged; a deliverable's length limit only |

## D8. Render, format, OTIO, idle

The render list: the project and every deliverable, each × its formats; checked rows render one after another (file names carry the
deliverable and format). Format: deliverables, composition markers, anchors, units, overrides by content. OTIO: "export all" writes one
timeline per deliverable (a planned row). Idle: nothing; a context resolves only when a frame is planned.

## Rejected

- **A version switch above the timeline** (revision 1) — the owner refused it.
- **A Short that follows the main edit by time** (Q88 b) — slides on every insert.
- **Per-version text variants as the answer to readability** — the owner's example asks the SAME text to read; text rules do it, an
  override remains for the rare different word.
