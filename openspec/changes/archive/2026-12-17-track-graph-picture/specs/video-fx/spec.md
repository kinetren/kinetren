## ADDED Requirements

### Requirement: A chain's wiring runs wherever the chain runs
The picture of a chain whose effects branch SHALL be that of its graph on every carrier: an event, a
composition instance, a layer over its target, a baked layer and a video track. The wiring SHALL be part of
every key that names the picture; a chain that is a line SHALL keep the key it had.

Why: found-defects 1067 — a track's branches rendered as the line of its slots, and moving a wire changed
nothing.

#### Scenario: A track's branches
- **PATH** Open the window of a video track → add Blur and Duotone → start an arm from the Source → a Merge of the two → the preview shows the arms merged, as on an event → move the wire of an arm to the other effect → the preview changes
- **WHEN** a video track's chain branches and a wire is moved
- **THEN** the picture is the graph's, byte for byte the same graph's on the track's one event, and the composite's key follows the wire
- **TEST** t3396 (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: Every carrier
- **WHEN** one branched chain stands on an event, an instance, a layer, a baked layer and a track
- **THEN** the five pictures are equal and none is the line's
- **TEST** t3254 (`src/libs/kt-engine/tests/fx_graph_render.rs`)
