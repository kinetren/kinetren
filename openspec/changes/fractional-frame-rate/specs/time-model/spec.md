## ADDED Requirements

### Requirement: A project's frame rate may be a fraction, on the same tick
A project and a composition SHALL have a rate `num/den`; frame n SHALL start at `floor(n · 90000 · den / num)` ticks, an exact function of
n, so 29.97 is whole and 23.976 and 59.94 return to whole ticks every 4 and 2 frames, never drifting; integer rates SHALL give today's
values exactly; no code SHALL add a constant frame step outside the grid's functions.
Why: the owner, `kkt-26.11.30.txt` line 16: "п.1. дробная частота. я за breaking changes если это проще."

#### Scenario: The grid at every rate
- **WHEN** frames 0…100 000 are placed at 24, 25, 30, 60, 30000/1001, 24000/1001 and 60000/1001
- **THEN** integer rates equal `n · 90000 / fps`; 30000/1001 is 3003 ticks a frame; 24000/1001 differs from the exact time by less than one tick at every frame and is exact every 4th; `frame_index(frame_start(n)) == n` everywhere
- **TEST** t4415 (`src/libs/kt-time/src/lib.rs`)

#### Scenario: No constant step outside the grid
- **WHEN** the guard scans the crates
- **THEN** no `frame_step()` is used as a multiplier outside `kt-time`
- **TEST** t4416 (`src/apps/kt-cli/tests/dist_guard.rs`)

#### Scenario: The file and the first clip
- **WHEN** a 23.976 clip is dropped into an empty project, the project is saved and read, and an integer project is saved
- **THEN** the project's rate is 24000/1001 with no notice; it reads back equal with the next version; the integer project's file is byte-equal to before
- **TEST** t4417 (`src/libs/kt-model/tests/project_file.rs`)

#### Scenario: Drop-frame timecode
- **WHEN** a 29.97 project's playhead stands on frame 1800
- **THEN** the timecode reads `00:01:00;02` with drop-frame (frames ;00 and ;01 of that minute are skipped) and `00:01:00:00` without
- **PATH** File › Project settings… → frame rate 29.97 → OK → step to frame 1800 (Ctrl+L, type the frame) → the field reads 00:01:00;02 → Project settings › untick Drop-frame → it reads 00:01:00:00
- **TEST** t4418 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: An hour of 23.976 renders in sync
- **WHEN** a one-hour 23.976 project with a clap every minute is rendered
- **THEN** the file has 86 314 frames at 24000/1001 and every clap's frame and sound coincide within one frame
- **TEST** t4419 (`src/libs/kt-engine/tests/fractional_rate.rs`)
