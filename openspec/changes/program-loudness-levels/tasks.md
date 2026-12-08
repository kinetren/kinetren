# Tasks: program-loudness-levels

> DESIGN (spec-engine, 2026-12-05). Tests t4500–t4508 (t4509 spare). Areas: kt-fx (meter readouts), kt-engine (probe meter,
> play record, scopes, track match, render step), kt-model (marks, render preset), kt-app (meters column, Loudness panel,
> menus, render dialog, analysis window). H27 and H28 may go first, alone (section 1). Read: design D1–D9, F-AUD-015,
> loudness-norms D1–D10 (archive), kt-engine and kt-app `CLAUDE.md`.

## 0. Notes first

- [x] 0.1 F-AUD-015 (survey); proposal, design, deltas `audio-render`, `export`, `ui-reach`; `--strict`
- [ ] 0.2 The owner's answer to the open question (design D9: one programme number, stated plainly) recorded in `docs/user-feedback.md`

## 1. The waiting job (H27, H28)

- [x] 1.1 The analysis window's bar and its waiting reason from the pause mask (D5); t4506

## 2. The live meter

- [x] 2.1 kt-fx `LiveMeter` (the pass meter drained into 0.01 LU histograms: momentary, short-term, integrated, LRA, true
      peak); the render thread's pre- and post-stage instances and the play's record (D1, D4); t4500
- [x] 2.2 The readout (two lines, LUFS over dBTP, coloured against the target) and the monitor row in the meters column;
      t4507, live `loudness_meter`

## 3. Scopes, the play measurement, the track match

- [x] 3.1 `measure_range` over a scope (the project, the region, the selection's span) through the stage, a reading that moves
      nothing; `match_program` and the render's normalization share one gain search (`gain_toward`) (D2); t4504
- [x] 3.2 The play record and its refusals (`play_measurement`, `stage_from`); "Use this play" lands and cancels the queued job (D4); t4501
- [x] 3.3 `match_tracks` (the stem alone: the others muted, no stage), the track menu's "Match track loudness…" (D3); t4502
- [x] 3.4 Matched marks (`Project::matched`, `SetMatchMarks`; a hand edit drops one, a removed target takes its mark, format
      15), Clear match, the file and OTIO, the event chip's "≈−14" and the stale dot; "What OTIO export loses" row; t4503, t4503b, t4503c

## 4. The panel and the render step

- [x] 4.1 The Loudness panel (D6) in the program window's place (`kt_program`, detachable); t4508, live `loudness_meter`
- [x] 4.2 The render preset's normalization (`normalize=off|project|<LUFS>/<dBTP>`, the window's Normalize row, kt-cli), measured
      before the export with its own bar, its report line (D8); t4505, t4508
- [x] 4.3 Guide (`docs/guide/export.md` Loudness) and What's new
