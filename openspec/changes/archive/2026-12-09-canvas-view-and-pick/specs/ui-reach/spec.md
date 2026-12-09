## ADDED Requirements

### Requirement: An arm-and-pick completes by a drag or a click and is put down
A control that arms a pick (an effect's source dot, the colour pipette, the wand) SHALL complete on a drag's release over a
target and, when clicked, on the next click on a target. Esc, a right click and a click on empty space SHALL put it down,
and Esc SHALL NOT also close the window that armed it. While armed the pointer SHALL be the pick's crosshair, the target
under it SHALL be tinted and outlined, and a target the pick cannot take SHALL be shown in the error colour with its reason
before the release or the click. A thing a window covers SHALL NOT be a target; a control's hit zone SHALL stand inside its
own panel; a control nothing completes SHALL NOT be drawn.
Why: the owner's kkt-26.12.05 з5 — Datamosh's vectors dot could not be dragged (it hung past the graph, over the form), a
click armed it with no way out, the highlight was faint and there was no cursor.

#### Scenario: The source dot by a click, refused before, and put down three ways
- **WHEN** Datamosh's vectors dot is clicked, the audio event clicked, the video event clicked; then the dot clicked and
  empty space clicked, the dot clicked and a right click given, the dot clicked and Esc pressed
- **THEN** the dot stands inside its graph; the crosshair shows; the audio event is refused before anything is set and the
  pick stays; the video event is set as one undo step; each of the three puts the pick down, and Esc leaves the window open
- **PATH** double click an event with Datamosh → its node shows the vectors dot inside the graph → click the dot → a crosshair, the status line says what to click and how to cancel → hover the audio event → tinted red with its reason → click it → still armed → click the video event → the dot fills → click the dot, click empty space / right click / Esc → the crosshair goes, the window stays
- **TEST** t4415 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: The pipette dragged out, put down by a right click
- **WHEN** the pipette is pressed and dragged onto the preview and released; then clicked, and a right click given
- **THEN** the colour under the release is the key as one history step; the right click puts it down and writes nothing
- **PATH** the greenscreen's key row → press the pipette, drag onto the preview, release → the key is the colour there → click the pipette (a crosshair, a ring at the pointer) → right click → the ring goes, the key is as it was
- **TEST** t4416 (`src/apps/kt-app/src/input_work_tests.rs`)

#### Scenario: A wand pressed and moved seeds
- **WHEN** with the wand armed the picture is pressed and the pointer moves a few pixels before the release
- **THEN** the wand mask has its seed at the press, one undo step
- **PATH** the preview's menu → Wand → press on the picture, move a few pixels, release → the wand mask with its seed at the press
- **TEST** t4417 (`src/apps/kt-app/src/mask_tests.rs`)
