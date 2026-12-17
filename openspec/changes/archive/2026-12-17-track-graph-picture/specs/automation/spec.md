## ADDED Requirements

### Requirement: The speed of an event is its own read's
The map from an event's time to its material (the render, the waveform, the filmstrip, a cut's anchor, the
trims, the pair's shared speed) SHALL be made by the warp that stands on every path from the Source to the
Output. A warp in an arm SHALL move only that arm. A slot the program itself adds to a chain that branches
SHALL join its trunk, and the curves, switches, masks, links and published parameters SHALL stay on their
slots.

Why: a Slowed in an arm bent the waveform and moved a cut's anchor of an event that plays straight; adding
Slowed to the sound of a pair whose picture branches was refused whole.

#### Scenario: A Slowed in an arm
- **WHEN** an event's Slowed stands in an arm, past the join of a layer-extended chain, or in an arm of a layer's sound
- **THEN** the map is linear, slowed, and the layer does not slow the picture, in that order
- **TEST** t3255 (`src/libs/kt-model/tests/fx_graph.rs`)

#### Scenario: A layer's Slowed over a branched event
- **WHEN** a layer adds Slowed to an event whose chain branches
- **THEN** the event reads its source slowed, once, and its graph is the picture's
- **TEST** t3257 (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: The program's own slot
- **PATH** An event whose picture branches, linked to its sound → add Slowed to the sound → the picture slows with it, its branches as they were → undo → Freeze frame at the playhead → the piece stands
- **WHEN** the pair's speed, a device's stream half or a frame hold adds a slot to a branched chain
- **THEN** the slot stands on the trunk and everything addressed by a slot stays on its effect
- **TEST** t3256 (`src/libs/kt-model/tests/fx_graph.rs`)
