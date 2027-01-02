## ADDED Requirements

### Requirement: The export reports the picture beside the loudness
The export pass SHALL measure, from the frames it already reads back and without steering anything, black
spans, frozen spans where the timeline intends no hold, frames with more than 1 % of samples above the legal
white, and spans with more than three large luminance flashes within one second, and SHALL report them with
their times beside the loudness; the same project SHALL give the same report on every run.
Why: the owner, v26.10 T15 — "for video there is no such assessment?"; invariant 11.

#### Scenario: Synthetic mistakes are reported, intended holds are not
- **WHEN** a project with 1 s of black, 2 s of footage that repeats one frame, a still (a generator) for 3 s, a speed-0 hold, a super-white passage and a 5 Hz strobe is exported twice, then with flashing and levels off
- **THEN** the report lists the black span, the frozen span, the super-white span and the flashing span at their times; the still and the speed-0 hold are not reported; the two reports are equal; with two checks off neither is computed and the others are unchanged
- **TEST** t3908, t4406 (`src/libs/kt-engine/tests/picture_check.rs`)

#### Scenario: A device export measures on the card and keeps its surfaces
- **WHEN** a project whose second second is black is exported through a device encoder's own surfaces with every picture check on, then by upload, then with every check off
- **THEN** every frame is drawn into the surfaces and none goes through host memory; the report is measured and lists the black span as the upload export does; with the checks off the report is empty and unmeasured
- **TEST** t3753 (`src/libs/kt-engine/tests/export_options.rs`)

#### Scenario: A small change is not frozen on the card
- **WHEN** a flat grey picture where only a one-pixel dot moves two rows a frame is exported through the surfaces and by upload, then the same picture with the dot standing still
- **THEN** neither way reports a frozen span for the moving dot; both report one for the still picture
- **TEST** t3753b (`src/libs/kt-engine/tests/export_options.rs`)
