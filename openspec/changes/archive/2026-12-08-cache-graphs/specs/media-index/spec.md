## ADDED Requirements

### Requirement: The disk frames tier says its state where the person looks
The Persistent cache control SHALL name the frames tier's state: what it keeps, writing, off, and which encoder writes
(the processor's where no hardware encoder opens, said as such); a narrow row SHALL show the state as an icon with the reason in its hover, never a
longer control. The timeline's rendered-run bar SHALL draw moments kept on disk in a darker band of the colour of moments
kept in memory.
Why: the owner, kkt-26.12.05 z3 (H13) — the frames folder stayed empty after rendering regions and "in the ui I found no traces of
render cache anywhere at all"; z4 — an over-long control in the same row. cache-graphs D3.

#### Scenario: The four states and the band
- **WHEN** the tier writes a heavy loop while it plays with no hardware encoder, then with the fake VA driver, then is switched off, in a wide and a narrow row
- **THEN** the control reads "writing — processor encoder" while playing, then what it keeps; with the driver it names the hardware encoder; switched off, nothing stands beside the switch's own "Off"; the narrow row shows an icon with the same words in its hover; the kept moments draw in the darker band
- **PATH** open a heavy project with a loop over the heavy events → Play → after a few laps the control beside the preview quality reads "Persistent cache: writing" and the rendered bar over the heavy events turns the darker band while it plays → Pause → it reads "kept 12 MB" → hover the control → the status line names the folder and the encoder
- **TEST** t4522 (`src/apps/kt-app/src/layout_tests.rs`), t4523 (`src/apps/kt-app/src/layout_tests.rs`)
