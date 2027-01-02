## ADDED Requirements

### Requirement: The project's rate is a fraction, and the first clip sets it
A project's and a reel's frame rate SHALL be a fraction (`[num, den]` in the file). Every rate whose frame is a whole
number of ticks SHALL be accepted (capability `time-model`), and `validate` SHALL name any other.

- The settings window, the welcome window and the render dialog SHALL offer 23.976, 24, 25, 29.97, 30, 48, 50, 59.94, 60,
  119.88 and 120.
- A typed `29.97` (and its kin) SHALL mean the exact 1001 fraction.
- The first clip placed in an empty project SHALL set the project to its rate when that rate's frame is whole. Otherwise
  the project keeps its rate and says so.

Why: the owner, 2026-11-30 (Q81): "item 1. fractional rate". With a whole rate, footage at 23.976, 29.97 or 59.94 repeated a
frame every 17 to 42 s.

#### Scenario: A 23.976 clip sets the project and every frame is shown once
- **WHEN** a ten-minute 24000/1001 clip is dropped into an empty project, and its frames are stepped through
- **THEN** the project's rate reads 23.976, no notice about the rate appears, and every source frame is shown exactly once, with no frame repeated or skipped
- **PATH** an empty project → drag a 23.976 clip onto the timeline → the status says nothing about the rate, Project settings read 23.976 → step with the arrow keys → the counter advances one source frame each press
- **TEST** t4196 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: The import of a project of version 11 or lower scales its time
The import of a project file of version 11 or lower SHALL multiply every time value by 4 (90 kHz to 360 kHz ticks) and read
its whole rate as `[fps, 1]`. Every time value means:

- the model's ticks and tick ranges;
- the passthrough's kt metadata;
- every plugin parameter whose passport unit is a tick count.

Values in seconds, in frames or without a unit SHALL NOT be touched. The imported project SHALL play and render as the old
file did.

Why: the tick became four times finer (fractional-frame-rate); the owner's rule R.67 puts an old form's repair into the
import, and version 12 is shared with `project-scale`, so a person imports a project once.

#### Scenario: A version 11 project imports at four times the ticks
- **WHEN** a version 11 project with events, transitions, curves, markers, a loop region, reels, a morpher and the passthrough is imported, and its audio and a frame rendered
- **THEN** every time value is four times the file's, the rate is `[25, 1]`, the audio equals the version 11 build's byte for byte, and the frame is within its class
- **TEST** t4193 (`src/libs/kt-otio/tests/project_scale.rs`)
