# Tasks: controls-preset-look

> DESIGN ONLY until the orchestrator's go. Base orch `bca9f4ce`. Tests t4430–t4437. kt-app only.

## 1. The look
- [x] 1.1 `Look` per style and the code version; ours unchanged (t1700 extended); t4430 (`src/apps/kt-app/src/controls_tests.rs`)
- [x] 1.2 the rectified and summed waveform mesh, `wave_gain`; t4431 (`src/apps/kt-app/src/preset_look_tests.rs`)
- [x] 1.3 the filmstrip modes and the track names; t4432

## 2. Habits
- [ ] 2.1 the empty-space click, the bin's place by click or double click on the selected track; t4433
- [ ] 2.2 the place commands per tile (insert, overwrite, place on top, place ending at the playhead) as `Cmd` rows; t4434

## 3. Preferences and close
- [ ] 3.1 the rows under the tile, "changed", remembered; i18n ×5; t4435 (PATH); live step in `controls`
- [ ] 3.2 idle: no per-frame cost of a look on a heavy timeline; t4436
- [ ] 3.3 What's new; F-UI-013 verdict; kkt-26.12.05 H35 row; t4437 the settings code round trip of every tile
