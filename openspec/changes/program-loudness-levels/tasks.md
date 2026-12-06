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

- [ ] 3.1 `match_program` with a scope; region reading (D2); t4504
- [ ] 3.2 The play record and its refusals; "Use this play" lands and cancels the queued job (D4); t4501
- [ ] 3.3 `match_tracks` (D3); t4502
- [ ] 3.4 `Matched` marks, Clear match, the file and OTIO (D7); "What OTIO export loses" row; t4503

## 4. The panel and the render step

- [ ] 4.1 The Loudness panel (D6); t4508, a live scenario with screenshots
- [ ] 4.2 The render preset's normalization and its report line (D8); t4505
- [ ] 4.3 Guide (`docs/guide/export.md` Loudness) and What's new
