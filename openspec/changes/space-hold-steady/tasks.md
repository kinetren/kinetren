## 1. The steady hold

- [x] 1.1 `SpaceEdge::Down { ctrl, shift }`, `SpacePress.steady` from the press's modifiers; a steady hold holds `space_boost = Some(1.0)` (D1)
- [x] 1.2 Shift during a ramping hold freezes the multiplier; releasing Shift resumes without a new ease (D2)
- [x] 1.3 `Controls::holder` owns Shift+Space and Ctrl+Shift+Space (D3)
- [x] 1.4 t4455, t4456, t4457 (red on the old code: Shift+Space ramps; Shift mid-hold changes nothing; holder answers None)

## 2. Texts

- [x] 2.1 `docs/guide/shortcuts.md` two rows; the play hint's Shift line in 5 catalogs (t100, t125)
- [x] 2.2 F-TL-014 verdict line
- [x] 2.3 What's new line (D4)

## 3. Close

- [x] 3.1 live `space_hold` steps shift-held (the head covers 3 s of picture at under 1.4× the clock) and shift-released
- [ ] 3.2 idle unchanged (live `idle`)
- [ ] 3.3 `scripts/finish.sh` by the orchestrator, version in the report
