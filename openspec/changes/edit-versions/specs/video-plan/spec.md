## ADDED Requirements

### Requirement: Placement, size and wrap adapt to the frame they are rendered in
Every picture event SHALL be resolved in the context of the frame it is rendered in — the frame's size, aspect, short side and safe
area, the deliverable and the frame format — so a shared piece placed in two frames is resolved once per frame; placement rows SHALL
accept units relative to the frame, its short side or its safe area, and an anchor to a corner of the frame or its safe area with a
margin; every text SHALL keep its share of the short side, wrap inside the safe width, never go below its readable floor (narrowing its
wrap first) and stay inside the safe area, and a text that cannot fit SHALL be named in the render list; a value MAY be overridden for one
context, and formulas SHALL read the context's variables.
Why: the owner, `kkt-26.11.30.txt` line 19: "we have no mechanism of adaptivity - like, the same text will be in two variants - but it is in the
same shorts and must be read and so on. this is a small example"; no rule is keyed to one event kind (kkt-26.11.29).

#### Scenario: A shared piece in two frames
- **WHEN** a shared piece with a lower-third title anchored bottom-left of the safe area is rendered in 1920×1080 and in the 1080×1920 Short
- **THEN** in both the title's box stands at the safe area's bottom-left corner with its margin; its letters are the same share of the short side; "Interview recorded in Vladivostok" wraps to two lines in the Short and stays one in the main edit
- **TEST** t4375 (`src/libs/kt-model/tests/context.rs`), t4377 (`src/libs/kt-media/tests/title_context.rs`)

#### Scenario: Anchors and units on any event
- **WHEN** a still (picture in picture) is anchored top-right of the frame at 4 % margin, and a clip's position is in safe-area units, in both frames
- **THEN** each stands where its anchor and unit say in both frames with no override
- **TEST** t4376 (`src/libs/kt-model/tests/context.rs`)

#### Scenario: The readable floor and the overflow
- **WHEN** a long title at a small size meets the Short, and a title too long for the safe area at the floor
- **THEN** the first narrows its wrap and keeps the floor size; the second is named in the render list as not fitting, nothing is cut
- **TEST** t4377 (`src/libs/kt-media/tests/title_context.rs`)

#### Scenario: Only here
- **WHEN** a value is edited with "Only here" in the Short, and a formula reads `aspect`
- **THEN** the main edit keeps its value; the formula gives 1.78 in the main edit and 0.56 in the Short
- **TEST** t4378 (`src/libs/kt-model/tests/context.rs`), t4379 (`src/libs/kt-model/tests/formula.rs`)

#### Scenario: The walk's rows
- **WHEN** a Pan 3D camera set to keep horizontal coverage, an event grid with a cell override and a subtitle are rendered in both frames
- **THEN** the camera covers the same width in both, the grid uses its override in the Short, the subtitle sits above the safe bottom in both
- **TEST** t4380 (`src/libs/kt-engine/tests/context_render.rs`)
