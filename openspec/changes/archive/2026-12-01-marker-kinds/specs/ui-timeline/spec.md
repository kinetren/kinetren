## ADDED Requirements

### Requirement: Markers have kinds and the program's never mix with the person's
A marker SHALL have a kind — Mine, Chapter, Check, Speech or Section; every marker a person makes and every marker of a file
written before SHALL be Mine; the program SHALL make only its own kinds, a new run of a check SHALL replace that check's markers
and none other, and no program action SHALL change or remove a Mine marker; each kind SHALL be drawn as itself and be shown or
hidden by the ruler's Show menu, and navigation and snapping SHALL use the shown kinds.
Why: the owner, `kkt-26.11.30.txt` line 8: "we probably need to introduce marker typing, so as not to get tangled in one's markers and not make a
mess"; line 23: "The marker's kind «Chapter» (rec.)".

#### Scenario: A check replaces its own markers only
- **WHEN** a project has three Mine markers and two Chapter markers, the black-frames check marks four places, then runs again and marks two, and one Check marker is kept as mine
- **THEN** after the second run there are two Check markers of that check and the five of the person; the kept one is Mine and stays through the next run; a Check marker that would land on a Mine marker's tick stands a frame after it
- **TEST** t4400 (`src/libs/kt-model/tests/markers.rs`)

#### Scenario: Kinds survive the exchange door
- **WHEN** a project with markers of every kind is exported to OTIO and imported back
- **THEN** every marker comes back with its kind; a Chapter is also a plain marker for a foreign editor
- **TEST** t4401 (`src/libs/kt-otio/tests/convert.rs`)

#### Scenario: Shown kinds, navigation and the snap
- **WHEN** Checks are hidden by the Show menu and the person presses D and drags an event near a hidden Check marker
- **THEN** D skips the hidden marker and the drag does not snap to it; the ruler's hint counts each kind
- **PATH** right-click the ruler → Show › untick Checks → the triangles disappear → press D → the playhead jumps past the hidden check to the next shown marker → drag an event near where a triangle was → it does not snap there → point at the ruler → the hint reads "Mine 3 · Chapters 2 · Checks 4 (hidden)"
- **TEST** t4402 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A kind is chosen by mouse
- **WHEN** the person turns a Mine marker into a Chapter, keeps a Check marker as his own, and removes the markers of that check's run
- **THEN** the first is drawn as a chapter pennant, the second as his flag; each is one undo step; the run's markers go and his stay
- **PATH** right click a marker's flag → Kind › Chapter → the flag becomes a pennant → right click a Check triangle → Keep as mine → it becomes a plain flag → Ctrl+Z twice → both as before → right click the triangle → Remove every marker of this run → the triangles are gone, the flags stay
- **TEST** t4403 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `marker_kinds`

#### Scenario: Ripple with markers moves every kind
- **WHEN** the markers after an edit point — Mine, Chapter and Check — are moved by a freed length, as the ripple's "with markers" modes move them (`MoveMarker`)
- **THEN** all of them move by that length, each keeping its kind
- **TEST** t4404 (`src/libs/kt-model/tests/markers.rs`)
