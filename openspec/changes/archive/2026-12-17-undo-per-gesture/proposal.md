# Proposal: undo-per-gesture

> The owner's remark kkt-26.11.29 F6 (line 16), the orchestrator's order (2026-11-29). found-defects 929. Tests t3278, live `undo_gesture`.

## Why

"I press ctrl+z in the automation curves - and it fucking cancels all my steps there.. this is fucked..". Every window
that edits live (effects with its curves, graph, Geometry form, masks; morpher; transition; camera; track;
composition parameters) coalesced its whole session into one undo step under one token, by an old rule
("a window's session is one history step"), so Ctrl+Z took back every step made in it.

## What Changes

- `TimelineModel::end_gesture` ends the coalesced step; `KtApp::end_gestures` calls it at a frame's end when
  a pointer button was released, Enter or Tab pressed, or the focus moved to another field. A drag, a typed
  number, a click on a switch: each is one step.
- The windows keep their session token and their Cancel (it restores the snapshot, now as a step of its own).
- t743, t775, t1219 asserted the old rule: rewritten to one step per gesture.

## Capabilities

- `ui-timeline`.
