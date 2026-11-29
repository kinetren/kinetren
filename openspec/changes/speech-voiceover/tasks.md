# Tasks: speech-voiceover

> DESIGN ONLY until the owner answers Q1–Q5 (`proposal.md`). Depends on `subtitles-and-text-editing`
> (the transcript door, the Text panel — or this change builds the panel's frame, Q2), on
> `ripple-and-trim-modes` (`ripple_plan`, Q3) and pairs with `edit-versions` (D11). Tests reserved:
> t4100–t4129.

## 0. Notes first

- [x] 0.1 F-TXT-012 written (reconnaissance, verdict)
- [x] 0.2 proposal, design (D1–D15, class walk, callers walk), deltas `speech`, `generators`,
  `audio-render`, `export`, `project-format`, `ui-reach`; `openspec validate speech-voiceover --strict`
- [ ] 0.3 the "What OTIO export loses" row of D9 in `docs/ktprompts/v26.10-index.md` (parent session)
- [ ] 0.4 the owner's answers Q1–Q5 in `docs/user-feedback.md`, folded into the design
- [ ] 0.5 confirm the licence of the misaki gold/silver dictionaries before any pin

## 1. Stage A — model, take store, playback (no engine yet: `TestSynth`)

- [ ] 1.1 kt-model: `Script`, `Sentence`, `Take`, `TakeWord`, `GeneratorKind::Speech`, `speech_plan`,
  `sync_speech_events`, `check_clip_gen` digest; commands; `swap_reel` and `block_extras`; t4104, t4106
- [ ] 1.2 kt-model: `event_words` for voice events; t4105
- [ ] 1.3 format by content, older reader refuses; t4107
- [ ] 1.4 kt-speech crate: sentences, marks, G2P from dictionaries, `Synthesizer`, `TestSynth`, durations
  → words; t4100, t4101, t4102
- [ ] 1.5 kt-media: the take source (FLAC → fixed 2× upsampler), missing take, peaks from takes; t4108,
  t4111
- [ ] 1.6 kt-engine: digest reaches the kept mix, reel hash, render cache; export refuses drafts; t4109,
  t4110

## 2. Stage B — the engine as a component, synthesis, the panel

- [ ] 2.1 `components.rs` (generalized `ffmpeg_setup.rs`, shared with the recognizer), pins in
  `dist-check.py`; t4112
- [ ] 2.2 `ort` load-dynamic by absolute path; release checks name onnxruntime; t4122
- [ ] 2.3 the `speech` lane: draft → job → `CommitTakes` + ripple in one undo step; t4113, t4115
- [ ] 2.4 the Script view of the Text panel, the voice event head, menus, i18n ×5; t4114, t4116, t4117
- [ ] 2.5 take store beside the project, save copies, "Remove unused voice takes"; t4123
- [ ] 2.6 captions from a voice without the recognizer; t4119
- [ ] 2.7 "Bake voice to file"; OTIO metadata; t4124, t4125
- [ ] 2.8 opt-in real-engine test; t4103
- [ ] 2.9 live scenario `voiceover` (t4121) and the idle step (t4120)

## 3. Stage C — two cuts

- [ ] 3.1 with `edit-versions`: both cuts hear a re-spoken sentence; "Make this sentence its own"; t4118

## 4. Close

- [ ] 4.1 What's new line (design D15); F-TXT-012 verdict → `CAPABILITY: openspec/specs/speech/`
- [ ] 4.2 idle measurement on the heavy showcase with voice events
- [ ] 4.3 `scripts/finish.sh` (orchestrator), version in the report
