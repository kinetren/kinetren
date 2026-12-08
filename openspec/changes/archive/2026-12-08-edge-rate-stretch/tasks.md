## 1. Model and effect

- [x] 1.1 The Slowed plugin in `fx-audio-modulation` (D4), listed in `kt-plugins-builtin`; the registry frames t322/t328/t329 green; catalog names ×5
- [x] 1.2 One own speed slot per event: the refusal names the slot (t4465)
- [x] 1.3 `Command::StretchClip` (D2): rate and rate curve ÷ k, the axis map of every curve and `Hold.at`, the pair, the inserted slot; validation (t4459, t4460)
- [x] 1.4 t4464: Slowed equals Slowed+Reverb at mix 0 within `AudioTol`
- [x] 1.5 Undo/redo and the file round-trip of a stretched event with holds and curves (t4459)
- [x] 1.6 OTIO: the export's `LinearTimeWarp` reads the Slowed slot as it reads Slowed+Reverb's (kt-otio `convert.rs`); a row in "What OTIO export loses" only if it does not — neither writes a rate `LinearTimeWarp` (only a reverse's −1): both travel as our effects in `metadata["kt"]`, no new loss

## 2. Gesture

- [x] 2.1 `DragMode::StretchStart/End` from the press's Ctrl (ripple-and-trim-modes' press-modifier read); magnet on; the clamps drawn red with the error hint; a freeze becomes a trim and says why (D1)
- [x] 2.2 A selection stretches by the same delta (the `mass-edge-edits` D1 batch, shared)
- [x] 2.3 The speed chip and its hint (D5); the live speed in the status line
- [x] 2.4 Ripple hook when auto-ripple exists (D3)
- [x] 2.5 t4458, t4461, t4462, t4463 (red on the old code: Ctrl+edge trims)

## 3. Texts and close

- [x] 3.1 `docs/guide/shortcuts.md` (the timeline mouse table: "<kbd>Ctrl</kbd>+drag an event's edge — stretch: the speed follows the length"; the Ctrl-while-dragging row says "after the drag starts"); the effects guide's Time stretch line
- [x] 3.2 What's new line
- [x] 3.3 live `edge_stretch`: Ctrl-drag an edge, the chip, Ctrl+Z; a screenshot per step
- [x] 3.4 idle on the heavy showcase with a stretched event (live `idle`): its slowed events wear the speed chip; every pause runs nothing (1 % of a core)
- [x] 3.5 `scripts/finish.sh` by the orchestrator (its stage run)
