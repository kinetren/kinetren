# Design: partial-repaint

> DESIGN ONLY (spec-features, 2026-12-07, base orch `8b6f7211`, reading `hover-rest-2` at `597b4d2f` for the
> vendored shape compare it extends). Implementation-ready once `hover-rest-2` is merged. The executor is assigned by
> the orchestrator.

## Context

Read:
- `src/vendor/eframe/src/native/wgpu_integration.rs` `run_ui_and_paint` (the `still_frame` hook before
  `painter.paint_and_update_textures`), and `KINETREN.md`;
- egui-wgpu 0.36.1, as published:
  - `winit.rs` `Painter::paint_and_update_textures` acquires the surface texture, begins ONE render pass with
    `LoadOp::Clear(clear_color)` and draws every clipped primitive. For a screenshot it renders into
    `CaptureState::texture` and copies that to the surface with `texture_copy.wgsl`;
  - `renderer.rs` `Renderer::{update_texture, update_buffers, render, register_native_texture,
    update_egui_texture_from_wgpu_texture}` are public, and `render` sets the scissor per primitive from its clip
    rectangle;
  - `egui.wgsl` samples with four `textureLoad` taps at pixel centres;
- spec-engine's `docs/reviews/hover-rest-2-engine.md`. The tessellator reads the shapes, `pixels_per_point`, the font
  atlas (its size and prepared discs) and `ctx.tessellation_options()`. H1 asks to compare the options too;
- found-defects 847 rows (1)–(7) and fx-graph's partial-repaint note in its verdict.

What the swap chain gives: wgpu exposes no "buffer age" and no present-with-damage, and an acquired surface texture's
contents are undefined. So no frame can paint "only the changed part" straight onto the surface. The window's picture
has to be kept somewhere, and that is the kept target (D2).

## D1. The damage, in the vendored eframe

`hover-rest-2`'s `still_frame::unchanged` already walks this frame's `ClippedShape`s against the last painted frame's.
It becomes `still_frame::damage(...) -> Damage { None | Rects(SmallVec<[Rect; 4]>) | Full }`, a pure function of
(the last frame, this frame, the facts below). `None` keeps today's skip (no paint, no present).

The rules:
1. **Full** when:
   - the size in pixels, `pixels_per_point`, the clear colour or `tessellation_options()` differ (H1);
   - there is no last frame (the first frame of a viewport, or after a surface loss or recreation);
   - a font-atlas delta is a whole upload (`ImageDelta.pos == None` on the atlas id: the atlas grew and every UV
     moved);
   - a shape holds a paint callback (what it draws is unknown; kt-app has none);
   - a screenshot is asked;
   - plain `touch()` was called;
   - the MSAA sample count is above 1 (kt-app runs 1; with more, the partial path is off, D2).
2. **Shapes.** Take the longest common prefix and the longest common suffix of the two lists (shape equality as
   `same_shape` today, `Arc` first, then value, with the clip rectangle). The differing middle of BOTH lists is damaged:
   the old shapes' area must be painted over, the new ones' painted.
   - Each shape's rectangle is `visual_bounding_rect()` met with its clip rectangle, grown by the feathering
     (`feathering_size_in_pixels`, 1 px) and rounded out to whole physical pixels.
   - A tooltip appended at the end damages the tooltip only. A tint changed in place damages that widget.
   - A `Shape::Vec` that differs damages its whole bounds. It is not walked inside: kt-app's `EventPaint` replays
     meshes, not vectors.
3. **Textures.**
   - A managed texture's partial or whole delta (not the atlas) damages every shape of this frame that names that
     texture id.
   - A partial atlas delta damages nothing by itself: new glyphs are new shapes, and old UVs did not move.
   - `touch_texture(id)` (new, D4) damages every shape naming that native texture id.
4. **Merging.** The rectangles are merged into at most four. When there are more, the two whose union adds the least
   area merge, and so on. A union above 60 % of the window becomes `Full`, which is no worse than today.
5. **The skip stays as it is.** A frame started by pointer moves only, or an empty frame within `AFTER_MOVE`, with
   `None` damage, is not painted and not presented.

The comparison runs now on EVERY painted frame, not only on frames that could be skipped. It costs ~0.04 ms on the
heavy showcase's full window (`hover-rest-2`'s measure), and the shapes kept are a clone that is mostly `Arc`s.

## D2. The kept target and the present: in eframe, egui-wgpu untouched

Per viewport, `partial::Kept { texture, view, egui_id: TextureId::User, size, format }` is created at the surface's size
and format, and re-created on a resize or a scale change, which is a full damage.

A painted frame with `Rects` damage goes like this:
1. Apply this frame's texture `set` deltas with `Renderer::update_texture`, so the damaged primitives see them. Only
   the `free` list is left for the painter.
2. **Tessellate only the shapes that meet the damage**: `egui_ctx.tessellate(subset, ppp)`. The 2.5 ms of
   tessellating the effects window becomes the damaged part's.
3. Clip each primitive to each damage rectangle (`clip ∩ damage`; a primitive that meets two rectangles is emitted
   twice, once per rectangle, at most four times). `Renderer::update_buffers`, then one render pass on the KEPT view
   with `LoadOp::Load`.
4. First, per damage rectangle, a clear-colour rectangle mesh. A render pass has no scissored clear, and a quad of the
   clear colour through egui's own pipeline is the same colour the `LoadOp::Clear` gave. Then the clipped primitives.
5. Present: `painter.paint_and_update_textures` with ONE primitive, a full-window mesh of the kept target's
   `TextureId::User` (UVs at pixel centres, white vertex colour), the same clear colour, and the deltas' `free` list.
   egui-wgpu draws it into the surface like any picture.

A `Full` frame draws every primitive into the kept target (a clear pass) and then presents the same way, so a full and
a partial frame take one path.

**Exactness (the gate before anything else is built, task 1.1).** The kept target is drawn back through
`egui.wgsl`, which samples a texture of the same format at pixel centres (`textureLoad`, weights 1 and 0) and applies
the framebuffer's gamma handling. The present must equal a plain full paint BYTE FOR BYTE: t4482, on llvmpipe and on a
real device.

If it does not, the fallback is option B below. The vendored egui-wgpu change would then be about 30 lines:
`LoadOp::Load` on a kept texture and the existing `CaptureState` copy (`texture_copy.wgsl`). It would be a second
vendored crate with its own `KINETREN.md`, chosen only on a measured mismatch.

**Why not vendor egui-wgpu at once (option B).**
- It would be two patches to replay on every egui upgrade instead of one. eframe is already vendored and its patch
  already owns the paint decision.
- Every API D2 needs is public in egui-wgpu.
- The one cost of A over B: the present draws one textured quad through egui's pipeline instead of the copy pipeline.
  On llvmpipe both are one full-window fill.

**The copy's cost.**
- On llvmpipe the present is one full-window textured fill. That is estimated at a few ms of its threads at 1080p, to
  be measured in task 1.2 and recorded here. It replaces the ~100 ms of a full repaint.
- On a real GPU it is well under 0.1 ms, plus the kept texture's memory.
- The path is on for every adapter: one path, one test. The memory (8 MB at 1080p per viewport) is the only cost on a
  GPU, and a desktop with several detached windows pays it per window.
- A setting to turn it off is not added. An environment variable `KT_FULL_PAINT=1` forces `Full` on every painted frame,
  for diagnosis (the `KT_PREVIEW_READBACK` precedent).

## D3. What must force a full paint, and what is safe without one

| Case | Answer |
|---|---|
| a paint callback | `Full` (D1.1); kt-app has none |
| a native texture (the preview's display and glow) | `touch_texture(id)` damages the shapes that name it (D4); plain `touch()` = `Full` |
| a managed texture's delta | its shapes damaged (D1.3); a whole atlas upload = `Full` |
| tessellation options | compared; a change = `Full` (H1) |
| a resize, a scale (DPI) change, a monitor move with another scale | `Full` and the kept target re-created |
| a detached window (deferred viewport) | its own `Last` and `Kept`; damage per viewport |
| the detached preview (immediate viewport) | unpatched: paints in full as upstream, so nothing there can be partial or stale |
| X11 with no compositor (an exposure) | Unchanged from today. A painted frame always presents the WHOLE kept target, so an exposure is cured by the next painted frame. The 50 ms window after a move keeps its documented limit. Partial paint adds no new staleness, because the surface is always written whole |
| a lost or outdated surface, a device lost | the kept target dropped, `Full` |
| a screenshot | `Full`, painted into the kept target and presented; the painter's capture reads the surface it drew |
| MSAA above 1 | the partial path is off: `Full` each frame |

`TOUCHED` stays one flag for the process. `touch_texture(id)` keeps a small set of ids, consumed by the viewport whose
frame names them. The deferred viewports show no native texture today (KINETREN.md's limit stands).

## D4. kt-app's side

- `preview_display.rs`: where it calls `still_frame::touch()` (on taking a composite, on registering the display
  texture or the glow), call `touch_texture(id)` with that texture's id instead. A re-registration that changes the id
  is a new shape anyway.
- Nothing else in kt-app changes. Managed textures (thumbnails, scopes, waveforms, reel previews) arrive as deltas and
  are handled in the vendored code.

## D5. Class walk: "a small change repaints a large area"

Every place live `idle` measures, and the ones it should:

| Place | What changes under a hover or at rest | Damage after this change | Target (process, live `idle`) |
|---|---|---|---|
| the deck panel (VHS Tape face) | 53 of 142 frames differ under a hover; what differs is unproven (847: the layer-order flip is a lead) | the differing shapes' rectangles; if a whole-panel layer flips order, the panel's bounds | ≤ 40 % (190 %) |
| the effects window | node hover tints, the status hint | the node and the status line | ≤ 30 % (83 %) |
| the render dialog | its rows' hover looks | the row | ≤ 30 % (172 %) |
| Diagnostics under a hover | hover looks, the graphs on moved work | the row or the graph rectangle | ≤ 40 % (220 %) |
| the track window's graph | hover tints | the node | ≤ 25 % (49 %) |
| the timeline | an event's trim edge and outline, the scrollbar fade | the event, the scrollbar strip | ≤ 20 % |
| the status bar's hint | the hint text | the status line | ≤ 10 % |
| the media bin, a scrubbed card | the card's picture (a texture delta) and its timecode | the card | ≤ 25 % |
| the preview during playback | the picture (`touch_texture`), the playhead, the timecode, the meters | the preview rect, the timeline's playhead column, the timecode, the meters (four rectangles, merged as D1.4) | not a rest target: V-fps unchanged, process load during play measured before and after (no regression) |
| tooltips and menus opening | a new layer appended | the tooltip or menu | — (covered by the cases above) |
| a modal question | a dimming layer over the whole window | `Full` once, then its own rows | — |

Each target is a ceiling for live `idle`'s strict check, set from the measured "before" and the expected share of the
window. The implementation records the "after" numbers in this table and in 847's row. If a place misses its target,
the frame log (`painted_*`) names which shapes differed, as 847's investigation did.

## D6. Tests

- **The damage, through a seam** (`still_frame::damage` is a pure function, kt-app's idle_tests call it as t4391
  calls `unchanged`):
  - t4483: one shape changed in place damages its rectangle, grown by the feathering and rounded to pixels; nothing
    else.
  - t4484: a shape appended (a tooltip) damages it alone; a shape inserted in the middle damages the middle span only,
    by prefix and suffix.
  - t4485: a managed texture's delta damages the shapes naming it; a whole atlas upload is `Full`; a partial atlas
    delta damages nothing by itself.
  - t4486: a size, scale, clear-colour or tessellation-options change is `Full`; the first frame is `Full`; a paint
    callback is `Full`.
  - t4487: `touch_texture(id)` damages the shapes naming id only; plain `touch()` is `Full`.
  - t4488: more than four rectangles merge to four by least added area; a union above 60 % is `Full`.
- **Exactness**: t4482, headless on kt-gpu's device. Frame A is painted full into a kept target. Frame B is painted
  partially on top with its damage, then presented through the quad. The result equals frame B painted full, byte for
  byte. It runs on llvmpipe in CI and on the owner's card through finish.sh.
- **Live**: t4489. live `idle` judges each place of D5 by its target, strictly, and prints the painted frames and
  their damage area per place. `KT_FULL_PAINT=1` gives the "before" in the same run, so the measurement is one script.

## D7. Idle, determinism, invariants

- Invariant 12: no new repaint source. The skip is unchanged, and a painted frame costs its damage plus one quad.
- Invariant 11: the picture is the same bytes as a full paint (t4482). Nothing here reaches export or the preview's
  composite.
- The rule "no allocations in draw paths": the damage list is a `SmallVec` of four, and the kept target is created
  once per size.

## Rejected

- **Loading the swap chain image** (`LoadOp::Load` on the surface): its contents after acquire are undefined in wgpu,
  and no buffer-age query exists.
- **One bounding rectangle for all damage**: a hint at the bottom right and a tint at the top left would cover the
  window.
- **Tessellating everything and scissoring**: it keeps the 2.5 ms of tessellation the damage makes needless.
- **Doing it in kt-app** (tracking which of its widgets changed): the shapes are the one complete record of what is
  drawn, and only the frame's owner sees them all, menus, tooltips and egui's own fades included.
