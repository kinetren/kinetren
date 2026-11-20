# Tasks: loudness-target

> DESIGN ONLY until the owner answers Q1–Q2 (`proposal.md`). Tests reserved: t4130–t4139.

## 0. Notes first

- [x] 0.1 F-AUD-005 revised 2026-11-20: the verdict's "normalization only with a choice of target" is taken; rivals' export-time normalization added to the verdict
- [x] 0.2 proposal, design (D1–D14, class walk, callers walk), deltas `export`, `audio-render`, `ui-reach`; `openspec validate loudness-target --strict`
- [ ] 0.3 the owner's answers Q1–Q2 in `docs/user-feedback.md`, folded into the design; T14 row in `v26.10-index.md` moved to this change

## 1. Stage A — the meter and the stage (kt-fx)

- [ ] 1.1 the ×4 interpolator moved to one home `loudness::TruePeakInterp`; t403–t405 unchanged
- [ ] 1.2 per-channel integrated loudness and true peak; t4135
- [ ] 1.3 `audio::master::TruePeakLimiter` with stats and delay compensation; t4132

## 2. Stage B — the export (kt-engine, kt-cli)

- [ ] 2.1 `LoudnessTarget`, `ExportOptions.loudness`, keys `loudness`/`truepeak`; t4130
- [ ] 2.2 the measuring pass, the stage in `render_raw_audio_range`, `ExportPhase::Measure`, `ExportStats.normalized`; t4131
- [ ] 2.3 pipelined: the measuring pass on the audio thread before its first chunk; t4134 (and t1451 green)
- [ ] 2.4 the measurement memo; measure the cost of folding scene hashes over an hour first; t4138
- [ ] 2.5 kt-cli prints the report; t4137

## 3. Stage C — the window and the preview (kt-app)

- [ ] 3.1 the Audio group target, the factory preset, the report block, the log row; remove `-23.0` and `render.loudness_to_target`; i18n ×5; t4133, t4136
- [ ] 3.2 "Listen as delivered" (Q2 a): the player's stage after the kept mix, the analysis job, latency as PDC; t4139
- [ ] 3.3 bin card: a source true peak over 0 dBTP in red (D11)
- [ ] 3.4 live scenario `loudness_target` (render with a target, the coloured report; the meter panel toggle), a screenshot per step

## 4. Close

- [ ] 4.1 idle: t2813 extended to the finished report; the live `idle` scene with "Listen as delivered" on, paused, mouse moving
- [ ] 4.2 What's new (D14); F-AUD-005 verdict names the merged change
- [ ] 4.3 `src/scripts/finish.sh` (orchestrator), version in the report
