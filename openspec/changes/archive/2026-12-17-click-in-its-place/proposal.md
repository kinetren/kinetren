# Proposal: click-in-its-place

> found-defects 924, the orchestrator's order (2026-11-29). Test t3277, live `click_slow_frame`.

## Why

Live `nestparam` lost a ruler click once in sixty-four runs. The trace's click record (branch `lost-click`) put
it at (115, 521), the bin's lower edge, where the scenario moved the pointer right AFTER the click: one slow
frame read the move to the ruler, the press, the release and the move to the bin, and egui judged the button
by the pointer's last position in the frame. A person who clicks and moves on while the program is busy loses
the click the same way.

## What Changes

- `KtApp::raw_input_hook` holds back the moves that follow a button's press or release (`clicks::hold_back`) for
  the next frame, asked for at once; the events keep their order.
- The bench's `ui_stall <ms>` holds a frame (the live scenario).

## Capabilities

- `ui-timeline`.
