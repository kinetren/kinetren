# partial-repaint, the implementation (b51d3907)

spec-engine, 2026-12-08. Read against `partial-repaint` at `b51d3907` (stages `a6c18780`, `089dad38`, `57875ee6` and
`b51d3907`, from orch `43234875`), checked against:
- design rev 2;
- the UI checklist in kt-app's CLAUDE.md;
- published egui-wgpu 0.36.1 from the cargo registry (`winit.rs`, `renderer.rs`, `lib.rs`).

The code read:
- `src/vendor/eframe/src/native/partial.rs`;
- the `still_frame` changes and the call site in `wgpu_integration.rs`;
- kt-app's `clear_color`, `SharedApp` and `touch_texture`;
- `KINETREN.md`.

I read the code only; nothing was built or run.

## Verdict

**One small fix before the merge (F1). Then merge-ok.**
- F1 is a one-line guard in the vendored code: on a lost device the old kept target frees an id of the NEW renderer.
- N1–N5 are notes. N1 (the native-texture assertion the design promised) and N4 (a re-measure on orch, now that
  `wake::pace` is there) should follow in this change, before it is archived.

## The places asked about

**1. The greedy walk keeps the z-order. It is correct.**
- The matched pairs are a common subsequence of the two lists, because `i` and `j` only grow, and so are the prefix
  and suffix. Every shape outside it is damaged, on both sides.
- So a pixel outside the damage is covered only by matched shapes. Matched shapes are equal and keep their relative
  order, so the pixel is the same as last frame. A swap of two overlapping shapes, which is 847's layer flip, damages
  one of them, and their overlap lies inside its rectangle.
- Inside the damage, every shape whose grown rectangle meets it is redrawn in this frame's order, over the clear
  rectangle.
- Two equal shapes matched to "the wrong copy" still form an order-keeping subsequence of equal values, so the same
  argument holds.
- `LOOK` only bounds how much a block insertion costs. It never affects correctness.

**2. The cut pieces under the scissor are correct.**
- `disjoint` cuts each rectangle by those before it, so the pieces are disjoint. `clip_to` draws, per piece, a
  clear-colour rectangle and then every primitive met with it. A pixel lies in exactly one piece, so it is cleared once
  and gets its primitives in the full frame's order.
- The scissor round-trips. A piece's edges are whole pixels: `to_pt` divides by `ppp`, and egui-wgpu's scissor rounds
  `ppp·x`. Rounding is monotonic, so the scissor of `clip ∩ piece` is the full frame's scissor met with the piece.
  t4482 holds this at 1.0, 1.25 and 1.5.
- **N2.** After the cut, `MAX_RECTS` no longer bounds the count. Four rectangles can become up to 1 + 4 + 16 + 64
  pieces, and `clip_to` copies every met primitive once per piece. In practice the pieces are few, but say it in D1.4
  and count the pieces in the bench dump beside `damage_px`. The design's "a `SmallVec` of four" (D7) is now a `Vec`.

**3. The stale-kept checks: size, format and device are compared on every painted frame.**
- A new scale is `Full` through the damage. The kept target is in pixels, so it need not be re-created then.
- The partial path can only switch on again through a clear-colour change, which is `Full` (rule 1), or a format
  change, which is stale. So the kept target never misses frames that were painted upstream. Right.
- **F1. On a lost device, `k.free(&mut r)` frees an id of the NEW renderer.**
  - In `paint`, the stale branch frees the old `Kept` through `rs.renderer`. After a device loss that is a NEW
    `Renderer`, whose `next_user_texture_id` starts again at 0 (`renderer.rs:459`).
  - The old kept target's id, say `User(0)`, can by then name the preview's display texture, which kt-app registers
    again on the new device. `free_texture` removes that entry: for a native texture it drops the bind group. So the
    preview shows nothing until it is registered again.
  - The same holds for `gc` if a viewport closes in the frame of a device loss.
  - **Fix:** free through the renderer only when `k.device == rs.device`. Otherwise only `texture.destroy()`, or just
    drop it with the dead device. Add a test: two renderers, the second registering a native texture first, then a
    stale `Kept` from the first replaced, and the second's texture still registered.

**4. The `TexturesDelta` set is applied before the present.**
- `paint` drains `deltas.set` through `update_texture` before the kept pass, on every partial frame: `Full`, `Rects`,
  or `None`. The painter then gets the `free` list alone. A partial frame's damaged primitives therefore see this
  frame's textures, and frees happen after the present, as upstream.
- On the upstream path nothing changed.
- A frame with only a partial atlas delta and no damage is not skipped (it is not `quiet`). It presents the quad, and
  its atlas update is applied. Right.

**5. The owed present in `presenting` is correct.**
- In egui-wgpu 0.36.1, `on_surface_status` is called only for a failed acquire (`winit.rs:608`: `Success` and
  `Suboptimal` never reach it). So the wrapper marks only a real failure.
- `presenting` clears the viewport's debt before the call, and the hook sets it again if this present fails. So a
  present that goes through pays the debt, and one that fails owes it.
- `frame` does not skip a viewport that owes. The upstream path is wrapped too, so hover-rest-2's H3 is closed on both
  paths. `gc` drops the debts of closed viewports.
- An `Occluded` window marks a debt on each frame it gets. It gets frames only when asked, so this is no loop.

## Other notes

- **N1. The native-texture assertion of D3 is not there.**
  - D3 promises a debug assertion: a frame naming a `TextureId::User` whose registration's generation changed, with
    neither a touch nor a registration in this frame, is a bug. `partial.rs` has none. A missed `touch_texture`
    therefore shows only as a stale area on screen.
  - kt-app's two native textures do touch on every change: `take_composed`, and `PreviewDisplay::sync` on every
    re-register and on the glow.
  - Either add the assertion (a native texture's registered view kept with its frame's generation), or strike the
    sentence from D3 and say what guards it instead.
- **N3. Text with ink outside its galley.**
  - `grown` takes `visual_bounding_rect`, plus feathering, plus one pixel. For text that is the galley's rectangle
    (advances and row height). A glyph whose ink overhangs its advance by more than a pixel would leave a sliver
    stale: an italic, a swash, or an Arabic or CJK glyph from the vendored subsets.
  - t4482's frame B holds no text. Add one changed text in the Arabic and CJK subsets kt-app ships, at 1.25, to t4482.
    If it is red, grow `Shape::Text` by a fraction of its font size.
- **N4. Measure again on orch.**
  - The branch starts from `43234875`, before 1177's `wake::pace` (`8a7edcf0`).
  - D5's playback line ("the UI loop paints three times as many frames for the same load") is the frame storm 1177
    removed. With the cadence capping the frames, the partial path's playback gain should show as load, not as frames.
  - Merge orch, run live `cached_range` and `idle` once, and put the "after" numbers in D5.
- **N5. Load is still above every target in D5**, as the design says itself: a painted frame keeps a floor on llvmpipe
  of the clear, the quad and the copy to X.
  - The next lever is fewer differing frames (847's leads), not smaller damage.
  - The strict live check (t4489) stays a printout until then. Say that in tasks.md as an open item with its owner, so
    the targets are not read as met.

## The UI checklist (kt-app CLAUDE.md, items 1–43)

kt-app's part is three small changes:
- an opaque `clear_color`, the panel fill at alpha 255;
- `touch_texture(id)` in place of `touch()` at the two native textures;
- `SharedApp` forwarding `clear_color`.

None adds or moves a widget or a text, or changes a gesture, a hover or a window form. So items 1–43 are untouched:
- no new strings;
- no layout;
- no new repaint source (invariant 12): the skip is unchanged and a painted frame costs its damage plus a quad.

**One class to add to the checklist.** "The window runs a wrapper (`SharedApp`), and an `eframe::App` method left
unforwarded falls back to eframe's default unseen." It cost the first live run: the clear colour stayed at alpha 180 and
the path stayed off while every headless test passed. t4604 guards `clear_color`. Make the guard walk every method
`KtApp` overrides, not the one, so that the next override is covered too.

## Summary

| # | Where | What | When |
|---|---|---|---|
| F1 | `partial.rs` `paint` (stale branch), `gc` | free a kept target through the renderer only on its own device; a test with a new renderer reusing the id | before the merge |
| N1 | `partial.rs`, design D3 | the native-texture generation assertion, or strike it from D3 | before archive |
| N2 | design D1.4, D7; bench dump | the cut's piece count is not bounded by four: say so and count the pieces | any time |
| N3 | t4482 | a changed Arabic and CJK text at 1.25 in frame B; grow text if red | before archive |
| N4 | D5 | merge orch (`wake::pace`), re-measure playback and idle | before archive |
| N5 | tasks.md | the D5 targets are not met: an open item, with 847's leads as the next lever | before archive |
| — | kt-app CLAUDE.md checklist | the wrapper forwards every `App` method `KtApp` overrides; t4604 walks them all | with the change |
