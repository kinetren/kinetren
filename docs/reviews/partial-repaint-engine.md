# partial-repaint: engine and wgpu side

spec-engine, 2026-12-07. Read against orch `a52bb715` (`openspec/changes/partial-repaint`), the vendored eframe there,
and the published egui-wgpu 0.36.1 and epaint 0.36.1 sources in the cargo registry. I read the code only; nothing was
built or run.

## Verdict

**Changes, then approve.** The approach holds: the damage comes from the shapes, the picture is kept in a texture of
our own, and it is presented through the published painter (option A). The byte-for-byte gate is realistic, but only
under conditions the design does not state yet. Some of its exactness reasoning also cites the wrong shader path.
- P1–P5 are corrections. Without them t4482 will fail, or it will pass while the real window differs.
- P6–P8 complete the list of forced full paints.
- P9 and P10 are about memory and re-applying the patch.
- None of them changes the shape of the change. They are design text plus a few conditions in `partial.rs`.

## 1. Is the byte-for-byte gate realistic?

Yes, on the surface kt-app actually gets, and only with P1–P5 in place.

**What the present really runs.**
- eframe takes `RendererOptions::default()`: `dithering: true` and `predictable_texture_filtering: false`
  (`renderer.rs:224`). So the present quad samples with HARDWARE `textureSample` through the sampler of the filter the
  texture was registered with. It does not use the four `textureLoad` taps the design cites; those run only under
  `RendererOptions::PREDICTABLE`.
- `preferred_framebuffer_format` takes `Rgba8Unorm`/`Bgra8Unorm` when the surface offers one (`lib.rs:422`). On that
  surface the pipeline uses `fs_main_gamma_framebuffer`. With white vertex colour the output is the sampled texel. The
  dither moves it by at most ±0.475 of a step, so an exact byte rounds back to itself.
- So the copy is exact when the texel read is exactly the stored one. That leads to P1.

**P1. Register the kept target with `FilterMode::Nearest`.**
- With `Linear`, hardware bilinear at an interpolated UV that drifts from the pixel centre mixes in a neighbour by a
  fixed-point weight. The weight is usually zero, but no conformance rule promises that.
- `Nearest` is exact for any drift under half a texel.
- Change the design's exactness paragraph: remove the reference to `textureLoad`, and name `Nearest` and the
  gamma-framebuffer path.

**P2. Partial only on a non-sRGB (gamma) surface format.**
- `preferred_framebuffer_format` falls back to the FIRST format offered, which can be an `*Srgb` one.
- There the kept target must have the pipeline's format, and the present has a problem either way:
  - it decodes on sampling and re-encodes on writing, so the colour is converted twice;
  - read through a Unorm view, it becomes `linear_from_gamma` (an f32 `pow`) followed by the hardware's sRGB encode,
    and nothing guarantees that this round trip returns the same byte.
- On such a surface the path is off (every frame is `Full`, painted as upstream), or option B's `texture_copy.wgsl`
  copy is used, which does no conversion.
- Add it to D3's table, and have t4482 print the format it ran on.

**P3. The clear colour must be opaque, and today it is not.**
- kt-app does not override `App::clear_color`. eframe's default is `Color32::from_rgba_unmultiplied(12, 12, 12, 180)`
  (`epi.rs:248`), with alpha 180.
- egui's pipeline always blends: colour `One, OneMinusSrcAlpha`, alpha `OneMinusDstAlpha, One`
  (`renderer.rs:415–424`). So D2 step 4's clear-colour quad does not clear. It blends 12/180 over the old pixels, which
  is not what `LoadOp::Clear` gives.
- The result still comes out right only where an opaque shape later covers every damaged pixel. In kt-app that is
  probably everywhere (the panels fill the window), but it is an unstated assumption that a rounded corner, a
  transparent margin or a future layout breaks silently.
- The fix:
  - kt-app returns an OPAQUE clear colour (alpha 255, e.g. the panel fill);
  - `partial.rs` takes the partial path only when the clear colour's alpha is 1 and the viewport is not transparent.
    Otherwise it paints `Full`.
- With alpha 1 the quad is exact: colour `c·1 + dst·0`, alpha `1·(1−dst.a) + dst.a = 1` once `dst.a` is 1, which an
  opaque clear makes it.
- The present quad is exact for the same reason: every texel's alpha is 1, so nothing of the surface's own clear shows
  through.

**P4. Shapes are selected by the same grown rectangle, and the merged rectangles do not overlap.**
- *Selection.* D1.2 grows a damaged shape's rectangle by the feathering. The shapes DRAWN into the damage (D2 step 2,
  "the shapes that meet the damage") must be chosen by the same grown rectangle. If they are not, a neighbour whose
  anti-aliased fringe reaches half a pixel into the damage is left out, and the damage's edge differs from a full
  paint.
- *Feathering value.* Grow by `tessellation_options().feathering_size_in_pixels`, read each frame. It is an option,
  not a fixed 1 px; H1 already makes its change a `Full`.
- *Miter joins.* epaint's `PathShape::visual_bounding_rect` and `LineSegment` expand by `stroke.width / 2`, but a sharp
  miter join reaches past that. The curve editors and graphs draw polylines. Either grow a path's rectangle by its
  stroke width (not half of it), or show with t4482 on a sharp polyline that the half is enough.
- *Overlap.* D2 step 3 emits a primitive once per damage rectangle. If two merged rectangles overlap, a translucent
  primitive is blended TWICE in the overlap, and that is not a full paint.
  - D1.4 must merge any two rectangles that overlap, after rounding to pixels, before the limit of four is applied.
  - Then the four are disjoint, and each pixel is drawn once per primitive.

**P5. The kept pass is submitted before the present's buffers are written.**
- `Renderer::update_buffers` writes the shared vertex, index and uniform buffers from offset 0 through
  `queue.write_buffer`/`write_buffer_with` (`renderer.rs:912–1030`).
- Every queued write runs at the start of the next `queue.submit`, before all of that submit's command buffers.
- So if the kept pass's encoder is still unsubmitted when `paint_and_update_textures` calls `update_buffers` for the
  present quad, the kept pass draws the QUAD's vertices.
- `partial.rs` submits its own encoder (`queue.submit`) before it calls the painter. The design should say so: it is
  the one ordering rule the shared `Renderer` imposes.
- The same applies to the immediate viewport's paint, which shares the `Renderer`. It runs inside the parent's UI pass,
  before the parent's paint, so it is already ordered. Note that in `KINETREN.md`.

**Scale.** Damage in whole physical pixels converts to points and back exactly enough. egui-wgpu rounds
`clip × ppp`, and `max(round(a), d) = round(max(a, d))` for an integer `d`. Still, run t4482 at
`pixels_per_point` 1.0, 1.25 and 1.5, because fractional scales are where scissor rounding goes wrong.

**What t4482 should hold, then.**
- a gamma surface format, `Nearest`, an opaque clear, `dithering` on (as in the app);
- a tint changed in place;
- a shape whose feather crosses into a neighbouring damage;
- a sharp polyline;
- two damage rectangles that touch or overlap;
- a translucent shape over the damage edge;
- ppp 1.0, 1.25 and 1.5;
- llvmpipe in CI and the owner's card.

If it still differs after P1–P5, option B is the honest fallback, as the design says.

## 2. Does presenting through the painter cost a full-screen pass every frame?

Yes, one, and it is worth it.
- A painted frame now costs: the damaged part drawn into the kept target, plus one full-window textured quad (blended,
  `textureSample`, dither), plus the surface's `LoadOp::Clear`.
- On llvmpipe the quad is a single opaque layer, cheaper than the panel fills a full paint already draws, which are
  textured too (the atlas's white texel) and blended.
- So the estimate of a few ms of llvmpipe's threads at 1080p against ~100 ms is plausible. Task 1.2 measures it.
- Option B would not save it. `texture_copy.wgsl` is also a full-screen draw: the surface is configured with
  `RENDER_ATTACHMENT` only (`winit.rs:120`), so `copy_texture_to_texture` onto it is not available either.

Where the quad is a pure loss:
- **Full frames.** A full frame now costs today's paint plus the quad. During playback a frame whose damage merges past
  60 % pays that, so task 5.2 (process load during play, before and after) is the right check. Record the share of
  `Full` frames during playback next to it.
- **The 60 % rule.** State whether it means the SUM of the merged rectangles' areas or the area of their bounding box.
  It should be the sum, since the rectangles are disjoint (P4).

## 3. Is the list of forced full paints complete?

Mostly. Three items are missing and two need different wording.

**P6. A present that did not happen.**
- `paint_and_update_textures` returns early, with nothing presented, when the surface texture cannot be acquired:
  Timeout, Occluded, Outdated or Lost (`winit.rs:604–626`). It returns only `vsync_sec`, so eframe cannot see that it
  failed.
- With partial paint the kept target and `Last` already hold the new frame. The next pointer-only frame then finds no
  damage and is skipped, and the window shows an older picture until something else changes.
- The fix: install `WgpuConfiguration::on_surface_status` (public) as a wrapper that sets a per-viewport "present owed"
  flag and then returns the default action. A frame with a present owed is presented (the quad alone, no drawing into
  the kept target) even when its damage is `None`.
- The class: `hover-rest-2` already has this gap. It records `Last` before a paint that may fail to present, so the
  same hook closes both. I add it as H3 to my hover-rest-2 review's follow-ups. It does not block that merge, because
  there it needs a failed acquire AND an identical pointer-only frame right after.

**P7. A frame that is not skippable but has no damage presents without drawing.**
- D1.5 skips only pointer-only frames and empty frames within `AFTER_MOVE`. The design does not say what any OTHER
  frame with `None` damage does.
- It must present the kept target, the quad alone. That is what cures an X11 exposure (D3 relies on "the next painted
  frame"), and it is what P6's owed present uses.
- Write it into D1.5 and the spec requirement.

**P8. MSAA above 1, and a depth buffer, turn the path OFF. They do not make it `Full`.**
- The `Renderer`'s pipeline is built with `count: msaa_samples` and with a depth-stencil state when
  `depth_stencil_format` is set (`renderer.rs:360–400`).
- A render pass on a one-sample kept target with no depth attachment fails validation under either option, so
  "`Full` into the kept target" is not possible there.
- D3's row should read "the partial path is off: the frame paints as upstream". `partial.rs` checks both options once,
  at start. kt-app runs `multisampling: 0` and `depth_buffer: 0`.

**Wording.**
- *"A lost or outdated surface → the kept target dropped, `Full`" (D3).* The kept target does not depend on the
  surface, so it survives a reconfigure or a recreate. What does need `Full` and a new kept target is a lost DEVICE, a
  resize or a scale change. A lost surface needs P6's owed present.
- *Native textures.* `preview_display.rs` is the only caller of `register_native_texture` and
  `update_egui_texture_from_wgpu_texture` in kt-app. D4 covers both call sites (lines 35–51 at `a52bb715`).
  - Keep the rule in kt-app CLAUDE.md that any NEW native texture must call `touch_texture(id)` whenever its pixels
    change. A missed touch is a stale area, not a failed test.
  - A debug assertion in `partial.rs` can guard it: a frame that names a `TextureId::User` which was neither touched
    nor registered in this frame, while its registration's generation changed, is a bug.
- *Texture walk.* "Every shape that names that texture id" must go into `Shape::Vec` recursively, as the callback
  search already does. It must also read a `RectShape`'s brush texture, a `Mesh`'s `texture_id`, and the atlas for
  text.

Covered as written: paint callbacks (searched recursively), screenshots, resize, scale (ppp includes the zoom factor),
the clear colour, tessellation options (H1), a whole atlas upload (`pos == None`, which includes the atlas being cleared
when full), the first frame, the immediate viewport left unpatched, theme changes (all shapes differ, so the damage
goes past 60 %).

**Tessellating a subset is exact.**
- epaint tessellates each `ClippedShape` alone. Merging into meshes by clip and texture only concatenates them, so the
  vertex values of a shape do not depend on its neighbours.
- So drawing the subset rasterizes identical triangles, as long as the shapes keep their ORIGINAL clip rectangles
  during tessellation (`coarse_tessellation_culling`) and only the primitives get `clip ∩ damage`.
- D2 step 3 says exactly that. Keep it as a rule in `KINETREN.md`: "never narrow a shape's clip before
  tessellating".

## 4. Is 8 MB per viewport acceptable?

Yes.
- The swap chain already holds two or three buffers of the same size per window, so this adds about one more.
- Detached windows are usually far smaller than the screen. On llvmpipe it is system memory, which is plentiful.

Three conditions for `partial.rs`:
- free the old `TextureId::User` (`Renderer::free_texture`) when the kept target is re-created on a resize or a scale
  change, and when a viewport closes. Otherwise every resize leaks a full-window texture;
- create it at the surface's size in pixels, not the monitor's;
- create it lazily, on a viewport's first painted frame, so a viewport that never paints costs nothing.

Write the memory line into kt-app CLAUDE.md's "Redraw and frame cost" paragraph (task 4.2).

## 5. Are the patch and its KINETREN.md still re-appliable?

Yes, if `KINETREN.md` grows by one list.
- `partial.rs` is a new file and the hook is a few lines in `run_ui_and_paint`, so the eframe diff stays easy to
  replay.
- But the code now depends on published egui-wgpu FACTS that an egui bump can change without touching our diff:
  - `Renderer::{update_texture, update_buffers, render, register_native_texture, free_texture}`, and that
    `update_buffers` writes from offset 0 (P5);
  - `RendererOptions` defaults, which are the reason for P1;
  - the blend state (P3);
  - the gamma fragment entry and `preferred_framebuffer_format` (P2);
  - `on_surface_status` and the early-return paths of `paint_and_update_textures` (P6).
- `KINETREN.md`'s upgrade rule should list these facts with their files and require t4482 and t4483–t4488 to be re-run
  on every egui bump. A bump that changes one of them is re-read before the patch is re-applied.
- Also update the line that says the diff is in three files.

## Smaller notes

- `touch()` (whole) and `touch_texture(id)` both stay. `TOUCHED` remains one flag for the process, as the design says.
  The id set needs the same "consumed by the viewport whose frame names it" rule, so a detached window cannot eat the
  main window's touch.
- A `Shape::Vec` that differs damages its whole bounds. That is fine for kt-app today. If live `idle` shows a place
  that misses its target because of one big `Vec`, walking inside it is the next step, not a redesign.
- D6: t4482 should also cover P6. Simulate a skipped present (the status hook returns `SkipFrame` once), then send one
  identical pointer-only frame. The presented bytes must be the new frame.

## Summary of changes asked

| # | Where | What |
|---|---|---|
| P1 | D2 exactness | the kept target registered `Nearest`; the present runs hardware `textureSample` (eframe's defaults), not `textureLoad` |
| P2 | D2, D3 | partial only on a gamma (non-sRGB) surface format; an sRGB surface paints as upstream or uses B |
| P3 | D2 step 4, kt-app | an opaque clear colour (kt-app overrides eframe's alpha-180 default); partial only when the clear alpha is 1 and the window is not transparent |
| P4 | D1.2, D1.4 | select the drawn shapes by the same grown rectangle; the feathering read from the options; a path grown by its full stroke width (or proven); overlapping rectangles merged so the four are disjoint |
| P5 | D2 step 3 | submit the kept pass before the painter's `update_buffers` |
| P6 | D3, D6 | a present owed after a failed acquire, through `on_surface_status`; also hover-rest-2 H3 |
| P7 | D1.5, spec | a frame that is not skippable but has no damage presents the kept target alone |
| P8 | D3 | MSAA > 1 or a depth format: the path is off; a lost surface does not need `Full`, a lost device does |
| P9 | D2, CLAUDE.md | free the kept id on re-create and close; size it to the surface; create it lazily |
| P10 | KINETREN.md | the list of egui-wgpu facts it depends on, and re-running t4482–t4488 on every bump |
