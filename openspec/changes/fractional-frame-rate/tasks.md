# Tasks: fractional-frame-rate

> The owner's G11. Tests: t4190–t4197. ORDER: step 1 in pieces, each crate after its running branch merges; step 2 after
> the scan is green; step 4 released together with `project-scale` (one file version 12, design D4).

## 0. Notes

- [x] 0.1 proposal, design (D1–D7), deltas `time-model`, `project-format`, `export`; `openspec validate fractional-frame-rate --strict`

## 1. One constant (no behaviour change)

- [ ] 1.1 kt-time: `ticks_to_samples`, `samples_to_ticks`, `grain_tick`, the seconds helpers; the scanner t4190 red first
- [ ] 1.2 every product literal through them, crate by crate; the tests name the constant or use the helpers; t4190 green

## 2. The flip

- [ ] 2.1 `TICK_HZ = 360_000`, `AUDIO_BURST_TICKS = 7680`; `fps_grids_divide_tick_hz`, `audio_burst_step_is_exact`; t4191
- [ ] 2.2 seeds through `grain_tick` (`noise_seed`, VHS Tape's time, the noise generator, synthetic sources); t4194
- [ ] 2.3 the render cache's FORMAT, the media index's version, the moment-key salt; the plugin ABI version

## 3. The fraction

- [ ] 3.1 `Rate` in kt-time (kt-ffmpeg re-exports); `FpsGrid::new(Rate)`; `ProjectSettings.fps`, reel `fps`, templates; `validate`
- [ ] 3.2 the lists and the custom field; the first clip; t4196 and its live scenario
- [ ] 3.3 export, segments, `gop_frames`, the manifest; t4197
- [ ] 3.4 timecode by one function, drop-frame by default for 29.97/59.94; the project setting; t4195
- [ ] 3.5 OTIO: `RationalTime` at `TICK_HZ`, `grid_fps` with the fraction, `KtSettings.fps`

## 4. The file

- [ ] 4.1 version 12 holds 360 kHz ticks and `[num, den]` (with `project-scale` 2.1)
- [ ] 4.2 the import of ≤ 11 scales ×4 (the serde seed in the import door); walk the plugin passports for tick-unit rows; t4193

## 5. Close

- [ ] 5.1 What's new: a project can run at 23.976, 29.97 and 59.94, and footage at those rates no longer repeats frames
- [ ] 5.2 found-defects 823 closed; note F-SPD-005's verdict; registry `kkt-26.11.30-index.md` G11 moved
- [ ] 5.3 `finish.sh` (orchestrator), version in the report
