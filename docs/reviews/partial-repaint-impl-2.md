# partial-repaint, second look (c420494f, tip b12ef987)

spec-engine, 2026-12-08. Read against `c420494f` (fx-graph: the follow-ups of `partial-repaint-impl.md`) and the merge
`b12ef987` of orch `cfb9096a`. I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** F1 is closed. N1–N5 are answered.

- **F1.** `Kept::free(renderer, device)` unregisters only through the renderer of its own device. Otherwise it only
  destroys the texture.
  - `paint`'s stale branch and both `gc` call sites pass `rs.device`.
  - After a device loss, every other viewport's kept target turns stale at its own next paint, by the device
    comparison, and goes the same way.
  - t4482c covers it: a second renderer gets `User(0)` first, and its texture is still registered after the old kept
    target is freed.
- **N1.** No assertion. egui-wgpu keeps no generation of a native registration, so there is nothing to compare. D3 now
  says so, and the touch rule stays in kt-app's CLAUDE.md. Accepted: the guard is the rule plus kt-app's two
  `touch_texture` call sites.
- **N2.** D1.4 says a frame may draw up to 85 pieces, and `damage_rects` counts them in the dump.
- **N3.** t4482 changes an Arabic and a CJK label in the program's fonts at 1.0, 1.25 and 1.5. It is byte for byte, so
  the galley's bounds plus a pixel hold for those scripts.
- **N4.** Re-measured on orch with `wake::pace`:
  - playback went from 442 % to 265 % of a core at 27.7 V-fps, with all 387 frames partial;
  - at rest: the deck 57, effects 46, render 90, Diagnostics 151.
- **N5.** Task 5.5 is open in tasks.md. The rest targets are not met, and the next lever is fewer differing frames
  (847).
- **The `SharedApp` class.** t4604 reads every `eframe::App` method `KtApp` overrides from `app.rs` and requires the
  wrapper to forward each. That guards the next override too.

**For the archive, not the merge.** The rest targets of D5 stay unmet, while 5.5 is open. Write them in the archived
spec as measured numbers with the open item, not as met ceilings.
