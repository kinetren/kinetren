# Tasks: fractional-frame-rate

> DESIGN ONLY until the orchestrator's go. Tests t4415–t4419.

- [ ] 1.1 `FrameRate`, the grid as a function; integer rates byte-identical; t4415 (`src/libs/kt-time/src/lib.rs` tests)
- [ ] 1.2 the callers in their three forms; the guard; t4416 (`src/apps/kt-cli/tests/dist_guard.rs`)
- [ ] 2.1 the settings list, the first clip's rate, a composition's own rate; format by content; t4417 (`src/libs/kt-model/tests/project_file.rs`)
- [ ] 2.2 drop-frame timecode on the ruler, the field and counters; t4418 (`src/apps/kt-app/src/layout_tests.rs`, PATH)
- [ ] 2.3 the render of a 23.976 project: frame count, rate, sync with the sound over an hour; t4419 (`src/libs/kt-engine/tests/fractional_rate.rs`)
- [ ] 3.1 What's new; F-SPD-005 verdict; found-defects 823 closed; registry G11
