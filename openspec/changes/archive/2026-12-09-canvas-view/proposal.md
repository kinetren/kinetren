# Proposal: canvas-view

> DESIGN ONLY (spec session, 2026-12-06, base orch `f205af6f`). Implementation-ready for fx-graph. Tests: t4438–t4447.
> UI checklist item 31.

## Why

The owner, `docs/ktprompts/kkt-26.12.05.txt`:
- line 23 (z5): "\"Frame all\" does not work in the graph, the wheel for dragging neither, ctrl+wheel works very strangely every other
  time, as if you must aim it into emptiness or something, and it unfolds the graph in an extremely bastardly way, the cheapness is visible, no
  smooth (un-)zoom";
- line 24 (z6): "by the way the viewing preview has the same problem - cheapness. and there, by the way, shift+0 on the numpad also does not work."

He repeated the class five times (checklist 31). Read in the code:

- **The effect graph** (`node_editor.rs`) has no zoom. It switches between two layouts, the detailed nodes and the chips
  wrapped into bands by the window's width:
  - Ctrl+wheel flips that switch, but only while the bare canvas is hovered: over a node the node takes the hover. That
    is the "every other time, as if into emptiness".
  - The switch is a jump ("unfolds in an extremely bastardly way").
  - A middle drag pans only sideways and only in the detailed layout.
- **The preview** (`viewer.rs`) zooms in six steps (25…400 %) with no easing. Its Fit key is Shift+Num0, which a numpad
  with NumLock on sends as Shift+Insert (the X11 `KP_Insert` keysym, Windows' numpad navigation). egui then sees
  `Key::Insert`, so the key never arrives: "shift+0 on the numpad does not work".
- **The curves** (`automation.rs`) zoom their time window anchored under the pointer with no easing; the
  **timeline** (`timeline.rs`) the same. So four canvases run four codes.

## What Changes

- **One canvas view** (`canvas_view.rs`), used by the effect graph, the preview, the curves and the timeline:
  - zoom and pan state in f64;
  - Ctrl+wheel and a pinch zoom smoothly about the pointer, anywhere over the canvas, its children included;
  - a middle (wheel-button) drag pans;
  - Frame all eases to the content;
  - the key table's zoom keys act on the canvas under the pointer;
  - easing repaints only while it moves.
- **The effect graph becomes a continuous canvas.** It is laid out in canvas units by today's constants and drawn
  through the view's transform. Text and widgets are sized by the zoom; the chips are the low-zoom level of detail of
  the same layout, not a second wrapped layout. The banded chip layout stays only as what Frame all picks when the
  chain cannot be read in one row.
- **The preview zooms continuously** (10–800 %), the steps kept as the menu's values and the step keys. Frame all
  answers Shift+Num0 AND the numpad's shifted 0 (Shift+Insert while the pointer is over the preview).
- **The curves and the timeline** keep their axes (time; the timeline's track heights) and take the view's easing,
  anchor and middle drag.
- **A registry of canvases** with one guard over every gesture.

## Capabilities

### Modified Capabilities

- `ui-controls`: the shared canvas behaviour.

## Impact

kt-app only: a new `canvas_view.rs`; `node_editor.rs` (layout in canvas units, paint through the transform, LOD);
`viewer.rs`; `automation.rs`; `timeline.rs` (zoom paths); `controls.rs` (an alias row, the pointer scope of the zoom
keys). No engine, no format.
