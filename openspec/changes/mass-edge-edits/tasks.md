## 1. The shared trim and the material snap

- [ ] 1.1 The edge drag carries the selection: every selected event's same edge by one delta; the bound by each; the holder drawn red with `Blocked` (D1)
- [ ] 1.2 `material_cuts(media)` in the per-state index, per revision; per-event targets through `ClipWarp` (D2)
- [ ] 1.3 Per-edge snapping inside the shared drag; per-edge snap lines; the status line's counts (D2, D5)
- [ ] 1.4 t4470, t4471, t4472 (red on the old code: a trim moves one event; no material targets)

## 2. Selection

- [ ] 2.1 Shift+click range (D3); the last-clicked anchor kept with the selection
- [ ] 2.2 `select_all/none/invert/every_other/same_source/forward/backward` bodies; Edit › Select submenu and the context menus; `Cmd` rows appended, unbound (t1702's frozen list grows at its end)
- [ ] 2.3 t4473, t4474

## 3. Fill and trims to the playhead

- [ ] 3.1 The edge zone's double click: fill to the neighbour or the material's end, for the selection (D4)
- [ ] 3.2 `edges_to_playhead(which)`: Trim start / end to playhead and Extend to playhead for the selection; the count of the unreached said
- [ ] 3.3 t4475, t4476
- [ ] 3.4 With `ripple-and-trim-modes` landed: slip of a selected event slips the selection, each snapping by D2 (t4477)

## 4. Recorded next stage (D6)

- [ ] 4.1 A fade drag on a selected event sets the same fade length on every selected event (t4478)
- [ ] 4.2 A level drag on a selected event moves every selected level by the same dB (t4479)

## 5. Texts and close

- [ ] 5.1 `docs/guide/shortcuts.md` rows (drag a selected event's edge; Shift+click; double-click an edge); the editing guide's "many events at once" paragraph
- [ ] 5.2 Catalog strings ×5 (t100, t125), status-line texts
- [ ] 5.3 What's new line
- [ ] 5.4 live `mass_trim`: the owner's example on our fixture (a spoken-word file cut into words), a screenshot per step
- [ ] 5.5 idle with a large selection on the heavy showcase (live `idle`); a hover over a selection lays nothing out (`EventPaint`)
- [ ] 5.6 `scripts/finish.sh` by the orchestrator
