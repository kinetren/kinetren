## 1. The gate: exactness and cost

- [x] 1.0 The preconditions (D2): a gamma surface format, one sample, no depth, an opaque clear (kt-app's `App::clear_color`); read once, else the path is off
- [x] 1.1 t4482 headless (D6's list: scales 1.0/1.25/1.5, a feather across a damage edge, a sharp polyline, touching rectangles, a translucent shape, the owed present): frame B painted partially over A and presented through the kept target's quad equals B painted in full, byte for byte; on llvmpipe and a real device. If not exact, stop and take option B (design D2) with a `KINETREN.md` for vendored egui-wgpu — exact on llvmpipe (2026-12-08); the owed present's part comes with 3.2, the real device with the owner's finish.sh
- [x] 1.2 Measure the present's quad on llvmpipe at 1920×1080 and on a card; record both in design D2 — llvmpipe 1.73 ms; the card from finish.sh

## 2. The damage (vendored eframe)

- [x] 2.1 `still_frame::damage` (D1): prefix and suffix, rectangles from `visual_bounding_rect` ∩ clip grown by the options' feathering (paths by their full stroke width) and rounded to pixels, the recursive texture walk, the Full list, overlapping rectangles merged first (disjoint), then to four, the SUM over 60 % to Full
- [x] 2.2 Tessellation options compared (spec-engine H1 on hover-rest-2)
- [x] 2.3 `touch_texture(id)`; plain `touch()` stays and is Full
- [x] 2.4 t4483–t4488

## 3. The kept target and the present

- [x] 3.1 `src/native/partial.rs`: `Kept` per viewport (lazy, the surface's size, `Nearest`; re-created and the old id freed on size, scale or a lost device; freed on close), set-deltas first, tessellate the subset selected by the grown rectangles with the original clips, clip to the disjoint damage, clear-colour rectangles, one `LoadOp::Load` pass SUBMITTED before the painter is called, present through `paint_and_update_textures` with one quad and the `free` deltas (D2)
- [x] 3.2 `on_surface_status` wrapper: a present owed after a failed acquire, paid by the next frame (D3, also hover-rest-2's H3); a not-skippable frame with no damage presents the quad alone (D1.6)
- [x] 3.2b The Full cases of D3: callbacks, screenshots, a lost device; the path OFF for MSAA above 1, a depth buffer, an sRGB surface or a translucent clear; immediate viewports untouched; `KT_FULL_PAINT=1`
- [x] 3.3 `KINETREN.md`: the damage, the kept target, the forced-full and path-off lists, the cost; the egui-wgpu facts of D8 with their files and the rule to re-run t4482–t4488 on every egui bump; "never narrow a shape's clip before tessellating"; the regenerated `KINETREN.patch`; the file count updated

## 4. kt-app

- [x] 4.1 `preview_display.rs`: `touch_texture(id)` for the display and the glow (D4)
- [x] 4.2 kt-app CLAUDE.md "Redraw and frame cost": a painted frame costs its damage; any new native texture calls `touch_texture(id)` whenever its pixels change; the kept target's memory (one surface-sized texture per painted viewport)
- [x] 4.3 `App::clear_color` opaque (D4)

## 5. Measure and close

- [ ] 5.1 live `idle`: each D5 place judged by its target, the damage area printed, the `KT_FULL_PAINT=1` before-run (t4489) — printed and measured (design D5, 2026-12-08); every place misses its target on llvmpipe (a per-frame floor), the strict check waits for fewer painted frames
- [x] 5.2 playback on the heavy showcase: V-fps unchanged, process load before and after, and the share of `Full` frames during play, recorded (no regression)
- [ ] 5.3 found-defects 847 part 7 closed with the numbers, or narrowed to the places that missed their target with the frame log's first differing shapes
- [ ] 5.4 `scripts/finish.sh` by the orchestrator
- [ ] 5.5 OPEN (spec-engine's N5): the D5 targets are not met on llvmpipe (a painted frame's floor, many differing frames under a hover); the next lever is fewer differing frames, a change of its own
