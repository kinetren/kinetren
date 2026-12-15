# Tasks: win-ui-reds

> fx-graph, step 2, 2026-12-15. Tests t4614, t4615; t3634 rewritten. All done on `win-ui-reds`.

## 1. The three classes

- [x] 1.1 The frame: `wine_decides`, `current` passes `cfg!(test)`; t4614 (`src/apps/kt-app/src/window_frame.rs`)
- [x] 1.2 No executor: `Player::video_executor_ready`, `draw_preview` asks nothing without one and rests; t4615
      (`src/apps/kt-app/src/idle_tests.rs`, red on the old code on any machine); t3634's scene
      (`src/apps/kt-app/src/ui_wait_tests.rs`)
- [x] 1.3 The skips: sixteen tests call `layout_tests::no_device()` at their start (the thirteen of stage 28's job, and
      t1832, t541, t905 found by a whole run of the crate with no device)
- [x] 1.4 `t3903` waits for the sound device's answer to Play (`src/apps/kt-app/src/idle_tests.rs`)

## 2. Evidence and paper

- [x] 2.1 The host: the whole crate 958 of 958 with a device; 956 of 958 in 21 s with no video device and no sound
      device (the two: `t985`'s poster half and `t986`, another executor's)
- [x] 2.2 Under wine, the orchestrator's run on dc0cb916: 37 of 37 in 3 s; 16 lines `skipped: no video device`, one
      `skipped: no wgpu adapter`
- [x] 2.3 Rows 948, 949, 1188, 1189; the scenarios with their PATH and TEST lines; the design notes; What's new
