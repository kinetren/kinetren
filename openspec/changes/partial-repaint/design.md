# Design: partial-repaint

> DESIGN ONLY (spec-features, 2026-12-07, base orch `8b6f7211`, reading `hover-rest-2` at `597b4d2f` for the
> vendored shape compare it extends). Revision 2 takes spec-engine's engine review P1–P10
> (`spec-engine-partial-repaint-review.md`, the corrections to the exactness reasoning and the forced-full list).
> Implementation-ready once `hover-rest-2` is merged. The executor is assigned by the orchestrator.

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
   `same_shape` today, `Arc` first, then value, with the clip rectangle). The middle of both lists is walked greedily
   (implementation, 2026-12-08): a shape equal on both sides at the walk's place is kept, a block inserted or removed
   within 32 shapes is damaged alone, any other pair damages both. The old shapes' area must be painted over, the new
   ones' painted. (The first cut damaged the whole middle: during play the timeline's row count and the meters
   changed at both ends of the list, every panel between them was damaged, and every frame was `Full`; t4605.)
   - Each shape's rectangle is `visual_bounding_rect()` met with its clip rectangle, grown by the feathering READ
     FROM THE OPTIONS each frame (`tessellation_options().feathering_size_in_pixels`; a change of it is `Full`, rule 1),
     and rounded out to whole physical pixels. A path or a line segment is grown by its FULL stroke width, not
     epaint's half: a sharp miter join reaches past half (the curve editors and graphs draw polylines; P4). t4482 holds
     a sharp polyline.
   - A tooltip appended at the end damages the tooltip only. A tint changed in place damages that widget.
   - A `Shape::Vec` that differs damages its whole bounds. It is not walked inside: kt-app's `EventPaint` replays
     meshes, not vectors.
3. **Textures.**
   - A managed texture's partial or whole delta (not the atlas) damages every shape of this frame that names that
     texture id.
   - A partial atlas delta damages nothing by itself: new glyphs are new shapes, and old UVs did not move.
   - `touch_texture(id)` (new, D4) damages every shape naming that native texture id.
4. **Merging.** A rectangle inside another is dropped; while there are more than four, the two whose union adds the
   least area merge. Then each rectangle's overlap with those before it is CUT away (implementation, 2026-12-08: the
   first cut merged overlapping rectangles into their union, and the playhead's thin column over the toolbar's
   full-width strip became a third of the window; t4605), so the rectangles are DISJOINT: a translucent primitive drawn
   once per rectangle is then blended once per pixel, as in a full paint (P4). The cut may leave more than four pieces
   (four rectangles cut against each other: at most 85; spec-engine's N2); the dump counts them (`damage_rects`). When the SUM of their areas exceeds 60 %
   of the window, the frame is `Full`, which is no worse than today.
5. **The skip stays as it is.** A frame started by pointer moves only, or an empty frame within `AFTER_MOVE`, with
   `None` damage and no present owed, is not painted and not presented.
6. **A frame that is not skippable but has no damage presents the kept target alone** (P7): the quad, nothing drawn
   into the kept target. This is what cures an X11 exposure (an empty frame past `AFTER_MOVE`), and it is what an owed
   present uses (P6, D3).

The comparison runs now on EVERY painted frame, not only on frames that could be skipped. It costs ~0.04 ms on the
heavy showcase's full window (`hover-rest-2`'s measure), and the shapes kept are a clone that is mostly `Arc`s.

## D2. The kept target and the present: in eframe, egui-wgpu untouched

**When the partial path runs at all** (checked by `partial.rs`; otherwise every frame paints as upstream, exactly as
today):
- the surface format is a GAMMA (non-sRGB) one, `Rgba8Unorm` or `Bgra8Unorm` (P2). `preferred_framebuffer_format`
  falls back to the first format offered, which can be `*Srgb`. There the present would decode and re-encode, and no
  rule makes that round trip exact. t4482 prints the format it ran on;
- `msaa_samples` is 1 and there is no depth-stencil format (P8): the `Renderer`'s pipeline is built for those, and a
  pass on a one-sample kept target without a depth attachment would fail validation. Both are read once, at start;
  kt-app runs `multisampling: 0`, `depth_buffer: 0`;
- the clear colour is OPAQUE (alpha 1) and the viewport is not transparent (P3). egui's pipeline always blends
  (colour `One, OneMinusSrcAlpha`), so a clear-colour quad CLEARS only at alpha 1. eframe's default clear colour has
  alpha 180, and kt-app does not override it today; D4 makes it opaque.

The kept target is per viewport: `partial::Kept { texture, view, egui_id: TextureId::User, size, format }`, created at
the SURFACE's size in pixels and format, LAZILY on the viewport's first painted frame (a viewport that never paints
costs nothing), registered with `FilterMode::Nearest` (P1). It is re-created on a resize, a scale change or a lost
DEVICE, each a `Full` frame. A lost device's kept target is destroyed but NOT unregistered through the new renderer:
that renderer counts its user ids from 0 again, and the old id may already name the preview's texture there
(spec-engine's F1 on the implementation; t4482c). The old id is freed with `Renderer::free_texture` on every re-create and when the viewport
closes, so a resize leaks nothing (P9). A lost or outdated SURFACE does not touch it (the kept target does not depend on
the surface): what that needs is the owed present of D3.

A painted frame with `Rects` damage goes like this:
1. Apply this frame's texture `set` deltas with `Renderer::update_texture`, so the damaged primitives see them. Only
   the `free` list is left for the painter.
2. **Tessellate only the shapes whose GROWN rectangle (the D1.2 rule, feathering and full stroke width) meets the
   damage**: `egui_ctx.tessellate(subset, ppp)` (P4: a neighbour whose anti-aliased fringe reaches into the damage is
   drawn too). epaint tessellates each `ClippedShape` alone and only concatenates meshes by clip and texture, so a
   subset rasterizes the same triangles, as long as each shape keeps its ORIGINAL clip rectangle while tessellated
   (`coarse_tessellation_culling`). Rule: never narrow a shape's clip before tessellating; only the primitives get
   `clip ∩ damage`.
3. Clip each primitive to each damage rectangle. The rectangles are disjoint (D1.4), so a primitive that meets two is
   drawn twice with no pixel drawn twice. `Renderer::update_buffers`, then one render pass on the KEPT view with
   `LoadOp::Load`.
4. First, per damage rectangle, a clear-colour rectangle mesh. With an opaque clear (the precondition above) it equals
   `LoadOp::Clear`: colour `c·1 + dst·0`, alpha 1. Then the clipped primitives.
5. **Submit the kept pass's encoder** (`queue.submit`) BEFORE calling the painter (P5). `update_buffers` writes the
   shared vertex, index and uniform buffers from offset 0 through queued writes, which run at the start of the next
   submit. An unsubmitted kept pass would then draw the present quad's vertices. The immediate viewport (the detached
   preview) shares the `Renderer` too; it paints inside the parent's UI pass, before the parent's paint, so it is
   already ordered.
6. Present: `painter.paint_and_update_textures` with ONE primitive, a full-window mesh of the kept target's
   `TextureId::User` (UVs at pixel centres, white vertex colour), the same clear colour, and the deltas' `free` list.

A `Full` frame draws every primitive into the kept target (one pass that clears) and presents the same way, so a full
and a partial frame take one path. A frame with no damage that must present (D1.6) does step 6 alone.

**Exactness (the gate before anything else is built, task 1.1). Passed on llvmpipe (2026-12-08):** t4482 is byte for
byte at 1.0, 1.25 and 1.5 on `Rgba8Unorm`, and red (1813 pixels) with the clear-colour rectangles left out; option B
is not needed. eframe takes `RendererOptions::default()`:
`predictable_texture_filtering: false` and `dithering: true`. So the present samples with HARDWARE `textureSample`
through the kept target's sampler, not with the four `textureLoad` taps of `RendererOptions::PREDICTABLE` (revision 1
cited those, wrongly; P1). With `Nearest`, any drift of the interpolated UV under half a texel reads the stored texel.
On a gamma surface the pipeline's `fs_main_gamma_framebuffer` writes the sampled texel times white. The dither moves it
by at most ±0.475 of a step, so an exact byte rounds back to itself. Every texel's alpha is 1 (an opaque clear under
everything), so nothing of the surface's own clear shows through. The present must equal a plain full paint BYTE FOR
BYTE: t4482 (D6).

If it does not, the fallback is option B below. The vendored egui-wgpu change would then be about 30 lines:
`LoadOp::Load` on a kept texture and the existing `CaptureState` copy (`texture_copy.wgsl`, which does no conversion).
It would be a second vendored crate with its own `KINETREN.md`, chosen only on a measured mismatch.

**Why not vendor egui-wgpu at once (option B).**
- It would be two patches to replay on every egui upgrade instead of one. eframe is already vendored and its patch
  already owns the paint decision.
- Every API D2 needs is public in egui-wgpu.
- B does not save the full-window pass either: the surface is configured with `RENDER_ATTACHMENT` only, so
  `copy_texture_to_texture` onto it is impossible, and `texture_copy.wgsl` is a full-screen draw too.

**The copy's cost.**
- A painted frame now costs the damaged part drawn into the kept target, plus one full-window textured quad, plus the
  surface's clear.
- On llvmpipe the quad is one opaque layer, cheaper than the panel fills a full paint already draws. Measured (task
  1.2, t4482's printout, 2026-12-08): 1.73 ms median at 1920×1080 on llvmpipe (LLVM 20.1.2, 256 bits), against ~100 ms
  of a full repaint. The card's number comes from the owner's finish.sh run.
- A `Full` frame pays today's paint plus the quad. During playback a frame whose damage passes 60 % does, so task 5.2
  records the share of `Full` frames during play beside the load.
- On a real GPU it is well under 0.1 ms, plus the kept texture's memory.
- The path is on for every adapter that meets the preconditions: one path, one test. The memory (8 MB at 1080p per
  viewport; a swap chain already holds two or three buffers of that size) is the only cost on a GPU. Detached windows
  are usually far smaller than the screen.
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
| a lost DEVICE | the kept target re-created (its old id freed), `Full` |
| a failed acquire (Timeout, Occluded, Outdated, Lost) | **a present is owed** (P6): `paint_and_update_textures` returns early with nothing presented and eframe cannot see it, while the kept target and `Last` already hold the new frame. `partial.rs` installs `WgpuConfiguration::on_surface_status` as a wrapper that sets a per-viewport "present owed" flag and returns the default action; the next frame presents the kept target (D1.6) even when its damage is `None` and it would be skipped. The same gap is in `hover-rest-2` (spec-engine's H3 there); this hook closes both |
| a screenshot | `Full`, painted into the kept target and presented; the painter's capture reads the surface it drew |
| MSAA above 1, a depth or stencil buffer | the partial path is OFF: every frame paints as upstream (P8) |
| an sRGB surface format | the partial path is OFF, or option B (P2) |
| a clear colour with alpha below 1, a transparent viewport | the partial path is OFF (P3) |

`TOUCHED` stays one flag for the process. `touch_texture(id)` keeps a small set of ids, consumed only by the viewport
whose frame names them, so a detached window cannot eat the main window's touch. The deferred viewports show no native
texture today (KINETREN.md's limit stands).

The texture walk of D1.3 goes into `Shape::Vec` recursively, as the callback search does. It reads a `Mesh`'s
`texture_id`, a `RectShape`'s brush texture and, for text, the atlas. A debug assertion in `partial.rs` was to guard the
native textures (a frame naming a `TextureId::User` whose registration's generation changed, with neither a touch nor a
registration in this frame). NOT BUILT (spec-engine's N1): egui-wgpu keeps no generation of a native registration, and
`update_egui_texture_from_wgpu_texture` re-binds an id in place; the rule stays a rule of kt-app's CLAUDE.md (every
native texture calls `touch_texture(id)` whenever its pixels change), and a missed touch is a stale area.

## D4. kt-app's side

- `preview_display.rs`: where it calls `still_frame::touch()` (on taking a composite, on registering the display
  texture or the glow), call `touch_texture(id)` with that texture's id instead. A re-registration that changes the id
  is a new shape anyway.
- **The clear colour is made opaque** (P3): `App::clear_color` returns the panel fill with alpha 255 instead of eframe's
  default `(12, 12, 12, 180)`. The panels fill the window, so nothing visible changes; the precondition of D2 holds.
- **The window runs `SharedApp`, not `KtApp`** (found in the first live run, 2026-12-08): the wrapper a detached window's
  pass shares forwarded `raw_input_hook`, `ui`, `save` and `on_exit` only, so eframe's default clear colour (alpha
  180) reached the window and the partial path stayed off there while every headless test passed. `SharedApp` now
  forwards `clear_color` too (every method `KtApp` overrides is forwarded; checked); t4604 asks the wrapper itself.
  The vendored eframe says once on stderr whether the path is on and which precondition failed.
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

**Measured (2026-12-08, live `idle`, heavy showcase, llvmpipe on Xvfb, one run each; process % of a core, before =
`KT_FULL_PAINT=1` in the same build):** the preview 20 → 12; the status bar 20 → 12 (target 10); the composition
(timeline) 27 → 24 (20); the effects window 110 → 51 (30); the deck panel 208 → 81 (40); the effects window with the
key's Status 142 → 70; the track window's graph 64 → 29 (25); the media bin's cards 193 → 112 (25; 26 of its 49 painted
frames still `Full`); the render dialog 242 → 84 (30); Diagnostics under a hover 293 → 200 (40). The cost a painted
frame left on llvmpipe's threads: the render dialog 127 ms → 26 ms (a mean damage of 7 400 pixels), Diagnostics 57 ms
(285 000 pixels, its graphs). So no place meets its target: past the damage, a painted frame keeps a floor on llvmpipe
(the surface's clear, the full-window quad and the present's copy to the X server, ~5 MB a frame at 1440×860), and the
places that miss are those where many frames still differ (the deck 55, the render dialog 84, Diagnostics 90 in 3–4 s).
The next lever there is fewer painted frames (847's leads: what differs frame to frame under a hover), not a smaller
damage; the strict per-place check stays a printout (`painted_full`, `painted_partial`, `painted_quad`, `damage_px`,
`full_*` — why a damage was `Full`) until those are cut.

After the greedy walk and the cut (t4605), the same run: the bin cards 57, Diagnostics 124, the deck 66, the effects
window 49, the track graph 27, the render dialog 91 (126 frames differing in 4 s against 84: a cheaper frame lets the
hover's frames come faster), the status bar 15, the preview 19. **Playback (task 5.2, live `cached_range`, the heavy
showcase's covered loop):** before (`KT_FULL_PAINT=1`) 451 % of a core at 26.7 V-fps, every frame `Full`; with the
first cut 442 % at 26.3, 237 of 243 frames still `Full` (the sum past 60 %: the panels between the timeline's and the
meters' changes, the playhead's column merged with the toolbar's strip); after the walk and the cut 442 % at 28.8
V-fps, all 748 frames partial (the UI loop paints three times as many frames for the same load). No regression.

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
- **Exactness**: t4482, headless on kt-gpu's device, with the app's renderer options (`dithering` on, hardware
  sampling), a gamma surface format (printed), `Nearest`, an opaque clear. Frame A is painted full into a kept target.
  Frame B is painted partially on top with its damage, then presented through the quad. The result equals frame B
  painted full, byte for byte. Frame B holds:
  - a tint changed in place;
  - a shape whose feather crosses into a neighbouring damage;
  - a sharp polyline;
  - two damage rectangles that touch or overlap;
  - a translucent shape over a damage edge;
  and it runs at `pixels_per_point` 1.0, 1.25 and 1.5 (where scissor rounding goes wrong). A second part simulates a
  failed present: the status hook returns `SkipFrame` once, then one identical pointer-only frame comes; the presented
  bytes are the new frame (P6). It runs on llvmpipe in CI and on the owner's card through finish.sh.
- **Live**: t4489. live `idle` judges each place of D5 by its target, strictly, and prints the painted frames and
  their damage area per place. `KT_FULL_PAINT=1` gives the "before" in the same run, so the measurement is one script.

## D7. Idle, determinism, invariants

- Invariant 12: no new repaint source. The skip is unchanged, and a painted frame costs its damage plus one quad.
- Invariant 11: the picture is the same bytes as a full paint (t4482). Nothing here reaches export or the preview's
  composite.
- The rule "no allocations in draw paths": the damage list is a `SmallVec` of four, and the kept target is created
  once per size.

## D8. What the patch relies on in published egui-wgpu (P10)

`partial.rs` depends on facts of egui-wgpu 0.36.1 that an egui bump can change without touching our diff. `KINETREN.md`
lists them with their files, and its upgrade rule requires t4482 and t4483–t4488 to be re-run on every egui bump (a bump
that changes one of them is re-read before the patch is re-applied):
- `Renderer::{update_texture, update_buffers, render, register_native_texture_with_sampler_options, free_texture}`, and
  that `update_buffers` writes the shared buffers from offset 0 through queued writes (P5; `renderer.rs`);
- the `RendererOptions` defaults eframe takes (`dithering`, `predictable_texture_filtering`; P1);
- the pipeline's blend state (P3; `renderer.rs`);
- the gamma fragment entry and `preferred_framebuffer_format` (P2; `egui.wgsl`, `lib.rs`);
- `WgpuConfiguration::on_surface_status` and the early-return paths of `paint_and_update_textures` (P6; `winit.rs`);
- epaint's per-shape tessellation (the subset rule of D2.2).
The line of `KINETREN.md` that says the diff is in three files is updated, and the rule "never narrow a shape's clip
before tessellating" is written there.

## Rejected

- **Loading the swap chain image** (`LoadOp::Load` on the surface): its contents after acquire are undefined in wgpu,
  and no buffer-age query exists.
- **One bounding rectangle for all damage**: a hint at the bottom right and a tint at the top left would cover the
  window.
- **Tessellating everything and scissoring**: it keeps the 2.5 ms of tessellation the damage makes needless.
- **Doing it in kt-app** (tracking which of its widgets changed): the shapes are the one complete record of what is
  drawn, and only the frame's owner sees them all, menus, tooltips and egui's own fades included.
