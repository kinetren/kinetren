## ADDED Requirements

### Requirement: A controls style carries its program's look and habits
A controls style SHALL carry, beside its keys, arrangement and wheel, a look (the waveform centred or rectified, stereo
split or summed, scaled by the volume or not; the filmstrip continuous, head–center–tail or head and tail; track names as
ours, numbers or V1/A1) and habits (a click on empty timeline space moves the playhead or only clears the selection;
placing from the bin by click or double click, on the first or the selected track; the place commands of its program).
Picking a style SHALL set them all; each SHALL be changeable alone in Preferences and remembered. Our style SHALL stay
exactly as it is.
Why: the owner, kkt-26.12.05 H35; F-UI-013; UI rules 4, 21, 23, 27.

#### Scenario: Each tile gives its look; ours is unchanged
- **WHEN** a project with a stereo audio event and a video event is shown under our style, then the Premiere style, then the VEGAS style
- **THEN** ours draws the centred stereo waveform, the continuous filmstrip and today's names, pixel for pixel as before; Premiere draws the waveform from the lanes' bottom, thumbnails at head and tail, rows V1/A1; VEGAS draws centred, head–center–tail, rows 1, 2
- **PATH** open a project with a stereo audio event and a video event → Preferences → Controls → click the Premiere tile → the waveform grows from each lane's bottom, thumbnails stand at the event's head and tail, the rows read V1, A1 → click the VEGAS tile → the waveform is centred, thumbnails at head, centre and tail, the rows read 1, 2 → click our tile → everything as before
- **TEST** t4430, t4437 (`src/apps/kt-app/src/controls_tests.rs`), t4431, t4432 (`src/apps/kt-app/src/preset_look_tests.rs`)

#### Scenario: Habits follow the tile
- **WHEN** under the Premiere style an empty lane is clicked, a track header selected and a bin card double-clicked, then "." pressed with another card selected
- **THEN** the click clears the selection and leaves the playhead; the card lands at the playhead on the selected track; "." overwrites at the playhead there
- **PATH** Preferences → Controls → click the Premiere tile → close → click an empty lane → the selection clears, the playhead stays → click the second video track's header → double-click a card in the bin → the file lands at the playhead on that track → select another card, press "." → it overwrites at the playhead on that track
- **TEST** t4433, t4434 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: A row changed alone is remembered
- **WHEN** under the Resolve style "Rectified waveforms" is switched off in Preferences › Controls, and the program is opened again
- **THEN** the waveform is centred, the tile says "changed", and every other row keeps Resolve's value
- **PATH** Preferences → Controls → the Resolve tile is lit → untick "Rectified waveforms" → the timeline's waveforms turn centred, the tile reads "Resolve — changed" → reopen the program → the same
- **TEST** t4435 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: A look costs a frame nothing the project can grow
- **WHEN** a timeline with events in view and 2000 more outside it is drawn under each tile's look, and under every look row on
- **THEN** a frame visits what it visits under ours, and the events outside the view add nothing to it
- **PATH** Preferences → Controls → the Premiere tile → close → the timeline of a long project scrolls and the pointer moves over it as smoothly as under ours
- **TEST** t4436 (`src/apps/kt-app/src/frame_cost_tests.rs`)
