## ADDED Requirements

### Requirement: A fractional project exports at its own rate
An export of a project at a fractional rate SHALL write the stream at that rate (time base `den/num`). It SHALL write exactly
the frames of the project grid over the range (`ceil(duration · num / (den · TICK_HZ))`), each at its tick. The segment
writer, the GOP length and the render cache's manifest SHALL carry the fraction.

Why: the muxer already writes 24000/1001 as itself (t3601); the project's rate was the missing half (found-defects 823).

#### Scenario: A 29.97 project of one minute
- **WHEN** a 30000/1001 project of 60 s is exported to `.mp4` and probed
- **THEN** the stream's rate is 30000/1001, it holds 1799 frames whose timestamps are the grid's, and the sound lasts 60 s
- **TEST** t4197 (`src/libs/kt-engine/tests/export_options.rs`)
