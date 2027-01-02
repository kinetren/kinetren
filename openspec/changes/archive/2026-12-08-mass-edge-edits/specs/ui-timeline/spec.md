## ADDED Requirements

### Requirement: The selection's edges trim together, each landing on its own material cut
A drag on the edge zone of an event that belongs to a selection of two or more events SHALL trim the same edge of every
selected event, in one undo step; a drag on an unselected event's edge SHALL select it alone and trim it. The shared
delta SHALL be bounded by each event's material, the minimum length and the time floor; the event that holds the others
SHALL be drawn red with an error-style hint naming it. During any edge drag, each moving edge SHALL also snap on its own
to the cuts of its material — where any event of the same media starts or ends in its source, mapped through this
event's own time map. When the dragged edge lands on a cut, having stepped over n of its own, every other selected edge
SHALL step over n of its own cuts the same timeline way, and a member with fewer SHALL stop all of them and be drawn red;
between cuts each edge SHALL snap to its nearest cut within the magnet's threshold. So edges of events of different
lengths each land on their own cut. Ctrl held during the drag SHALL turn all snapping off, as before. The status line SHALL say how many edges move and
how many sit on a cut.
Why: the owner, kkt-26.12.07 line 4 (J2), an edit of many events at once; his example (incidental: a phrase cut into words, some copied): "you want to extend them to the
original length from the left edge and from the right - shorten … and you have to fiddle by hand"; the trim took one event, and
the magnet did not know where a word had been cut.

#### Scenario: The owner's example in two drags
- **WHEN** a file with four words of 0.6, 0.9, 0.5 and 1.1 s is cut into four events; the 2nd and 4th are copied and pasted 10 s later; both copies are selected; one copy's left edge is dragged left about 0.7 s and released; then one copy's right edge is dragged left about 0.8 s and released
- **THEN** after the first drag each copy's left edge stepped one cut back in its own material (0.0 s and 1.5 s of material); after the second each copy's right edge stepped one cut back, ending where its own word began (0.6 s and 2.0 s); each drag was one undo step; the copies now show words 1 and 3
- **PATH** cut the phrase into words (S) → Ctrl+click the 2nd and 4th → Ctrl+C → playhead to 0:10 → Ctrl+V → Ctrl+click both copies → drag one copy's left edge left: both left edges move, each catches the start of the word before it, the status line reads "Edges that stepped: 2 of 2" → release → drag one right edge left: each catches the start of its own word → release → both copies are the odd words
- **TEST** t4470, t4470b (`src/apps/kt-app/src/mass_edges_tests.rs`), live scenario `mass_trim` (to be written, tasks 5.4)

#### Scenario: Cut steps: two cuts, a reversed member, one that runs short, and between cuts
- **WHEN** a selection's leader edge is dragged over two of its material's cuts; one member is reversed; then a member has only one cut that way; then the leader is let go between cuts
- **THEN** every edge steps two of its own cuts, the reversed one walking its material the other way; with the short member all stop after one step and it is drawn red; between cuts every edge takes the pointer's delta and catches only a cut within the magnet's reach
- **PATH** Ctrl+click the events → drag one edge over two cuts → every edge sits on its own second cut, the status line reads "Edges that stepped" → release
- **TEST** t4470b (`src/apps/kt-app/src/mass_edges_tests.rs`)

#### Scenario: A shared trim stops at the event that cannot go further
- **WHEN** three selected events, one of which has 0.2 s of material left past its end, get an end edge dragged right by 1 s
- **THEN** all three ends stop at +0.2 s; the one out of material is drawn red and the error hint names it; one undo step
- **PATH** Ctrl+click three events → drag one right edge right → all three move until one runs out of material, which turns red, the status line names it → release
- **TEST** t4471 (`src/apps/kt-app/src/mass_edges_tests.rs`)

#### Scenario: An unselected event's edge trims alone; Ctrl drops every snap
- **WHEN** two events are selected and a third, unselected, has its edge dragged; separately the selection's edge is dragged with Ctrl pressed after the drag began
- **THEN** the third is selected alone and only it is trimmed; the Ctrl drag moves every selected edge by exactly the pointer's delta with no snap
- **PATH** Ctrl+click two events → drag a third, unselected event's edge: only it trims and it alone is selected → Ctrl+click the two again → drag one's edge, then press Ctrl: the edges follow the pointer exactly, no snap line
- **TEST** t4472 (`src/apps/kt-app/src/mass_edges_tests.rs`)

### Requirement: Shift+click on an event selects the run up to it
Shift+click on an event SHALL select the run of events from the last clicked event to it on its track, both ends and
their link partners included, as Shift+click selects a run of bin cards and of curve segments; with no last clicked
event it SHALL act as a click. It SHALL be a convenience (no undo step, no asterisk) and the status line SHALL say the
count.
Why: paired places behave the same (checklist 17): the bin and the curves read Shift+click as a run, the timeline read
it as a plain click; a block of adjacent events for a move, a delete or a shared trim took a click each.

#### Scenario: Shift+click selects the run on the track
- **WHEN** a track holds eight events and another track two; the 2nd event is clicked, then the 7th Shift+clicked; then the other track's 1st event is clicked and its 2nd Shift+clicked
- **THEN** the 2nd–7th are selected and the status line says six; then only the other track's two; the undo depth did not change
- **PATH** click the 2nd event → Shift+click the 7th: the six between light up, the status line reads "selected: 6" → click an event on another track → Shift+click its neighbour: those two only
- **TEST** t4473 (`src/apps/kt-app/src/mass_edges_tests.rs`)

### Requirement: Fill to the neighbour and trims to the playhead act on the whole selection
A double click on an event's edge zone SHALL grow that edge until it touches the neighbouring event on its track, or to
its material's end if that comes first; on a selected event every selected event's same edge SHALL do the same, each to
its own neighbour, in one undo step; the body's double click SHALL keep opening the effects window. An edge already
touching, or at a transition, SHALL be left and said in the status line. Trim start to the playhead, Trim end to the
playhead and Extend to the playhead SHALL act on every selected event, and the status line SHALL name how many the
playhead does not reach.
Why: J2's class — "extend to the next clip" is asked for in every editor and offered by none; the trims to the playhead
took one event (`require_one_selected`).

#### Scenario: Double-click an edge fills each selected event to its neighbour
- **WHEN** three selected events each have a gap of 0.3, 0.5 and 1.0 s before the next event on their tracks, the last with only 0.4 s of material left; one of them has its right edge zone double-clicked
- **THEN** one undo step: the first two touch their neighbours, the third grew 0.4 s and the status line says it ran out of material; nothing after them moved
- **PATH** Ctrl+click three events → double-click one's right edge → all three grow to their neighbours → the status line names the one that ran out of material
- **TEST** t4475 (`src/apps/kt-app/src/mass_edges_tests.rs`)

#### Scenario: Trims to the playhead on a selection
- **WHEN** four selected events, three crossing the playhead at 5 s; Trim end to the playhead; then Ctrl+Z and Extend to the playhead
- **THEN** the three crossing it end at 5 s and the status line says one does not reach it; after Extend, each event's nearest edge stands at 5 s, the one before the playhead grown to it
- **PATH** Ctrl+click four events → playhead to 0:05 → right-click one › Trim end to playhead: three end there, the status line says one does not reach → Ctrl+Z → Extend to playhead: each nearest edge stands at 0:05
- **TEST** t4476, and with auto-ripple armed t4480 (a selection's inward trims close up, an outward one is refused with its reason), t4481 (one outward Extend opens time) (`src/apps/kt-app/src/mass_edges_tests.rs`)
