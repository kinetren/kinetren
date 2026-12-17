# Design: win-ui-reds

The why stands next to the rules it explains, in the main design notes:
`openspec/specs/ui-timeline/design.md`, "A test build takes the program's frame (found-defects 948)", and
`openspec/specs/video-plan/design.md`, "Nothing is asked where nothing can compose (found-defects 1188)". In short:

- **D1 — One decision for the frame; wine for the program only.** The frame is one decision asked by everything that
  depends on it (the window builder, the buttons, the resize edges, the no-resize zone of the menus). A switch per test
  would be a second decision; the build's kind (`cfg!(test)`) is the one fact that tells the harness from the program.
  The harness has no window manager, and its tests press our buttons and drag our edges, as the program has them on
  Linux and on real Windows.
- **D2 — Three states of the device, one place.** On its way (`KtApp::gpu_building`): asked as ever, and Loading is the
  truth. Ready (`Player::video_executor_ready`: an executor stands and is not poisoned): as ever. None for good, or
  lost: nothing is asked and nothing is waited for; the Performance line ("FX: no device", "FX: GPU lost: …") and the
  notice say why.
- **D3 — The state on its way is asked.** `compose_at` submits the frame's decodes before it looks for an executor, so
  they are decoded by the time the device stands. The first cut of the fix asked nothing in that state either, and
  t3634 (found-defects 990's test) took the deadline in the whole run: a design error of the fix, caught by the run.
- **D4 — A skip says its reason.** `layout_tests::no_device()` prints `skipped: no video device` and fails under
  `KT_REQUIRE_GPU=1`, so a runner that has the device stays honest. Under wine the prefix has no video device, and the
  real `windows-latest` runner has none either (WARP only, refused); `windows-test` sets neither `WGPU_BACKEND` nor
  `KT_REQUIRE_GPU`. Whether that job gets a device is the stage's decision; nothing was changed in the workflow file.
- **D5 — What stays as found.** After a loss the picture shown before it stays on screen (it stayed under a false
  Loading before); an empty place would be the honest one, but no path clears the texture today, so it is a product
  decision. Two tests are "leaky" under wine in nextest's words (t3221, t3236); none is on the host, and which thread
  stays was not read.
