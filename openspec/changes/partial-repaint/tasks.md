## 1. The gate: exactness and cost

- [ ] 1.1 t4482 headless: frame B painted partially over A and presented through the kept target's quad equals B painted in full, byte for byte; on llvmpipe and a real device. If not exact, stop and take option B (design D2) with a `KINETREN.md` for vendored egui-wgpu
- [ ] 1.2 Measure the present's quad on llvmpipe at 1920×1080 and on a card; record both in design D2

## 2. The damage (vendored eframe)

- [ ] 2.1 `still_frame::damage` (D1): prefix and suffix, rectangles from `visual_bounding_rect` ∩ clip, feathering and pixel rounding, texture rules, the Full list, merging to four, 60 % to Full
- [ ] 2.2 Tessellation options compared (spec-engine H1 on hover-rest-2)
- [ ] 2.3 `touch_texture(id)`; plain `touch()` stays and is Full
- [ ] 2.4 t4483–t4488

## 3. The kept target and the present

- [ ] 3.1 `src/native/partial.rs`: `Kept` per viewport (re-created on size or scale), set-deltas first, tessellate the damaged subset, clip to damage, clear-colour rectangles, one `LoadOp::Load` pass, present through `paint_and_update_textures` with one quad and the `free` deltas (D2)
- [ ] 3.2 The Full cases of D3: callbacks, screenshots, a lost surface, MSAA above 1; immediate viewports untouched; `KT_FULL_PAINT=1`
- [ ] 3.3 `KINETREN.md`: the damage, the kept target, the forced-full list, the cost; the regenerated `KINETREN.patch`; the upgrade rule names `partial.rs`

## 4. kt-app

- [ ] 4.1 `preview_display.rs`: `touch_texture(id)` for the display and the glow (D4)
- [ ] 4.2 kt-app CLAUDE.md "Redraw and frame cost": a painted frame costs its damage; a native texture is touched by id

## 5. Measure and close

- [ ] 5.1 live `idle`: each D5 place judged by its target, the damage area printed, the `KT_FULL_PAINT=1` before-run (t4489)
- [ ] 5.2 playback on the heavy showcase: V-fps unchanged, process load before and after recorded (no regression)
- [ ] 5.3 found-defects 847 part 7 closed with the numbers, or narrowed to the places that missed their target with the frame log's first differing shapes
- [ ] 5.4 `scripts/finish.sh` by the orchestrator
