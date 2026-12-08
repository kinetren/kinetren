## 1. The shared trim and the material snap

- [x] 1.1 The edge drag carries the selection: every selected event's same edge by one delta; the bound by each; the holder drawn red with `Blocked` (D1)
- [x] 1.2 `material_cuts(media)` in the per-state index, per revision; per-event targets through `ClipWarp` (D2)
- [x] 1.3 Per-edge snapping inside the shared drag; per-edge snap lines; the status line's counts (D2, D5)
- [x] 1.4 t4470, t4471, t4472 (red on the old code: a trim moves one event; no material targets)

## 2. Selection

- [x] 2.1 Shift+click range (D3); the last-clicked anchor kept with the selection; the count in the status line
- [x] 2.2 t4473
- [x] 2.3 Revision 2 (J8): Every other, Invert, None, Same source, Forward/Backward and All removed with their scenarios (D8); each kept item's own use in D9

## 3. Fill and trims to the playhead

- [x] 3.1 The edge zone's double click: fill to the neighbour or the material's end, for the selection (D4)
- [x] 3.2 `edges_to_playhead(which)`: Trim start / end to playhead and Extend to playhead for the selection; the count of the unreached said
- [x] 3.3 t4475, t4476
- [x] 3.4 With `ripple-and-trim-modes` landed: slip of a selected event slips the selection by one delta, bounded by every member's material (t4477); the per-member cut snap is not done — a slip moves no edge to snap, open

## 4. Recorded next stage (D6)

- [x] 4.1 A fade drag on a selected event sets the same fade length on every selected event (t4478)
- [x] 4.2 A level drag on a selected event moves every selected level by the same dB (t4479)

## 5. Texts and close

- [x] 5.1 `docs/guide/shortcuts.md` rows (drag a selected event's edge; Shift+click; double-click an edge); the editing guide's "many events at once" paragraph
- [x] 5.2 Catalog strings ×5 (t100, t125), status-line texts
- [x] 5.3 What's new line
- [ ] 5.4 live `mass_trim`: the owner's example on our fixture (a spoken-word file cut into words), a screenshot per step
- [x] 5.5 idle with a large selection on the heavy showcase (live `idle`): 8 events selected by click and Shift+click, a pause runs nothing (1 % of a core), a hover over them causes nothing a hover must not (3 event passes in 244 frames); the full idle scene was not green in the same run under the stage-27 finish.sh load (found-defects 1019 and an off-screen picker cell in steps before)
- [ ] 5.6 `scripts/finish.sh` by the orchestrator
