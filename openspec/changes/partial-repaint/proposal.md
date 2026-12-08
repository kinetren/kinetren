# Proposal: partial-repaint

## Why

found-defects 847, part 7 (open). This change follows `hover-rest-2`.
- A frame whose drawing did not change is no longer painted. A frame that DID change still paints the whole window.
- On a machine with no graphics card, llvmpipe rasterizes all of it, about 100 ms of its threads per frame.
- The changes are legitimate: a hover tint, a hint in the status line, a scrubbed bin card, egui's scrollbar fades, a
  meter.

Measured with live `idle` on the heavy showcase, whole process, the mouse moving slowly over each place (847's row,
2026-12-07):

| Place | Process load |
|---|---|
| the deck panel | 190 % |
| Diagnostics (under a hover) | 220 % |
| the render dialog | 172 % |
| the effects window | 83 % |
| the track window's graph | 49 % |
| the preview | 21 % |
| the composition | 17 % |
| the status bar | 10 % |

The owner's rule is that the program at rest costs nothing, and that this is tested (2026-11-07). A highlight two
hundred pixels wide should not cost a full-window paint.

## What Changes

- **A changed frame paints only what changed.** The vendored eframe already compares each frame's shapes with the last
  painted frame's (`still_frame`). It now also returns the DAMAGE: the rectangles of the shapes that differ, both old and
  new, found by a common prefix and suffix so that an inserted tooltip does not damage everything after it. Added to
  that:
  - the rectangles of shapes whose texture changed (a managed texture's delta, a native texture's `touch(id)`);
  - a full damage on a resize, a scale change, a change of the clear colour or of the tessellation options, a full
    font-atlas upload, a paint callback, a screenshot request, the first frame, and a lost device (a lost surface owes a
    present instead).
- **A kept target per viewport.** The window's picture is kept in a texture between frames.
  - Only the shapes that meet the damage are tessellated and drawn into the kept target, scissored to the damage, after
    a clear of the damage to the clear colour.
  - The whole kept target is then presented through egui-wgpu's own painter as one full-window quad. The swap chain
    keeps nothing between frames, so this copy is how a partial paint reaches the screen.
- **Only where it is exact.** The partial path runs on a gamma (non-sRGB) surface with an opaque clear colour, one sample
  and no depth buffer, and every frame elsewhere paints as upstream. A failed acquire leaves a present owed, which the
  next frame pays (spec-engine's review, P1–P10, folded in as design revision 2).
- **Small and re-appliable.** The logic is one new file of the vendored eframe (`src/native/partial.rs`) and a hook in
  `run_ui_and_paint`, documented in `KINETREN.md`. egui-wgpu stays the published crate (design D2). Immediate
  viewports (the detached preview) stay unpatched and always paint in full.
- **Proven by bytes and by load.**
  - A headless test checks that a frame painted partially equals the same frame painted in full, byte for byte.
  - Unit tests of the damage go through a seam.
  - Live `idle` measures the load per place against a target per place (design D6).

## Capabilities

### Modified Capabilities

- `ui-timeline`: under "Repaint only on motion", a changed frame paints the changed part.

## Impact

- `src/vendor/eframe`: a new `src/native/partial.rs`, a hook in `wgpu_integration.rs`, `KINETREN.md` and the
  regenerated `KINETREN.patch`.
- kt-app:
  - `App::clear_color` returns an opaque colour (the panel fill): eframe's default has alpha 180, and the clear quad of a
    partial paint clears only at alpha 1 (spec-engine's P3);
  - `preview_display.rs` touches the display and glow textures by id, through a new `touch_texture(id)`; plain `touch()`
    stays and means full damage;
  - idle_tests;
  - live `idle.py` targets;
  - kt-app CLAUDE.md's "Redraw and frame cost" paragraph.
- Memory: one full-window texture per viewport, about 8 MB at 1920×1080 and 33 MB at 3840×2160.
- No model, file, engine or determinism change. It depends on `hover-rest-2` (the shape compare it extends) being
  merged first.
- Tests t4482–t4489 (spec-features' fifth block).
- Not a user feature, so there is no `docs/features` note: it is the remainder of a found defect (847).
