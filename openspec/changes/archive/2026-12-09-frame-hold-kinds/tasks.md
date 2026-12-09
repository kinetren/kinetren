# Tasks: frame-hold-kinds

> DESIGN ONLY until the orchestrator's go. After `save-frame` D1, D8 and D13 (the picture kind and Copy frame need them);
> the synced kind may start before. Tests t4420–t4427.

## 1. The synced hold
- [x] 1.1 kt-model: `ClipEvent.holds`, the map with pauses (`clip_material_at`, P, A), `clip_slice`/trim/split/reverse
  carrying holds, `AddHold` replacing `FrameHold`; t4420 (`src/libs/kt-model/tests/holds.rs`); t273's scan learns holds
- [x] 1.2 kt-engine: the video frame map and the audio (silence) over a hold; an instance's reel time stands; t4421
  (`src/libs/kt-engine/tests/holds.rs`); t1638 re-expressed; picture-check's `moving_at` over a hold (t3908 case)
- [x] 1.3 format by content; the OTIO time warp or the lost-list row; t4422

## 2. The picture kind and Copy frame (stage 2, 2026-12-09)
- [x] 2.1 the picture hold through `save-frame`'s still, one undo step when it lands, its progress said; t4423 — done: the event alone, RGBA, design "Applied (stage 2)"; t4423, t4423b (`src/apps/kt-app/src/frame_hold_tests.rs`)
- [x] 2.2 Copy frame: the card, the clipboard block, paste; t4424 — done

## 3. Interface and close
- [x] 3.1a "Hold frame at playhead" (synced) on every event kind including compositions, the key H at the playhead (checklist
  41), the hint says it keeps the length; i18n ×5; t1627 rewritten, t4425 (PATH)
- [x] 3.1b the submenu "▸ Synced / As a picture" (with 2.1); t4426 ripple on — done: `AddHold.insert`, t1627 and t4425 through the submenu
- [x] 3.2 Copy frame in the preview's and the event's menu, the key; t4427 (PATH); live step — done: Ctrl+Alt+C in ours; live `freeze_frame` steps `picture`, `copied`, `pasted`
- [x] 3.3 What's new; kkt-26.12.05 H30 row (partial)
