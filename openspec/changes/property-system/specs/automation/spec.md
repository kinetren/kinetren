## MODIFIED Requirements

### Requirement: Link — a value drives another property, with a recalculation expression
`CurveSource::Link` SHALL address a source property and carry an optional recalculation expression. The address SHALL point to any event of the PROJECT within ONE reel and MUST NOT
cross the reel boundary in either direction: outward — because the reel would cease to be self-contained and the E-law (a nested item is identical to the expanded content) would
stop holding; inward — because public parameters of the composition already exist for that.
The common denominator of time for a link between DIFFERENT events is the TIMELINE tick: its own material position is converted to the timeline and back to the source's material by the same
function as in the rest of the program; outside the body of the source its extreme value is taken.
Within ONE event no conversion is needed — the domain is shared.
Non-numeric properties SHALL be driven derivatively: a flag — by threshold, a choice, text, media and colour — by snapshots at the marks of the VALUE axis of the leading property (between marks the previous
snapshot holds). A dependency cycle SHALL be rejected by validation through a traversal from ALL vertices with the path printed. Source resolution SHALL go in topological order once per build of
the renderer, before the audio stream; there is no computation in the callback.
**The resolvable sources of a link SHALL be enumerable by ONE function of the model over the passports** (`link_sources`), and that one list SHALL be what the interface's picker offers
and what validation explains addresses with; a NEW owner of sources SHALL appear in it with its passport and its address branch alone — never a second, per-place list. The address
text SHALL complete its own set: a nested composition's published handle SHALL be nameable as `pub<id>` (`12/pub0/radius`) both in parsing and in printing, and SHALL be readable as a
SOURCE — the instance's effective handle value, the override if there is one, the target's live value if not, computed in this reel so the boundary holds.
Why: the owner asked for "a view curve taken from another curve of the same event" and chose the address space of the whole project; the axis of the rig is the VALUE, not time, so a snapshot switches
the font the same way a number moves the size. The enumeration and the `pub<id>` form are the owner's з6 of 2026-12-25 (P4, the property system before the tracker): the model's ground stood
while the person's half did not — a picker that offered three of six owners and a published handle with no source form; the tracker that follows (`point-tracker`) joins this list by its
passport alone.

#### Scenario: A link inside an event and between events
- **WHEN** a property is driven by another property of the same event; then by a property of a DIFFERENT event placed elsewhere on the timeline, including under a trim and reversal
- **THEN** inside the event the values coincide at the same material tick; between events they coincide at the same TIMELINE tick; outside the body of the source its extreme value is taken
- **TEST** t702 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: A cycle is rejected with its path
- **WHEN** property A drives B and B drives A; then a cycle of length three through different events; then a property drives itself
- **THEN** validation rejects the document and prints the path; the search runs from all vertices, not from the root; a project without links is valid as before
- **TEST** t703 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: Non-numeric through thresholds and snapshots
- **WHEN** a number drives a flag through a threshold; a choice, text, a media reference and a colour are driven through snapshots at the marks
- **THEN** the flag switches at the threshold and does not flicker on equality; between marks the previous snapshot holds; below the first mark — the first snapshot; a snapshot of a non-numeric type into a numeric target is rejected by validation
- **TEST** t704 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: The reel boundary is not crossed
- **WHEN** a link is created from an event inside a reel to an event of the root, and back
- **THEN** both are rejected with the stated reason and a hint about public parameters; the E-law on a reel with links inside it holds byte for byte
- **TEST** t702b (`src/libs/kt-model/tests/links.rs`), t688 (`src/libs/kt-engine/tests/nest_param.rs`)

#### Scenario: The enumeration is one and complete
- **WHEN** `link_sources` is asked for a reel whose events carry effect slots with masks, event masks, a generator, a Geometry node, own attributes, and a nested composition with a published handle
- **THEN** every numeric passport row of those owners is listed with its address, its type and its caption; each address parses back through `LinkPath::parse` and matches `addr_type`; the asking event's rows stand first; nothing outside the passports is listed
- **TEST** t5104 (`src/libs/kt-model/tests/links.rs`)

#### Scenario: A published handle drives from outside its composition
- **WHEN** a row of an event follows `12/pub0/radius`, where event 12 is an instance of a composition with the handle `pub0`; first without an override, then with the instance's override set
- **THEN** the row follows the target's live value, then the overridden value; the value is computed in the reel that holds the instance; the E-law holds byte for byte on that reel; a `pub<id>` that names no handle is refused loudly with its address
- **TEST** t5105 (`src/libs/kt-model/tests/links.rs`)
