# Tasks: canvas-view-and-pick

## 1. The view
- [x] 1.1 `canvas_view.rs`: the shared view (D1); unit tests of the approach at bad frame times, the anchor under the pointer, frame all
- [x] 1.2 the preview on it (D3); Ctrl+wheel anywhere over it, smooth; t3597/t3599/t4229 adapted, t4414's PATH; live step with 1.4's
- [x] 1.3 the numpad's physical key (D4); guard test
- [ ] 1.4 (moved to `canvas-view`, parked on `canvas-graph-wip`) the graph on it (D2): Frame all, middle drag, Ctrl+wheel over nodes, smooth; a click on a node selects it; tests with PATH; live step
- [ ] 1.5 (moved to `canvas-view`) the automation curves on it

## 2. Arm-and-pick
- [x] 2.1 the class walk of every pick site
- [x] 2.2 drag and click both complete, Esc and an empty click cancel, a cursor, a strong highlight; Datamosh's vectors dot; t4415, t4416, t4417 with PATH; live step: `datamosh` covers the drag, the click is the harness's

## 3. Close
- [ ] 3.1 checklist items in `apps/kt-app/CLAUDE.md` with their guards; registry rows H19–H22; the idle check
