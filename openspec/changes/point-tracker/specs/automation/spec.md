## ADDED Requirements

### Requirement: A link reads a tracker's channels
A link SHALL be able to read a tracker's channels — a point's place on the canvas and in the source, its confidence, with
two points the turn and the scale, and the geometry that would hold it still — by the address of the owning event and
its tracker (`<event>/tracker<id>/p1.x`, the form `mask<id>` and `fx<slot>` have); the canvas channels SHALL be computed by
the event's placement — one arithmetic, `kt_model::placement`, moved from kt-fx, which calls it. Between material frames
the value SHALL be interpolated linearly, and a frame below the tracker's confidence threshold SHALL hold the last good
sample. The apply gestures (attach an event, an effect centre, a corner pin, attach a mask, stabilize) SHALL
write ordinary links whose expression only keeps the
consumer where it stands at the current frame; a shape mask SHALL be carried by a reference to the tracker
(`Mask.attached`), and a wand's seed SHALL ride a tracker by a link on its rows, its own following untouched. Each
gesture SHALL be one undo step.
Why: the owner's T1 "to bind one thing to another"; F-MSK-005 — one track, many consumers. The Geometry owner the
gestures write to is `geometry-curves`' ("The Geometry node leads a link as an effect does").

#### Scenario: One track drives three consumers
- **WHEN** a tracked point is applied to another event's position, to a Pixelate's centre and to a mask, and the project is played and exported
- **THEN** at every frame the three follow the point (each within 0.5 px of the mapped sample), they stay where they stood at the apply frame, and the links are listed and removable in the curve editor; preview and export are equal
- **TEST** t3523 (`src/libs/kt-engine/tests/tracker_links.rs`)

#### Scenario: Four points pin a screen and two stabilize
- **WHEN** four points tracked on a fixture's moving quadrilateral are applied as Corner Pin, and two points of a shaking fixture are applied as Stabilize
- **THEN** the pinned layer's corners match the quadrilateral within 0.5 px; the stabilized frames' feature stays within 0.5 px of its reference position and rotation within 0.1°
- **TEST** t3524 (`src/libs/kt-engine/tests/tracker_links.rs`)

#### Scenario: A wand's seed rides a tracker
- **WHEN** a wand's seed rows `s<id>.x` and `s<id>.y` are linked to a tracked point with the offset of the link frame, the tracked event is moved, and the seed's own following is switched off and on
- **THEN** the seed's handle and its region stand on the tracked point at every frame; the link is listed in the curve editor and removable; the seed's own following does what its switch says and nothing more
- **TEST** t4905 (`src/libs/kt-engine/tests/tracker_links.rs`)
