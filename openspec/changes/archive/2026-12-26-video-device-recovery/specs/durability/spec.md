# Spec Delta

## ADDED Requirements

### Requirement: The crash report names the video device's last loss
The crash report (`kt-app-crash.txt`) SHALL carry, under the heading "--- the video device ---", the
last block of a video device's loss of the session when there was one (telemetry, "A loss of a video
device is one block in the journal and one event of the trace") and the number of losses before it;
with no loss in the session the heading SHALL NOT stand. The block SHALL be held outside the player and
the model, as the flight recorder is: the panic hook has the right to read it and nothing else.
Why: a real loss of the window's own device ends in a panic of the UI thread (egui-wgpu 0.36.1 handles
a lost surface and no lost device) — the crash window follows, and its report is the one place the
person sends; the loss is written before the panic, for the device's callback fires first.

#### Scenario: The program dies after a loss of the video device
- **WHEN** a video device was lost in the session and the program panics later
- **THEN** the report carries the block under its heading, after the flight recorder, with the number of losses
- **TEST** t4665 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: No loss, no heading
- **WHEN** the program panics and no video device was lost in the session
- **THEN** the report has no heading of the video device
- **TEST** t4665 (`src/apps/kt-app/src/journal.rs`, its second scene)
