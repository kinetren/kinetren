## ADDED Requirements

### Requirement: A frame hold is synced or a picture, holds a composition, and inserts only in ripple mode
"Hold this frame" SHALL offer two kinds. **Synced** SHALL pause the event's own material map at the playhead's frame for
the hold's length, with no copy, so the event's effects, masks, curves and a composition's insides act on the held frame
and every later edit reaches it. **As a picture** SHALL put the frame rendered by the export's pass in its place as a
still that never changes. Both kinds SHALL work on every event kind, compositions included. With ripple off the hold
SHALL take the event's next length of time and move nothing else; with ripple on it SHALL insert and ripple. The sound
over a hold SHALL be silence. "Copy frame" SHALL render the playhead's frame into a still card and put a 2 s event of it
into the clipboard.
Why: the owner, kkt-26.12.05 H30; Q90 (G20); checklist rules 18 and 34.

#### Scenario: A synced hold follows later edits
- **WHEN** an event with a blur is held (synced) at 3 s, then the blur's radius is changed, and the event is split before the hold
- **THEN** the held 2 s show the frame at 3 s with the new radius; after the split the hold is on the piece holding that frame; the sound over it is silence
- **TEST** t4420 (`src/libs/kt-model/tests/holds.rs`), t4421 (`src/libs/kt-engine/tests/holds.rs`)

#### Scenario: A composition holds, both kinds
- **WHEN** a composition instance is held synced at reel time 2 s, then a title inside the composition is edited; and another instance is held as a picture
- **THEN** the synced hold shows the reel's frame at 2 s with the edited title; the picture hold shows the frame as rendered when held and stays so after the edit
- **TEST** t4421 (`src/libs/kt-engine/tests/holds.rs`), t4423

#### Scenario: Ripple decides insert or overwrite
- **WHEN** an event followed by another on its track is held with ripple off, then with ripple on
- **THEN** off: the event's end and the next event stay; on: the event ends 2 s later and the next event moved 2 s; each is one undo step
- **PATH** put the playhead inside an event with a neighbour after it → right-click → Hold this frame ▸ Synced → the event stands still for 2 s, its end and the neighbour stay → Ctrl+Z → switch ripple on → the same item → the event ends 2 s later and the neighbour moved right by 2 s
- **TEST** t4426 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The menu on every event, and Copy frame
- **WHEN** the right-click menu of a video event and of a composition instance is opened, and Copy frame is used at the playhead, then Ctrl+V on another track
- **THEN** both menus offer "Hold this frame ▸ Synced / As a picture"; Copy frame adds a still card to the bin and Ctrl+V pastes a 2 s event of it
- **PATH** right-click a composition on the timeline → "Hold this frame ▸" shows Synced and As a picture → click Synced → the composition stands still for 2 s at the playhead → right-click the preview → Copy frame → the status line says the frame is copied, a still card appears in the bin → click another track's header, Ctrl+V → a 2 s still event lands at the playhead
- **TEST** t4425, t4427 (`src/apps/kt-app/src/reach_tests.rs`)
