## ADDED Requirements

### Requirement: Every curve of an event obeys the rules of its curves
A rule about an event's curves (a formula or a link resolved, a link checked against the reel's boundary, the
keys moved with the anchor of a cut piece or of a layer's other source, the keys stretched by a trim) SHALL
hold for the effects', the generator's, the leading Geometry node's and the masks' curves alike. A file that
holds a Geometry curve whose leader is gone SHALL open with the curve's keys.

Why: found-defects 838 — a formula on Position did nothing, and a cut of a slowed event left its Geometry's
animation behind.

#### Scenario: A formula and a link on a Geometry row
- **WHEN** a row of the Geometry node is led by a formula over its keys, and another by an effect of a neighbour
- **THEN** both resolve, a link out of the reel is refused, and a file with a leaderless one opens
- **TEST** t3258 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: The keys move together
- **WHEN** a warped event is cut, a layer gives an event another source, or a trim stretches the automation
- **THEN** the keys of the four lists move by one rule
- **TEST** t3259 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: The frame stands where the formula puts the picture
- **PATH** Select a video event → open its effects window → the Geometry node → the Position row's curve → type `k * 4` in the formula field → the picture moves → the frame over the picture stands on it
- **WHEN** a Geometry row is led by a formula
- **THEN** the frame over the picture and the render read the same value
- **TEST** t3260 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: The Geometry node leads a link as an effect does
A link's address SHALL be able to name a parameter of the leading Geometry node of a video event (`<event>/geometry/<parameter>`):
its live curve, or its value where it has none. The node as a leader SHALL obey the rules of every leader — it is
resolved before its follower, a circle through it is refused, a sound event has none — and the link menu SHALL offer its rows.

Why: found-defects 838, the leader's half — the form draws the node's curves beside the effects', and the menu did not name them.

#### Scenario: The node's zoom leads another row
- **WHEN** a row follows the zoom of a neighbour's Geometry node, another row follows that row, and a sound event is asked for a zoom
- **THEN** both rows resolve, a circle through the node is refused, and the sound event gives nothing
- **TEST** t3267 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: The link menu offers the node's rows
- **PATH** Select a video event → open its effects window → the Geometry node → the Position row's curve → the link menu → this event → "Geometry: Zoom" → the picture moves by the zoom
- **WHEN** the link menu opens on a project with a video event
- **THEN** it lists the Geometry rows by addresses the model reads, and the one picked leads the row
- **TEST** t3268 (`src/apps/kt-app/src/layout_tests.rs`)
