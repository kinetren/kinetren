# Tasks: frame-hold-kinds

> DESIGN ONLY until the orchestrator's go. After `save-frame` D1, D8 and D13 (the picture kind and Copy frame need them);
> the synced kind may start before. Tests t4420–t4427.

## 1. The synced hold
- [ ] 1.1 kt-model: `ClipEvent.holds`, the map with pauses (`clip_material_at`, P, A), `clip_slice`/trim/split/reverse
  carrying holds, `AddHold` replacing `FrameHold`; t4420 (`src/libs/kt-model/tests/holds.rs`); t273's scan learns holds
- [ ] 1.2 kt-engine: the video frame map and the audio (silence) over a hold; an instance's reel time stands; t4421
  (`src/libs/kt-engine/tests/holds.rs`); t1638 re-expressed; picture-check's `moving_at` over a hold (t3908 case)
- [ ] 1.3 format by content; the OTIO time warp or the lost-list row; t4422

## 2. The picture kind and Copy frame
- [ ] 2.1 the picture hold through `save-frame`'s still, one undo step when it lands, its progress said; t4423
- [ ] 2.2 Copy frame: the card, the clipboard block, paste; t4424

## 3. Interface and close
- [ ] 3.1 "Hold this frame ▸ Synced / As a picture" on every event kind including compositions; the hint names the ripple
  mode; i18n ×5; t4425 (`src/apps/kt-app/src/reach_tests.rs`, PATH); t4426 ripple on/off
- [ ] 3.2 Copy frame in the preview's and the event's menu, the key; t4427 (PATH); live step
- [ ] 3.3 What's new; kkt-26.12.05 H30 row
