## 1. The steady hold

- [ ] 1.1 `SpaceEdge::Down { ctrl, shift }`, `SpacePress.steady` from the press's modifiers; a steady hold holds `space_boost = Some(1.0)` (D1)
- [ ] 1.2 Shift during a ramping hold freezes the multiplier; releasing Shift resumes without a new ease (D2)
- [ ] 1.3 `Controls::holder` owns Shift+Space and Ctrl+Shift+Space (D3)
- [ ] 1.4 t4455, t4456, t4457 (red on the old code: Shift+Space ramps; Shift mid-hold changes nothing; holder answers None)

## 2. Texts

- [ ] 2.1 `docs/guide/shortcuts.md` two rows; the play hint's Shift line in 5 catalogs (t100, t125)
- [x] 2.2 F-TL-014 verdict line
- [ ] 2.3 What's new line (D4)

## 3. Close

- [ ] 3.1 live `transport_space` (or the existing Space scenario): a step holding Shift+Space from pause, a screenshot of the speed strip at 1×
- [ ] 3.2 idle unchanged (live `idle`)
- [ ] 3.3 `scripts/finish.sh` by the orchestrator, version in the report
