# eframe 0.36.1, vendored with one patch (the still frame, the partial paint and the pace floor)

Upstream: `eframe` 0.36.1 from crates.io (https://github.com/emilk/egui, tag 0.36.1), copied as it was published, then
patched. `src/Cargo.toml` points `eframe` here through `[patch.crates-io]`. The other egui crates (egui, egui-winit,
egui-wgpu, epaint) stay the published ones.

## Why

found-defects 847 (the owner's rule "the program at rest costs nothing", measured with the mouse moving over a static
place): egui-winit marks every `CursorMoved` as needing a repaint, and eframe then runs a full pass and paints the
whole window; egui also asks one empty frame after any frame with input. On a machine with no graphics card llvmpipe
rasterizes every one of those frames: a slow hover over a still edit cost ~400 % of a core (live `idle`: llvmpipe 422 %
against the UI thread's 68 %), though nothing on screen changed.

## The patch (`KINETREN.patch`, against the published 0.36.1)

`src/native/wgpu_integration.rs`, in `run_ui_and_paint`, before the tessellation: `still_frame::unchanged` compares the
frame's SHAPES with those of the frame last painted and skips the tessellation, the paint and the present when ALL of
these hold:

- the frame's input was only pointer moves, or it is an empty frame within `AFTER_MOVE` (50 ms) of such a frame —
  egui's follow-up and the frames a windowing event of the same move starts (once the paint is skipped they come fast
  enough to stand alone, and each would have painted);
- no texture delta and no screenshot request;
- the same window size in pixels, scale, clear colour and tessellation options (the tessellator reads them as it reads
  the shapes; spec-engine's H1 on hover-rest-2);
- the same shapes (equal clip rectangles and shapes; a text's galley and a mesh compared by `Arc` pointer first, by
  value when the pointers differ), none a paint callback. Equal shapes tessellate to equal primitives: the tessellator
  reads only them, the scale and the font atlas, and an atlas change comes as a texture delta;
- no `still_frame::touch()` since the last paint: an app that draws into a texture it registered itself
  (`register_native_texture`) calls it when that texture holds a new picture (kt-app: when a composite is taken).

Since partial-repaint EVERY painted frame is compared (`still_frame::frame`), because its damage is what it draws; it
keeps its shapes (a clone of the list: `Arc`s for texts and meshes) for the next frame's damage. `unchanged` stays as a
wrapper of `frame` for the tests. The first version hashed the tessellated primitives: ~1.1 ms a frame on the heavy showcase's
window plus a tessellation of every skipped frame (~2.5 ms over the effects window); comparing shapes costs ~0.04 ms
and skips the tessellation (hover-rest-2). The frame's
time is a parameter of `unchanged` (eframe passes `Instant::now()`), so a test judges the window on its own clock.

Any other frame paints: other input, an empty frame past the window (it may be an exposure), a resize, a scale change,
a changed texture, a screenshot, a present owed after a failed acquire. The pass itself (the app's logic) always runs.

## The partial paint (partial-repaint, `src/native/partial.rs`)

wgpu gives no buffer age and an acquired surface texture holds undefined contents, so the window's picture lives in a
KEPT TARGET per viewport (`partial::Kept`: the surface's size and format, `Nearest`, made lazily on the viewport's first
painted frame, re-created and the old id freed on a new size or format, freed when the viewport closes).

- `still_frame::damage` is a pure function of the last painted frame, this frame and its asks: past the two shape
  lists' common prefix and suffix, the middle walked greedily (a shape equal on both sides kept, a block inserted or
  removed within 32 shapes damaged alone), each damaged shape's GROWN rectangle (`partial::grown`: visual
  bounds met with the clip, a path, line or curve grown by its FULL stroke width, then the options' feathering plus a
  pixel, rounded out); a managed texture's delta and `touch_texture(id)` damage the shapes naming that id (into
  `Shape::Vec`); then a rectangle inside another dropped, to four by the least added area, each one's overlap with those
  before it CUT away (disjoint, not their union), and a sum past 60 % of the window is `Full`. `Full` also for: a new size, scale, clear colour or tessellation options, no
  last frame, a whole font-atlas upload, a paint callback, a screenshot, plain `touch()`, `KT_FULL_PAINT=1`.
- A painted frame on the path (`partial::paint`): this frame's texture `set` deltas applied first; the shapes whose
  grown rectangle meets the damage tessellated WITH THEIR OWN CLIPS (never narrow a shape's clip before tessellating:
  `coarse_tessellation_culling` would drop what the full frame draws); per damage rectangle a clear-colour rectangle,
  then every primitive clipped to it, in one `LoadOp::Load` pass on the kept target, SUBMITTED before the painter is
  called (`update_buffers` writes the shared buffers from offset 0 through queued writes); then
  `paint_and_update_textures` with ONE primitive, the kept target's full-window quad, and the deltas' `free` list.
  A `Full` frame draws everything into the kept target (a pass that clears) and presents the same way; a frame that
  must present with no damage (an owed present, an empty frame past the window) presents the quad alone.
- **The path runs only** with one sample and no depth or stencil buffer, a window that is not transparent (read once,
  `partial::allow`), a GAMMA surface format (`Rgba8Unorm`, `Bgra8Unorm`) and an OPAQUE clear colour (egui's blend is
  `One, OneMinusSrcAlpha`: a clear rectangle clears only at alpha 1; kt-app's `App::clear_color` is opaque). Otherwise
  every frame paints as upstream.
- **An owed present** (also hover-rest-2's H3): `partial::watch_status` wraps `WgpuConfiguration::on_surface_status`;
  a failed acquire inside `partial::presenting(viewport, …)` marks the viewport, and its next frame presents even when
  it would be skipped. A present that goes through pays the debt.
- **Exactness**: the present equals a full paint byte for byte (t4482, at 1.0/1.25/1.5 points per pixel on llvmpipe):
  eframe's `RendererOptions` default to dithering on and hardware sampling; `Nearest` reads each stored texel at its
  pixel centre, the dither moves it under half a step, and every texel's alpha is 1.
- **Cost**: the quad is 1.73 ms at 1920×1080 on llvmpipe (against ~100 ms of a full repaint), the kept target one
  surface-sized texture per painted viewport.

The files: `src/native/wgpu_integration.rs` (`still_frame`, the call site, the painter's options), `src/native/partial.rs`
(new), `src/native/mod.rs` (`pub(crate) mod wgpu_integration`, `pub mod partial`), `src/lib.rs` (re-exports
`still_frame` — `touch`, `touch_texture`, `frame`, `unchanged`, `damage`, `Damage`, `Frame`, `Asks`, `skipped`,
`check_cost`, `paint_reasons`, `Start`, `AFTER_MOVE` — and `partial`).

What the patch relies on in published egui-wgpu 0.36.1 (an egui bump that changes one is re-read first):
`Renderer::{update_texture, update_buffers, render, register_native_texture_with_sampler_options, free_texture}` and
that `update_buffers` writes the shared buffers from offset 0 through queued writes (`renderer.rs`); the
`RendererOptions` defaults eframe takes (`dithering`, `predictable_texture_filtering`); the pipeline's blend state
(`renderer.rs`); the gamma fragment entry and `preferred_framebuffer_format` (`egui.wgsl`, `lib.rs`);
`WgpuConfiguration::on_surface_status` and the early returns of `paint_and_update_textures` (`winit.rs`); the scissor's
rounding from a clip in points (`ScissorRect::new`); epaint's per-shape tessellation (the subset rule).

What is not patched, and must stay so on an upgrade:

- the glow renderer (kt-app runs the wgpu one);
- the IMMEDIATE viewports (`render_immediate_viewport`): kt-app's detached preview is one, so it always paints — a
  hover over it gains nothing, and nothing there can stand stale.

## Measured (live `idle`, heavy showcase, llvmpipe)

Over a static place before / after: the preview 400 % / 29 % of a core (49 % in a later run on a busier machine:
268 of 271 frames unpainted), the status bar 399 % / 27 %, the composition 328 % / 31 %. Over the effects window
507 % / 105 %: 240 of 252 frames unpainted, so what is left there is the UI pass, not the paint. Over the deck panel
492 % / 189 %: 53 of 142 frames' output differs and they paint (found-defects 847 stays open for both).

The check's own cost: comparing the shapes takes ~0.04 ms of the UI thread a frame on the heavy showcase (11 ms for 282
frames over the preview), paid only on frames that could be skipped. The live counters: `frames_unpainted`,
`frames_compared`, `compare_ns`, and `painted_*` — why the frames that painted painted (other input, an empty frame
past the window, a texture delta, a touch or a callback, other shapes).

After hover-rest-2 (shapes compared before the tessellation; the timeline's scrollbar and its kept event meshes),
UI thread / whole process: the preview 8 % / 21 %, the status bar 7 % / 10 %, the composition 9 % / 17 %, the effects
window 33 % / 83 %, the deck panel 56 % / 190 %, the track window's graph 49 %, the render dialog 45 % / 172 % (310 %
before), Diagnostics under a hover 220 % (338 % before). What is left over the effects window and the deck is the frames that
do change — a hover tint, a hint in the status line, the timecode of a scrubbed card — each a full window painted by
llvmpipe (~100 ms of its threads a frame); painting only the changed part is a follow-up.

## Known limits

- **`TOUCHED` is one flag for the process**: the first viewport whose check runs after a `touch()` consumes it. kt-app
  calls `touch_texture(id)` instead, whose ids only a frame that draws them takes, so a detached window cannot eat the
  main window's touch. A native texture that changes pixels without `touch_texture` stays stale in the kept target.
- **An exposure on X11 with no compositor**: an expose comes as an empty frame; within 50 ms of a pointer move, with
  unchanged shapes, it is skipped, and the uncovered part stays stale until the next painted frame (a popup of another
  program closing while the mouse moves over the window). Past the 50 ms the empty frame presents the kept target whole,
  which cures it. A composited desktop (Wayland, Windows, most X11 desktops) keeps the presented image, so it does not
  apply there. Partial paint adds no staleness: the surface is always written whole.

## Rules

- **Re-apply or drop on every eframe upgrade.** Copy the new published crate here, apply `KINETREN.patch` (regenerate it
  with `diff -ruN a/ b/ -x KINETREN.md -x KINETREN.patch -x LICENSE-MIT -x LICENSE-APACHE -x .cargo-ok -x .cargo_vcs_info.json`, `a` the registry copy, `b` this one; `-N` takes the new `partial.rs`), build, run kt-app's t4391, t4482, t4482b, t4483–t4488, t4604 and t4605, the
  pace floor's t4632 with t3670 and t3684 (the app's own pacing beside it), and the live `idle`, `render_cache` and `freeze_frame` (the paste key). If upstream gained an equivalent, drop the vendored copy and the `[patch]` line.
- Keep the diff as small as it is: no other change goes into this copy. The one addition besides the patch is the
  licence: `LICENSE-MIT` and `LICENSE-APACHE` from egui's tag 0.36.1 (eframe is MIT OR Apache-2.0, and the published
  crate carries no licence file; the repository now redistributes its source).
- Nothing goes upstream without the owner's word (a PR of the same skip may be made later from this patch).

## The pace floor (found-defects 1028, `src/native/pace.rs`)

egui's own animations ask a frame at once on every frame they run (`animate_bool` → `request_repaint`): a floating
scroll bar's fade under a hover gave ~40 frames back to back while playing, past the app's 16 ms cadence (the live
`render_cache`, stage 28). kt-app paces its own asks (found-defects 1177, `wake::after`), but egui's are not its.
`pace::set_floor(period)` and `pace::frame_began(at)` (kt-app's `wake::pace` and `wake::frame_began` call them every
frame) make the repaint callback of both integrations schedule an asked frame no earlier than the last frame's start
plus the floor (`pace::due`). Input reaches the window by its own events and is never held; with no floor (at rest)
the callback is upstream's.

**Two places hold the cadence, and an edit of one goes into both** (spec-engine's M2): the floor is the CEILING for
every asked frame while playing, egui's and the app's alike; kt-app's `wake::paced` places the app's own asks on the
same moment (it reads the same frame start and period), so for them the floor is redundant and harmless. A change of
the period, of where a frame "begins", or of what counts as "moving" changes `wake::paced_at` and `pace::due` together.
Tests: kt-app's t4632 (the floor, egui's fade held to it), t3670 and t3684 (the app's own asks).

The files: `src/native/pace.rs` (new), `src/native/mod.rs` (`pub mod pace`), `src/lib.rs` (re-exports `pace`), the
callbacks in `src/native/wgpu_integration.rs` and `src/native/glow_integration.rs`.

## The paste key with an empty clipboard (found-defects 942, `src/native/paste_key.rs`)

egui-winit 0.36.1 turns Ctrl+V into `Event::Paste(text)` only when the system clipboard holds text, and returns before
the key event otherwise: with nothing in the clipboard (a fresh X session, an image copied elsewhere) the key never
reaches the app. kt-app's own clipboard of events is pasted by that key (`controls` reads `Event::Paste(_)` as Ctrl+V),
so Ctrl+V of events did nothing. `EpiIntegration::on_window_event` pushes an empty `Event::Paste` when the paste key
went down and egui-winit pushed none (a text field inserts nothing). The key is read as egui-winit reads it
(`paste_key::reads_as_paste`): a synthetic press (winit's, per held key, on focus) is none; the LOGICAL key first and the
physical place only when the logical key gives no egui key, so a Dvorak "." on V's place is no paste (spec-engine's V1,
V2 on 77b3718b). Tests: kt-app's t4608 (the reading), live `freeze_frame` (step `pasted`, in a fresh Xvfb whose
clipboard is empty; red on the old code).

The files: `src/native/paste_key.rs` (new), `src/native/mod.rs` (`pub mod paste_key`), `src/lib.rs` (re-exports
`paste_key`), `src/native/epi_integration.rs`.
