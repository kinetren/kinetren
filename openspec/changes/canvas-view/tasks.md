# Tasks: canvas-view

> Implementation-ready for fx-graph (orchestrator, 2026-12-06). Base orch `f205af6f`. Tests t4438–t4447. kt-app only.
> Order: 1 → 2 (the graph, the owner's first complaint) → 3, 4 and 5 in any order → 6.

## 1. The widget
- [x] 1.1 `canvas_view.rs`: f64 state, raw wheel notches with modifiers, `layer_id_at` scope, consumption, the eased
  zoom about the pointer, the middle drag, Frame all and the sticky fit; t4438, t4439 (`src/apps/kt-app/src/canvas_view_tests.rs`) — done; canvas-view-and-pick's t4412/t4413 rewritten on it
- [x] 1.2 `controls.rs`: the zoom keys scoped to the canvas under the pointer; the Shift+Insert alias beside Shift+Num0
  and Plus/Minus beside the zoom keys, appended rows; t1700 (ours) still lists the owner's table unchanged except the
  scoped aliases — built as the physical digit's reading instead of an alias row (design D1.6), guard t4414; +/− join the
  zoom keys over the preview and the graph

## 2. The effect graph
- [x] 2.1 capture the fixture of today's rects for the test chains; split `graph_layout` (canvas units, origin 0) from
  the paint; t4441
- [x] 2.2 classify the numbers (D2.2); paint through `Xf`; quantized text; widgets in a scaled `ui.scope`
- [x] 2.3 LOD by zoom with hysteresis; the banded layout as a fit only, frozen after a zoom or pan; the viewport height
  rule; remove `View.detail` and `GraphKey::Detail/Chips`; t4440, t4442, t4443 (`src/apps/kt-app/src/node_editor_tests.rs`, PATH) — done; what was built differently: design "D2, as built"

## 3. The preview
- [x] 3.1 `Viewer2d` on `CanvasView`: continuous 10–800 %, steps for the menu and keys, overlays following; t4444
  (`src/apps/kt-app/src/mask_tests.rs`, PATH) — done

## 4. The curves
- [x] 4.1 `AutoView.win` on `CanvasView` (`Axes::X`); t4445 — done; the middle button is the lane's pan, no sweep or key drag (it selected segments under the hand and their row grew the window)

## 5. The timeline
- [x] 5.1 the zoom path through `CanvasView`, the follow rule, zero decode over an ease; t4446 — done: the wheel, the zoom keys and zoom to fit ease; a middle drag pans time and tracks and starts no primary gesture (it moved events before)

## 6. Close
- [x] 6.1 `CANVASES` and the guard over every gesture; idle with all four open on a heavy chain; t4447 (`canvas_view_tests.rs`, `idle_tests.rs`) — done
- [x] 6.2 live step in `fx_graph` and `preview` (an ease, Frame all, Shift+Insert); What's new; kkt-26.12.05 rows of з5/з6 — done: live `node_graph` steps 03–06 (the graph's ease, Frame all, the preview's ease, Shift+the numpad's 0), H19–H22 done
