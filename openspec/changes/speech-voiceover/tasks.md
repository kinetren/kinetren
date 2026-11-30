# Tasks: speech-voiceover

> DESIGN ONLY until the orchestrator's go; Q1–Q5 answered 2026-11-30 (`proposal.md`). Depends on `subtitles-and-text-editing`
> (the transcript door, the Text panel — or this change builds the panel's frame, Q2), on
> `ripple-and-trim-modes` (`ripple_plan`, Q3) and pairs with `edit-versions` (D11). Tests reserved:
> t4310–t4339, t4407–t4409.

## 0. Notes first

- [x] 0.1 F-TXT-012 written (reconnaissance, verdict)
- [x] 0.2 proposal, design (D1–D15, class walk, callers walk), deltas `speech`, `generators`,
  `audio-render`, `export`, `project-format`, `ui-reach`; `openspec validate speech-voiceover --strict`
- [ ] 0.3 the "What OTIO export loses" row of D9 in `docs/ktprompts/v26.10-index.md` (parent session)
- [ ] 0.4 the owner's answers Q1–Q5 in `docs/user-feedback.md`, folded into the design
- [ ] 0.5 confirm the licence of the misaki gold/silver dictionaries before any pin

## 1. Stage A — model, take store, playback (no engine yet: `TestSynth`)

- [ ] 1.1 kt-model: `Script`, `Sentence`, `Take`, `TakeWord`, `GeneratorKind::Speech`, `speech_plan`,
  `sync_speech_events`, `check_clip_gen` digest; commands; `swap_reel` and `block_extras`; t4314, t4316
- [ ] 1.2 kt-model: `event_words` for voice events; t4315
- [ ] 1.3 format by content, older reader refuses; t4317
- [ ] 1.4 kt-speech crate: sentences, marks, G2P from dictionaries, `Synthesizer`, `TestSynth`, durations
  → words; t4310, t4311, t4312
- [ ] 1.5 kt-media: the take source (FLAC → the engine's resampler), missing take, peaks from takes; t4318,
  t4321
- [ ] 1.6 kt-engine: digest reaches the kept mix, reel hash, render cache; export refuses drafts; t4319,
  t4320

## 2. Stage B — the engine as a component, synthesis, the panel

- [ ] 2.1 the voice's three rows in the `download-library` catalogue (runtime, model, voices; kinds `speech-runtime`, `speech-model`), the loader through `library::resolve` (revision 2026-11-29: no own download path)
  `dist-check.py`; t4322
- [ ] 2.2 `ort` load-dynamic by absolute path; release checks name onnxruntime; t4332
- [ ] 2.3 the `speech` lane: draft → job → `CommitTakes` + ripple in one undo step; t4323, t4325
- [ ] 2.4 the Script view of the Text panel, the voice event head, menus, i18n ×5; t4324, t4326, t4327
- [ ] 2.5 take store beside the project, save copies, "Remove unused voice takes"; t4333
- [ ] 2.6 captions from a voice without the recognizer; t4329
- [ ] 2.7 "Bake voice to file"; OTIO metadata; t4334, t4335
- [ ] 2.8 opt-in real-engine test; t4313
- [ ] 2.9 live scenario `voiceover` (t4331) and the idle step (t4330)

## 3. Stage C — two cuts

- [ ] 3.1 with `edit-versions`: both cuts hear a re-spoken sentence; "Make this sentence its own"; t4328

## 4. Close

- [ ] 4.1 What's new line (design D15); F-TXT-012 verdict → `CAPABILITY: openspec/specs/speech/`
- [ ] 4.2 idle measurement on the heavy showcase with voice events
- [ ] 4.3 `scripts/finish.sh` (orchestrator), version in the report

## Revision 2026-11-30 (G13, G15, G16, G19, G17)

- [ ] R.1 two engines per script (Kokoro, Kyutai with alignment by the recognizer; its seed and credit line); t4409 (`src/libs/kt-speech/tests/engines.rs`)
- [ ] R.2 D7's free-room rule, the overflow, Make room, Faster; t4407
- [ ] R.3 D16's controls: words on the event, in-place edit, drag a word, pin to the picture, speak along, gap handles, Alt+edge pace; t4408
- [ ] R.4 a missing take spoken again here (G17); the "spoken again" mark
