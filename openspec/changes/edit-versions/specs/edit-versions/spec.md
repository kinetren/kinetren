# Spec delta: edit-versions

## ADDED Requirements

### Requirement: A version is a deliverable composition, made in one step
"Make a version" SHALL create a composition with its own frame, markers and length limit, filled with the chosen events as shared
pieces (each a composition placed both in the main edit and in the version, the main edit rendering the same before and after) or as
copies on choice; a deliverable SHALL never be removed as unused, SHALL be listed in the render window and SHALL render by itself; no
control SHALL be added above the timeline.
Why: the owner, `kkt-26.11.30.txt` line 19: "several things displease me about the approach that some separate crap appears above the timeline …
I am not against some logic like compositions or the compositions themselves".

#### Scenario: A Short from three moments
- **WHEN** three runs of events are selected and "Make a version" makes "Short" 9:16 with a 60 s limit, then a title inside one shared piece is changed in the main edit
- **THEN** the Short holds the three pieces in order; the main edit renders byte-identically to before the step; the changed title shows in both; "Remove unused reels" keeps the Short
- **TEST** t4370 (`src/libs/kt-model/tests/versions.rs`), t4371 (`src/libs/kt-model/tests/versions.rs`)

#### Scenario: Copies stay their own
- **WHEN** the same is made "as copies" and a copy is changed
- **THEN** the main edit does not change
- **TEST** t4372 (`src/libs/kt-model/tests/versions.rs`)

#### Scenario: One press renders all
- **WHEN** the render window lists the project and the Short, both checked
- **THEN** two files are written, each at its frame and length, named by the deliverable
- **TEST** t4373 (`src/apps/kt-app/src/layout_tests.rs`), t4374 (`src/libs/kt-engine/tests/versions_render.rs`)

#### Scenario: Made by mouse
- **WHEN** the person selects events, makes a version and enters it
- **THEN** the bin shows a deliverable card; entering it is entering a composition; nothing new stands above the timeline
- **PATH** select three events → right-click › Make a version… → name "Short", frame 9:16, limit 60 s → OK → a card "Short" with the deliverable mark in the bin → double-click it → the composition path shows "Short" and the 9:16 frame → File › Render… → the list shows the project and Short
- **TEST** t4381 (`src/apps/kt-app/src/reach_tests.rs`), planned live scenario `edit_versions`

### Requirement: Versions and their files
Deliverables, composition markers, anchors, units and context overrides SHALL raise the `.kt` version by content; a project without
them SHALL be written byte for byte as before; "export all" to OTIO SHALL write one timeline per deliverable.
Why: R.70's rules.

#### Scenario: By content and through the door
- **WHEN** a project without deliverables is saved, then one with a Short and an anchored title, then exported all to OTIO
- **THEN** the first is byte-equal to before; the second takes the next version and reads back equal; two `.otio` files are written
- **TEST** t4382 (`src/libs/kt-model/tests/project_file.rs`), t4383 (`src/libs/kt-otio/tests/versions.rs`)

### Requirement: A deliverable at rest costs nothing
Nothing SHALL run for a deliverable that is not shown; a context SHALL be resolved only when a frame is planned.
Why: the idle rule.

#### Scenario: Idle with a Short
- **WHEN** a heavy project with a Short is paused and the mouse moves over the timeline
- **THEN** no frame is asked and nothing is resolved
- **TEST** t4384 (`src/apps/kt-app/src/idle_tests.rs`)
