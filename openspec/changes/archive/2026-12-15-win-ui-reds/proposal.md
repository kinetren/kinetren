# Proposal: win-ui-reds

> The Windows job's 29 interface reds of stage 28 (fx-graph, step 2, 2026-12-15). Written at the END of the step: the
> work went straight into the main specs and their design notes (dc0cb916 and 4ed8853d on `win-ui-reds`), and this
> change is the record the archive keeps. Rows: found-defects 948, 949, 1188, 1189.

## Why

Stage 28's finish left the Windows job (the workspace's tests under wine, `scripts/windows-test.sh`) red: 46 tests, 29
of kt-app's interface. Three classes, read from the log and reproduced on the host with the video devices hidden:

- **The frame.** `window_frame::current` asked `under_wine()` alone, so the harness's app had the system frame under
  wine: no window buttons, no resize edges, no drag strip. Nine tests looked for them.
- **No video device.** Thirteen tests read a picture, a poster or a strip and never skipped where no device stands.
- **A defect a person sees.** With no executor the compose thread answers every ask with no picture, and the preview
  read each answer as a frame still loading: "Loading" for ever, its clock and the retries waking the program after
  every change. Six idle tests. And `t3903` counted a notice of the refused sound device as one repaint too many.

## What Changes

- `window_frame::wine_decides(under_wine, test_build)`: wine decides the frame for the program only; a test build takes
  the program's. `KT_DECORATIONS` still wins. t4614.
- `Player::video_executor_ready()`: with no executor and no device on its way the preview asks nothing and waits for
  nothing — no scrim, no clock, no retries. A device on its way is asked as ever. The device's epoch in the key asks
  the frame anew when an executor stands. t4615, red on the old code; t3634's scene is the new rule's.
- Sixteen tests skip with `layout_tests::no_device()` where no video device stands: the thirteen, and three that were
  green under wine only through the defect.
- `t3903` waits for the sound device's answer to Play and counts a refusal as its one ask.

## Capabilities

### Modified Capabilities

- `video-plan`: the one executor's requirement gains the scenario of the tests that skip where no device stands; the
  preview's executor requirement gains the no-executor rule and its scenario, and the late device's scenario is the
  new rule's.
- `ui-timeline`: the window frame's requirement says that a test build takes the program's frame; the Loading
  requirement says that Loading names a frame that can come.

## Impact

- kt-app (`app.rs`: `draw_preview`, `rest_wake`; `window_frame.rs`; the tests), kt-engine (`player.rs`: one method).
- What a person notices: the preview no longer says "Loading" for ever on a machine with no usable graphics device or
  after the device is lost, and the program rests there (What's new, kt26.12).
- Left open, as the rows say: the picture shown before a loss stays on screen; whether the Windows job gets a device
  and `KT_REQUIRE_GPU=1` is the stage's decision; the harness opens the machine's real sound device behind 17 Play
  call sites; `t985`'s poster half and `t986` are the skip's class and another executor's.
