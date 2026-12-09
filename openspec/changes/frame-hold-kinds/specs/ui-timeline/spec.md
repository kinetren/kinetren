## ADDED Requirements

### Requirement: A frame hold is synced or a picture, holds a composition, and inserts only in ripple mode
"Hold frame at playhead" SHALL offer two kinds. **Synced** SHALL pause the event's own material map at the playhead's frame for
the hold's length, with no copy, so the event's effects, masks, curves and a composition's insides act on the held frame
and every later edit reaches it. **As a picture** SHALL put the event's frame alone, rendered by the export's pass
with no other track and transparent where the event does not cover the frame, in its place as a still that never
changes, between the event's halves and linked with them, in one undo step when the frame lands. Both kinds SHALL work on every event kind, compositions included. With ripple off the hold
SHALL take the event's next length of time and move nothing else; with ripple on it SHALL insert and ripple. The sound
over a hold SHALL be silence. "Copy frame" SHALL render the playhead's frame into a still card and put a 2 s event of it
into the clipboard, from the preview's menu, the event's menu and its key.
Why: the owner, kkt-26.12.05 H30; Q90 (G20); checklist rules 18 and 34.

#### Scenario: A synced hold follows later edits
- **WHEN** an event with a blur is held (synced) at 3 s, then the blur's radius is changed, and the event is split before the hold
- **THEN** the held 2 s show the frame at 3 s with the new radius; after the split the hold is on the piece holding that frame; the sound over it is silence
- **TEST** t4420 (`src/libs/kt-model/tests/holds.rs`), t4421 (`src/libs/kt-engine/tests/holds.rs`)

#### Scenario: A composition holds, both kinds
- **WHEN** a composition instance is held synced at reel time 2 s, then a title inside the composition is edited; and another instance is held as a picture
- **THEN** the synced hold shows the reel's frame at 2 s with the edited title; the picture hold shows the frame as rendered when held and stays so after the edit; an event of a composition expanded in place is refused with "open the composition" 
- **PATH** the playhead inside a composition on the timeline → right-click it → "Hold frame at playhead ▸ As a picture" → "saving the frame …" over the preview → the composition in two halves with its frame as a 2 s picture between them → change the composition → the picture stays as it was
- **TEST** t4421 (`src/libs/kt-engine/tests/holds.rs`), t4423b (`src/apps/kt-app/src/frame_hold_tests.rs`)

#### Scenario: The hold keeps the event's length (ripple off), its partner with it
- **WHEN** the playhead stands at 6 s inside a linked video and audio pair with a neighbour after it, and "Hold frame at playhead" is chosen in the video event's menu
- **THEN** the event keeps its place and length with one hold at the playhead's frame, no copy is made, the neighbour stays; the engine plays the frame standing for 2 s and goes on from it; the audio partner holds too and is silent there; one undo returns it all
- **PATH** the playhead at 6 s inside an event with a neighbour after it → right-click the event → "Hold frame at playhead ▸ Synced" (the status line: it keeps its length, nothing after it moves) → the event stands on that frame for 2 s, its end and the neighbour stay, its linked sound is silent there → Ctrl+Z → as before
- **TEST** t1627 (`src/apps/kt-app/src/reach_tests.rs`); live `freeze_frame` (the picture stands on the preview, the key H, two undos)

#### Scenario: The hold is a key at the playhead and holds a composition
- **WHEN** nothing is selected and H is pressed; then a composition instance under the playhead is selected and H is pressed; then its menu is opened; then the instance and an event below are selected and the item is chosen on the instance; then the item is chosen on an unselected event
- **THEN** the first press changes nothing; the second holds the composition at the playhead's reel time for 2 s, its length kept, the unselected event untouched; its menu offers "Hold frame at playhead ▸ Synced" with the key; the item holds both selected events; on an unselected event it selects that event alone and holds it
- **PATH** click a composition on the timeline, the playhead inside it → press H → the composition stands on that frame for 2 s (the hold's window shaded on it), its length and what follows stay → right-click it → "Hold frame at playhead ▸ Synced H" is in its menu → Ctrl+click the event on the track below too → right-click the composition → "Hold frame at playhead ▸ Synced" → both stand → right-click an unselected event → only it is selected and stands
- **TEST** t4425 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: A hold in the project file and the exchange file
- **WHEN** a project with a hold is written and read back, as a project file and as an `.otio` export
- **THEN** the hold round trips byte stable; the project file is format 17 by content, a project without holds keeps its version; a hold outside the event's material is refused naming the event
- **TEST** t4422 (`src/libs/kt-model/tests/holds.rs`, `src/libs/kt-otio/tests/convert.rs`)

#### Scenario: Ripple decides insert or overwrite
- **WHEN** an event followed by another on its track is held with ripple off, then with ripple on, synced and as a picture
- **THEN** off: the event's end and the next event stay; on: the synced hold makes the event end 2 s later, the picture keeps the right half whole, and the next event moved 2 s; the submenu's hints say which before the click; each is one undo step
- **PATH** turn auto-ripple on → right-click an event under the playhead → hover "Hold frame at playhead" → "Synced H" and "As a picture" stand in the submenu → hover "As a picture" → the status line says it inserts 2 s and what follows moves → click "Synced" → the event is 2 s longer, the next event 2 s later → undo → "As a picture" → when its frame lands, the picture stands 2 s between the halves and the next event is 2 s later
- **TEST** t1627 (`src/apps/kt-app/src/reach_tests.rs`), t4426 (`src/apps/kt-app/src/frame_hold_tests.rs`)

#### Scenario: A picture hold stands between the halves
- **WHEN** the playhead stands at 3 s inside a linked video and audio pair whose video is shrunk to half the frame, with an event after it, and "Hold frame at playhead ▸ As a picture" is chosen with ripple off
- **THEN** the event's frame alone lands in the frames folder beside the project, transparent around the shrunk picture; the video is split at 3 s with the picture 2 s between its halves, linked with the left half, the right half going on from the held frame and giving its last 2 s; the audio partner leaves a 2 s gap; the event after it stays; one undo returns it all
- **PATH** the playhead at 3 s inside an event → right-click it → "Hold frame at playhead ▸ As a picture" (the status line: the picture never changes, the event keeps its length) → "saving the frame …" over the preview → the event in two halves with a 2 s picture between them, its end and the next event where they were → Ctrl+Z → as before
- **TEST** t4423 (`src/apps/kt-app/src/frame_hold_tests.rs`); live `freeze_frame` (step `picture`)

#### Scenario: Copy frame is a still card and a 2 s event on the clipboard
- **WHEN** Copy frame is used at the playhead, then the ordinary paste at 9 s
- **THEN** a still card of the frame shown lands in the bin (sync Off), one undo step; the clipboard holds one 2 s video event of it; the status line names the paste key; the paste lays the event at 9 s; after the card is undone and another card takes its id, the paste still lays the copied frame, its card back in the paste's own step
- **PATH** the playhead on an event → Copy frame → "saving the frame …" over the preview, then a still card in the bin and "Frame copied — paste it with Ctrl+V" → move the playhead to 9 s → Ctrl+V → a 2 s event of that frame at 9 s
- **TEST** t4424 (`src/apps/kt-app/src/frame_hold_tests.rs`)

#### Scenario: Copy frame from the preview, the event and the key
- **WHEN** Copy frame is chosen in the preview's right-click menu, then in an event's menu, then by Ctrl+Alt+C
- **THEN** each starts the frame's render into a card that goes onto the clipboard; the menus show the key on the row
- **PATH** right-click the preview → "Copy frame Ctrl+Alt+C" stands under "Save frame as image" → click it → "saving the frame …" over the preview, then "Frame copied — paste it with Ctrl+V" → right-click an event → "Copy the frame shown" → the same → press Ctrl+Alt+C → the same
- **TEST** t4427 (`src/apps/kt-app/src/frame_hold_tests.rs`); live `freeze_frame` (steps `copied`, `pasted`)
