## ADDED Requirements

### Requirement: A frame hold is synced or a picture, holds a composition, and inserts only in ripple mode
"Hold frame at playhead" SHALL offer two kinds. **Synced** SHALL pause the event's own material map at the playhead's frame for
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

#### Scenario: The hold keeps the event's length (ripple off), its partner with it
- **WHEN** the playhead stands at 6 s inside a linked video and audio pair with a neighbour after it, and "Hold frame at playhead" is chosen in the video event's menu
- **THEN** the event keeps its place and length with one hold at the playhead's frame, no copy is made, the neighbour stays; the engine plays the frame standing for 2 s and goes on from it; the audio partner holds too and is silent there; one undo returns it all
- **PATH** the playhead at 6 s inside an event with a neighbour after it → right-click the event → "Hold frame at playhead" (the status line: it keeps its length, nothing after it moves) → the event stands on that frame for 2 s, its end and the neighbour stay, its linked sound is silent there → Ctrl+Z → as before
- **TEST** t1627 (`src/apps/kt-app/src/reach_tests.rs`); live `freeze_frame` (the picture stands on the preview, the key H, two undos)

#### Scenario: The hold is a key at the playhead and holds a composition
- **WHEN** nothing is selected and H is pressed; then a composition instance under the playhead is selected and H is pressed; then its menu is opened; then the instance and an event below are selected and the item is chosen on the instance; then the item is chosen on an unselected event
- **THEN** the first press changes nothing; the second holds the composition at the playhead's reel time for 2 s, its length kept, the unselected event untouched; its menu offers "Hold frame at playhead" with the key; the item holds both selected events; on an unselected event it selects that event alone and holds it
- **PATH** click a composition on the timeline, the playhead inside it → press H → the composition stands on that frame for 2 s (the hold's window shaded on it), its length and what follows stay → right-click it → "Hold frame at playhead H" is in its menu → Ctrl+click the event on the track below too → right-click the composition → "Hold frame at playhead" → both stand → right-click an unselected event → only it is selected and stands
- **TEST** t4425 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: A hold in the project file and the exchange file
- **WHEN** a project with a hold is written and read back, as a project file and as an `.otio` export
- **THEN** the hold round trips byte stable; the project file is format 17 by content, a project without holds keeps its version; a hold outside the event's material is refused naming the event
- **TEST** t4422 (`src/libs/kt-model/tests/holds.rs`, `src/libs/kt-otio/tests/convert.rs`)

#### Scenario: Ripple decides insert or overwrite
- **WHEN** an event followed by another on its track is held with ripple off, then with ripple on
- **THEN** off: the event's end and the next event stay; on: the event ends 2 s later and the next event moved 2 s; each is one undo step
- **PATH** put the playhead inside an event with a neighbour after it → right-click → Hold frame at playhead ▸ Synced → the event stands still for 2 s, its end and the neighbour stay → Ctrl+Z → switch ripple on → the same item → the event ends 2 s later and the neighbour moved right by 2 s
- **TEST** t4426 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The menu on every event, and Copy frame
- **WHEN** the right-click menu of a video event and of a composition instance is opened, and Copy frame is used at the playhead, then Ctrl+V on another track
- **THEN** both menus offer "Hold frame at playhead ▸ Synced / As a picture"; Copy frame adds a still card to the bin and Ctrl+V pastes a 2 s event of it
- **PATH** right-click a composition on the timeline → "Hold frame at playhead ▸" shows Synced and As a picture → click Synced → the composition stands still for 2 s at the playhead → right-click the preview → Copy frame → the status line says the frame is copied, a still card appears in the bin → click another track's header, Ctrl+V → a 2 s still event lands at the playhead
- **TEST** t4425, t4427 (`src/apps/kt-app/src/reach_tests.rs`)
