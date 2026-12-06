# eframe 0.36.1, vendored with one patch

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

`src/native/wgpu_integration.rs`, in `run_ui_and_paint`, before `paint_and_update_textures`: `still_frame::unchanged`
compares the frame with the frame last painted and skips the paint and the present when ALL of these hold:

- the frame's input was only pointer moves, or it is an empty frame within `AFTER_MOVE` (50 ms) of such a frame —
  egui's follow-up and the frames a windowing event of the same move starts (once the paint is skipped they come fast
  enough to stand alone, and each would have painted);
- no texture delta and no screenshot request;
- the same window size in pixels, scale and clear colour;
- the same tessellated primitives (clip rectangles, texture ids, indices and vertices, hashed), none a paint callback;
- no `still_frame::touch()` since the last paint: an app that draws into a texture it registered itself
  (`register_native_texture`) calls it when that texture holds a new picture (kt-app: when a composite is taken).

Any other frame paints as upstream does: other input, an empty frame past the window (it may be an exposure), a resize,
a scale change, a changed texture, a screenshot. The pass itself (the app's logic) always runs. Also: `native/mod.rs`
makes `wgpu_integration` `pub(crate)`, and `lib.rs` re-exports `still_frame` (`touch`, `unchanged`, `skipped`, `Start`)
for the app and its tests. The glow renderer is not patched (kt-app runs the wgpu one).

## Measured (live `idle`, heavy showcase, llvmpipe)

Over a static place before / after: the preview 400 % / 29 % of a core, the status bar 399 % / 27 %, the composition
328 % / 31 %; over the effects window 507 % / 105 % and the deck panel 492 % / 189 %, where the widgets under the pointer
change their look (those frames paint). `frames_unpainted` in the live check's counters counts the skipped frames.

## Rules

- **Re-apply or drop on every eframe upgrade.** Copy the new published crate here, apply `KINETREN.patch` (regenerate it
  with `diff -ru <registry copy> src/vendor/eframe -x KINETREN.md -x KINETREN.patch`), build, run kt-app's t4391 and the
  live `idle`. If upstream gained an equivalent, drop the vendored copy and the `[patch]` line.
- Keep the diff as small as it is: no other change goes into this copy.
- Nothing goes upstream without the owner's word (a PR of the same skip may be made later from this patch).
