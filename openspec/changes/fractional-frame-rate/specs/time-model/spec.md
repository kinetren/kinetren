## RENAMED Requirements

- FROM: `### Requirement: Unit of time — tick 1/90000 s, integer i64`
- TO: `### Requirement: Unit of time — tick 1/360000 s, integer i64`

- FROM: `### Requirement: Audio burst — 1024 frames at 48 kHz = 1920 ticks, conversion is exact`
- TO: `### Requirement: Audio burst — 1024 frames at 48 kHz = 7680 ticks, conversion is exact`

## MODIFIED Requirements

### Requirement: Unit of time — tick 1/360000 s, integer i64
All internal engine time and the project format SHALL be expressed in ticks (`Tick`, i64, `TICK_HZ` = 360 000 per second).
Milliseconds and floating-point seconds are allowed only at the UI and debug boundary. Negative ticks are valid and are
divided with floor semantics.

A frame rate SHALL be a fraction (`Rate { num, den }`). A grid SHALL be built only for a rate whose frame is a whole number
of ticks (`TICK_HZ · den % num == 0`), and every other rate is refused.

Why: 360 kHz makes a frame of every rate a camera writes a whole number of ticks:

- 24/25/30/48/50/60/120;
- 23.976, 29.97, 59.94 and 119.88 (15015, 12012, 6006, 3003 ticks).

So no conversion accumulates error, and frames stay of equal length. 90 kHz held 29.97 only (the owner, 2026-11-30, Q81:
"fractional rate. I am for breaking changes if that is simpler").

#### Scenario: Frame grids of all rates are integer
- **WHEN** a frame grid is created for 24, 25, 30, 48, 50, 60, 120, 24000/1001, 30000/1001, 60000/1001 and 120000/1001
- **THEN** each frame step is a whole number of ticks (15000, 14400, 12000, 7500, 7200, 6000, 3000, 15015, 12012, 6006, 3003), `frame_start(frame_index(t)) ≤ t` for every t, and a rate whose frame is not whole is refused
- **TEST** `fps_grids_divide_tick_hz` (`src/libs/kt-time/src/lib.rs`), t4191 (`src/libs/kt-time/src/lib.rs`)

#### Scenario: Negative time rounds down
- **WHEN** a tick is negative and is converted to a frame or burst index
- **THEN** the index is computed by floor division (`div_euclid`), not by truncation toward zero
- **TEST** `negative_ticks_floor_correctly` (`src/libs/kt-time/src/lib.rs`)

#### Scenario: The range is half-open
- **WHEN** a tick range is checked for membership, intersection and length
- **THEN** the start is included, the end is excluded; an empty range intersects nothing
- **TEST** `range_semantics_half_open` (`src/libs/kt-time/src/lib.rs`)

### Requirement: Audio burst — 1024 frames at 48 kHz = 7680 ticks, conversion is exact
The audio burst SHALL equal 1024 frames at 48 kHz, that is exactly 7680 ticks. Tick↔sample SHALL be computed as
`ticks * 48000 / TICK_HZ` (ratio 2/15) without floating point. The constants `TICK_HZ`, 48000 and 1024 are consistent and
MUST NOT be changed separately.

#### Scenario: The burst boundary is one-to-one with the sample number
- **WHEN** a burst number is converted to a tick, and the tick back to a sample number
- **THEN** the result matches the original with no remainder
- **TEST** `audio_burst_step_is_exact` (`src/libs/kt-time/src/lib.rs`)

#### Scenario: 48 kHz frames are exact only for multiples of 8
- **WHEN** an audio frame count is converted to ticks and back
- **THEN** the identity holds if and only if the frame count is a multiple of 2 (ticks that are multiples of 15); clip boundaries live in ticks, and the engine floors them into frames exactly once; the `t4_*` boundaries set as multiples of 8 stay exact
- **TEST** the `t4_*` family (`src/libs/kt-engine/tests/fx.rs`) and `src/libs/kt-engine/tests/audio_engine.rs`

## ADDED Requirements

### Requirement: The tick rate is written in one place
No product code outside kt-time SHALL write the tick rate or a ratio derived from it as a literal: not 90 000 or 360 000,
not a float division by one, not the samples-to-ticks ratio. It SHALL use `TICK_HZ` and kt-time's conversion functions.
A seed taken from a time SHALL take it through `grain_tick`, the time at 1/90000 s, so that grain does not change with the
unit.

Why: the unit changed once (90 kHz → 360 kHz, fractional-frame-rate). A literal left behind is a 4× error on its path, and
a seed taken from the raw tick would change the look of every project with grain.

#### Scenario: No literal tick rate outside kt-time
- **WHEN** the scanner reads every product source outside kt-time (its own matcher first proven on lines it must and must not name)
- **THEN** it finds no literal tick rate, no division by one and no bare samples-to-ticks ratio
- **TEST** t4190 (`src/apps/kt-cli/tests/tick_literals.rs`)

#### Scenario: The grain of an existing project is unchanged
- **WHEN** a version 11 project with Noise, VHS Tape, the camera sensor and the noise generator is imported and its frames rendered
- **THEN** every seed equals the one the version 11 build computed for the same moment, and the frames are within their classes of the stored frames taken before the flip
- **TEST** t4194 (`src/libs/kt-engine/tests/golden_export.rs`)

### Requirement: The timecode of a fractional rate
The timecode SHALL be computed by one kt-time function for display, parsing, generators and title text:

- 29.97 and 59.94 count drop-frame by default (frames 0–1, or 0–3, skipped at each minute not divisible by ten; `;` before
  the frames), and a project setting chooses non-drop;
- 23.976 and 119.88 count at 24 and 120, non-drop;
- a whole rate counts at itself.

Why: a fractional rate's timecode either drifts from the clock (non-drop) or skips labels (drop-frame). Vegas and Premiere
default to drop-frame for 29.97, so a time read off the timeline matches a clock.

#### Scenario: Drop-frame values
- **WHEN** frames 1799, 1800, 17982 and 107892 at 30000/1001 drop-frame, and frame 86400 at 24000/1001, are formatted and parsed back
- **THEN** they read `00:00:59;29`, `00:01:00;02`, `00:10:00;00`, `01:00:00;00` and `01:00:00:00`, and parse back to the same frames
- **TEST** t4195 (`src/libs/kt-time/src/lib.rs`)
