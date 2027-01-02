# Proposal: canvas-view-and-pick

## Why

The owner's kkt-26.12.05 lines 23–26 (rows H19–H22): in the effect graph "Frame all" does nothing, the middle button does not
drag, Ctrl+wheel "works every other time, as if it had to be aimed into emptiness", and the graph jumps between chips and
nodes with no smooth zoom; a click on a node does not open its effect below. The preview has "the same cheapness", and
Shift+0 on the numpad does nothing. The source dot (Datamosh's vectors) cannot be dragged onto a track or an event, a click
arms it with no way to cancel, the highlight is faint and there is no cursor. His words: "the agents again (!) did not work and
again (!) did not remember these ailments" — each is a CLASS, and each class goes into kt-app's UI checklist.

## What Changes

- One view widget for every zoomable canvas (`canvas_view.rs`): a continuous zoom and a pan with an animated target,
  Ctrl+wheel (a pinch) anywhere over the canvas, smooth and centred on the pointer; the wheel and a middle drag pan; Frame
  all; the numpad's keys. The graph, the preview and the automation curves take it; no canvas keeps a view of its own.
- The graph zooms by scaling its layout (geometry and type), chips and nodes being levels of detail of one scale.
- A click anywhere on a node selects it (its effect opens below).
- A key read by its physical key where Shift turned a numpad digit into a navigation key (Shift+KP0 is KP_Insert).
- Every arm-and-pick (the source dot, the eyedropper, the wand's seeds, the link pick): a drag and a click both complete it,
  Esc or a click on empty space cancels it, a pick cursor, a strong highlight of what takes it.
- Checklist items 31 and 38 of `apps/kt-app/AGENTS.md` take their guards; item 42 is new.

## Capabilities

### New Capabilities

### Modified Capabilities
- `ui-controls`: the view of a canvas (graph, preview, curves); the numpad's keys.
- `ui-reach`: an arm-and-pick completes by drag or click and cancels.

## Impact

kt-app only: `canvas_view.rs` (new), `viewer.rs`, `node_editor.rs`, `automation.rs`, `controls.rs`, `source_ui.rs` and the
other pick sites, `app.rs`'s Esc cascade. No model or file change.
