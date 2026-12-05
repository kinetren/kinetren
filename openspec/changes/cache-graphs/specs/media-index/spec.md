## ADDED Requirements

### Requirement: The disk frames tier says its state where the person looks
The Persistent cache control SHALL name the frames tier's state: what it keeps, waiting for a rest, off, or not available
with its reason (no hardware encoder); a narrow row SHALL show the state as an icon with the reason in its hover, never a
longer control. The timeline's rendered-run bar SHALL draw moments kept on disk in a darker band of the colour of moments
kept in memory.
Why: the owner, kkt-26.12.05 з3 (H13) — the frames folder stayed empty after rendering regions and "в ui я вообще нигде следов
render cache не нашел"; з4 — an over-long control in the same row. cache-graphs D3.

#### Scenario: The four states and the band
- **WHEN** the tier is probed with no hardware encoder, then with a test encoder while playing, at rest, and after it kept moments, in a wide and a narrow row
- **THEN** the control reads "not available — no hardware encoder", "waiting for a rest" while playing, then what it keeps; the narrow row shows an icon with the same words in its hover; the kept moments draw in the darker band
- **PATH** open a heavy project → the control beside the preview quality reads "Persistent cache: waiting for a rest" → leave the mouse still for two seconds → it reads "kept 12 MB" and the rendered bar over the heavy events turns the darker band → hover the control → the status line names the folder and the encoder
- **TEST** t4442 (`src/apps/kt-app/src/layout_tests.rs`), t4443 (`src/apps/kt-app/src/layout_tests.rs`)
