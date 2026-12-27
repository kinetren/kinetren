# Keyboard and mouse

Every key and mouse gesture kinetren understands. The keys work during playback and from the
detached preview window too. While you type into a text field, the keys go to the field.

This page describes the program's own style, **Kinetren**. Other styles change the keys, the
wheel and the panels: see [Other styles](#other-styles). The hints and the menus always name the
keys of the style you chose.

## Transport

| Keys | Action |
|---|---|
| <kbd>Space</kbd> | play / pause |
| <kbd>Space</kbd> twice quickly | stop at the region start, or at the project start when there is no region |
| hold <kbd>Space</kbd> during playback | play faster, ramping up to 4× over five seconds; release to come back to the normal speed |
| hold <kbd>Space</kbd> while paused | play only while held, ramping up the same way; release to stop where the picture got to |
| hold <kbd>Ctrl</kbd>+<kbd>Space</kbd> | play backward while held; release to go on forward at the normal speed, or to stop if it was paused |
| hold <kbd>Shift</kbd>+<kbd>Space</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd> | play forward / backward at the set speed while held, with no speed-up |
| <kbd>Shift</kbd> during a held <kbd>Space</kbd> | the speed stays where it got to until you let go |
| <kbd>A</kbd> / <kbd>Home</kbd> | back to the previous marker, region edge or event edge |
| <kbd>D</kbd> / <kbd>End</kbd> | forward to the next marker, region edge or event edge; after the last one, the end of the project |
| <kbd>Shift</kbd>+<kbd>Home</kbd> / <kbd>Shift</kbd>+<kbd>End</kbd> | the very start / end of the project |
| <kbd>←</kbd> / <kbd>→</kbd>, <kbd>Ctrl</kbd>+<kbd>A</kbd> / <kbd>Ctrl</kbd>+<kbd>D</kbd> | one frame back / forward; during playback the first press pauses; hold to repeat |
| <kbd>Shift</kbd>+<kbd>←</kbd> / <kbd>Shift</kbd>+<kbd>→</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd> | one frame back / forward, dragging the region: with no region the frame stepped becomes one, else the edge the playhead stands on goes with it, so a step back shortens it and a step back to its start clears it |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | type a timecode to jump to |

When the region has been played to its end, <kbd>Space</kbd> plays it again from its start.
With the loop on, it starts from the region start when the playhead is outside the region.

## Editing

| Keys | Action |
|---|---|
| <kbd>S</kbd> | split at the playhead: the selected events, or every event under the playhead when nothing is selected |
| <kbd>H</kbd> | hold the frame at the playhead: each selected event the playhead crosses, and its linked partners, stands on that frame for 2 s and keeps its length; nothing after it moves. With the toolbar's auto-ripple armed the event grows by 2 s and what follows moves (in our style; the others leave it unbound) |
| <kbd>Delete</kbd> / <kbd>Backspace</kbd> | delete the selected morphers and cameras; otherwise every event crossing the region; otherwise the selected events |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> | copy what was pointed at last: a region set after the selection is copied with its events, cropped to it; an event clicked after the region is copied with its linked partners, whole, or its part under a region that crops it; with no region, the selected events. The status line says which was copied |
| <kbd>Ctrl</kbd>+<kbd>X</kbd> | cut: copy as <kbd>Ctrl</kbd>+<kbd>C</kbd> does, then remove what it took — the region's interior on every track, the event's part, or the selected events; nothing after it moves unless the toolbar's auto-ripple button is armed. <kbd>Ctrl</kbd>+<kbd>V</kbd> puts it at the playhead |
| <kbd>Ctrl</kbd>+<kbd>V</kbd> | paste at the playhead, on the track under the mouse; the playhead moves to the end of the pasted block, so pasting again chains copies |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | copy the frame the preview shows: it becomes a still card in the bin, and a 2 s event of it goes to the clipboard for <kbd>Ctrl</kbd>+<kbd>V</kbd> (in our style; the others leave it unbound) |
| <kbd>F</kbd> | ripple after the edit, on the tracks it touched: what the last delete, cut, region cut, edge trim or paste freed closes up (or what it took opens), in the same undo step; refused with the reason when something else was done after it (also **Edit › Ripple after the edit**, with the markers-and-areas scope too) |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | the same ripple on every track, with the markers and areas |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | undo |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | redo |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | save |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> | save the frame the preview shows as a picture, at the size last picked in Save frame as image (in our style and the Premiere style) |
| <kbd>Alt</kbd>+<kbd>M</kbd> / <kbd>Alt</kbd>+<kbd>S</kbd> | mute / solo the track of the selected event, or the track under the mouse |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | search events, markers, tracks, media and bin groups by name: <kbd>↑</kbd> / <kbd>↓</kbd> choose, <kbd>Enter</kbd> jumps, <kbd>Esc</kbd> closes |
| <kbd>1</kbd>…<kbd>9</kbd> with the playhead on a multicam piece | cut at the shown frame and switch the piece to that camera; the sound stays as its mode holds; on the angle the piece already shows — nothing happens. Cameras past nine are click-only in the angle viewer (multicam) |
| <kbd>Shift</kbd>+<kbd>1</kbd>…<kbd>Shift</kbd>+<kbd>9</kbd> with the playhead on a multicam piece | switch the piece to that camera without a cut; inside this gate the digits win over a style's own Shift+digit binding (the After Effects style's <kbd>Shift</kbd>+<kbd>8</kbd> Marker keeps its binding everywhere else) |
| right-click a multicam piece › **Audio follows the angle** | the sound switches with the picture at every cut; unchecked, the sound stays on its chosen angle through the cuts (multicam) |
| **Create multicam…** (right-click the selection / the Edit menu) | fold the selected camera files into one composition, matched by sound or by start; a camera whose sound is not matched is a row you answer: leave at its place or align by hand later (multicam) |
| <kbd>Esc</kbd> | step back, one thing per press: while a mask is edited on the preview, drop the unfinished pen path, then leave the drawing tool, then stop editing the mask; otherwise close the speed field, search or the top window, cancel a drag, clear the region and the selection (the loop stays on), then collapse an expanded reel, then leave the reel |

Pasting events that have names first asks for a name prefix: <kbd>Enter</kbd> pastes,
<kbd>Esc</kbd> cancels. Cutting the region's interior out of the events is **Cut out the region interior**
in the menu of a track's empty space.

## Region and markers

| Keys | Action |
|---|---|
| <kbd>I</kbd> / <kbd>O</kbd> | region start / end at the playhead; with no region, <kbd>I</kbd> starts a one-second region |
| <kbd>Shift</kbd>+<kbd>A</kbd> / <kbd>Shift</kbd>+<kbd>D</kbd> | jump back / forward and drag the left / right region edge along; with no region, select the stretch just jumped over |
| <kbd>C</kbd> | cut out the region's interior from every track it crosses; the rest stays in place (with auto-ripple armed the tail closes the hole, and the cut events keep their identities) (also **Edit › Cut out the region interior**) |
| <kbd>L</kbd> | loop the region on / off |
| <kbd>M</kbd> | add a marker at the playhead, or remove the one next to it; with the playhead inside the region, add or remove a range marker over the region |
| click a marker on the ruler | move the playhead onto it (a range marker's flags only drag) |
| drag a marker | move it |
| right-click a marker › **Note…** | a field at the flag for the marker's note: <kbd>Enter</kbd> or a click elsewhere keeps it, <kbd>Ctrl</kbd>+<kbd>Enter</kbd> starts a new line, <kbd>Esc</kbd> leaves the note as it was; pointing at the flag shows the whole note under it |
| drag the start / end flag of a range marker | move that edge; the other one stays |
| drag a region edge | move it |
| double-click a range marker on the ruler | region over it, with its events selected |
| triple-click an event | region over the event and its linked partners |
| <kbd>Shift</kbd>+double-click an event | the same region (the menu item **Region over this event** too) |

## Reels

| Keys | Action |
|---|---|
| <kbd>Enter</kbd> on a selected reel | expand it in place; on an expanded one, enter the reel |
| double-click a reel | expand it in place / collapse it |
| <kbd>Esc</kbd> | collapse the expanded reel; again — leave the reel you entered |
| drag the edge of an expanded reel's window | resize the instance |

## Windows

| Keys | Action |
|---|---|
| <kbd>Enter</kbd> in the welcome window | take the highlighted tile (the tour, the last project or a template) |
| <kbd>Enter</kbd> / <kbd>Shift</kbd>+<kbd>Enter</kbd> in the Guide's "Find on this page" | the next / previous match on the page |
| <kbd>Esc</kbd> | undo the newest thing first: a region or a selection made after the window on top opened, then that window (the welcome window, Preferences, the Guide, an effects window) |
| drag a window's corner | make it larger: what is inside takes the room |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>M</kbd> | mark this moment in the telemetry journal (Diagnostics lists it; the same as its "Mark the moment" button), in every key style |
| drag a tool window's title past the main window's edge | it becomes a window of its own, wholly on the screen; drag its title anywhere, over the main window too; its button left of the cross brings it back; **View › Reset window positions** (also in Preferences) brings every window back |

## View and zoom

| Keys | Action |
|---|---|
| wheel | scroll along time |
| <kbd>Ctrl</kbd>+wheel / pinch | zoom smoothly around the mouse |
| middle drag over the tracks | move along time and through the tracks |
| <kbd>Shift</kbd>+wheel | scroll tracks |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+wheel | change all track heights, keeping the track under the mouse in place |
| <kbd>Ctrl</kbd>+<kbd>=</kbd> / <kbd>Ctrl</kbd>+<kbd>-</kbd> / <kbd>Ctrl</kbd>+<kbd>0</kbd> | the whole interface larger / smaller / back to 100% |
| click near the left / right edge of the tracks | place the playhead there and jump the view that way, also over an event; on the left, not while the project's start is on screen |
| click a track header's free part | the strongest jump to the left |
| drag past the edge of the tracks | the view scrolls along |

## Mouse on the timeline

| Keys | Action |
|---|---|
| click the ruler | move the playhead (it snaps to markers) |
| drag the playhead on the ruler | scrub |
| drag on the ruler or on empty space | region |
| click empty space | move the playhead |
| <kbd>Ctrl</kbd>+drag on empty space | rubber-band selection |
| click an event | select it and move the playhead there |
| <kbd>Ctrl</kbd>+click an event | add it to the selection or take it out; the playhead stays |
| <kbd>Shift</kbd>+click an event | select the run from the last clicked event to it on its track; the status line says how many |
| drag an event | move it, the selection moves together; drop it over a neighbour for a crossfade |
| <kbd>Ctrl</kbd> while dragging (pressed after the drag starts) | switch the magnet off |
| drag an event's edge | trim; on a selected event, the same edge of every selected event moves with it. Each edge also catches the places where its source was cut (where any event of the same file starts or ends), drawn as a green line; when the dragged edge lands on such a cut, every other edge steps over as many cuts of its own file. The event that cannot go further stops the others and turns red |
| <kbd>Ctrl</kbd>+drag an event's edge | stretch: the event keeps showing the same material, its speed follows the length (a Slowed slot is added where there is none); the magnet stays on; on a selected event every selected event's same edge; it stops, red, at 32× and 0.01×; a frozen frame trims instead |
| double-click an event's edge | grow it to the neighbour on its track, or to the end of its material; on a selected event, every selected event's same edge; the status line says what ran out of material |
| <kbd>Shift</kbd> or <kbd>Alt</kbd>+drag an event's body | slip: the material moves under the event, its place and length stay; it stops, red, at the material's ends |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd> or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+drag an event's body | slide: the event moves and its butt-joined neighbours give way; the ends of the run stay |
| <kbd>Shift</kbd> or <kbd>Alt</kbd>+drag the edge between two butt-joined events | roll: the cut moves, both events trim by the same amount |
| drag a top corner of an event | fade at that edge |
| drag the level line | opacity (video) / gain (audio), down to mute at the bottom; on a low row or a short event the same press moves the event, and the level is in the right-click menu |
| double-click the level line | full opacity / 0 dB |
| double-click an event | effects window |
| drag a transition's edge / its cut | resize / roll the edit |
| double-click a transition | transition properties |
| drag a morpher or a camera, or its edges | move / resize |
| double-click a morpher / a camera | morpher editor / camera properties |
| click a track badge M / S / lock / FX | mute / solo / lock / track window |
| double-click a track header | rename the track |
| drag a track header / its bottom edge | reorder / change its height |
| right-click a track header → **Reset height** | back to the default height |
| right-click anything | its menu |

With the **Selection tool** button on, a plain drag on empty space selects events, and
<kbd>Ctrl</kbd>+drag adds to the selection.

## Masks on the preview

Masks are drawn after right-click on the preview → **Mask**, or from a **Masks** group in a
window; see [Masks](effects-and-automation.md#masks).

| Keys | Action |
|---|---|
| drag on the picture with **Rectangle** / **Ellipse** | draw the mask; <kbd>Shift</kbd> — a square / a circle, <kbd>Alt</kbd> — from the centre |
| click / click and drag with **Pen** | add a corner point / a smooth point |
| click the first point / <kbd>Enter</kbd> | close the pen path (it needs three points) |
| <kbd>Backspace</kbd> / <kbd>Delete</kbd> while drawing with **Pen** | remove the last point |
| click with **Magic wand** / <kbd>Ctrl</kbd>+click | select the region of that colour / take a region away |
| <kbd>Backspace</kbd> with **Magic wand** | remove the last point |
| drag the ring around a wand point | widen or narrow the tolerance |
| drag a point / a handle / the body | move the point / bend the curve / move the mask |
| <kbd>Alt</kbd>+click a point | switch it between corner and smooth |
| <kbd>Alt</kbd> while dragging a handle | move this handle without its pair |
| double-click the outline | add a point there |
| <kbd>Delete</kbd> / <kbd>Backspace</kbd> | remove the selected point (a path keeps at least three) |
| drag a corner of a rectangle or an ellipse / its rotate handle | resize / rotate; <kbd>Shift</kbd> keeps the proportions / turns in 15° steps |
| drag the feather handle | widen or narrow the feather |

The mask keys work only while nothing else has the keyboard focus.

## Windows and panels

| Keys | Action |
|---|---|
| click the preview | play / pause |
| double-click the preview | detach it into its own window; in that window — put it back |
| <kbd>Esc</kbd> in the detached preview | put the preview back |
| right-click the preview | frame controls |
| double-click the timecode | type a position |
| digits, <kbd>Backspace</kbd>, <kbd>Enter</kbd>, <kbd>Esc</kbd> in the timecode | digits fill from the right, a pasted timecode is laid in whole; <kbd>Enter</kbd> jumps, <kbd>Esc</kbd> cancels |
| <kbd>Shift</kbd>+click the Back / Forward buttons | jump and drag the region edge along |
| <kbd>Ctrl</kbd>+click the Back / Forward buttons | one frame back / forward, like the arrows |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+click the Back / Forward buttons | one frame back / forward, dragging the region, like <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd> / <kbd>D</kbd> |
| drag the top / bottom half of the speed strip | constant speed / shuttle (release to return) |
| <kbd>Shift</kbd> while dragging the speed strip | fine adjustment |
| double-click the speed strip | back to 1× |
| right-click or <kbd>Ctrl</kbd>+click the speed strip | type a speed from 0.01 to 8, a minus plays backwards; <kbd>Enter</kbd> applies, <kbd>Esc</kbd> cancels |
| drag or click the fader, or turn the wheel over it | preview volume; the wheel moves it in 1 dB steps |
| double-click the fader | 0 dB |
| click the M button at the bottom of the meters | mute / unmute the preview |
| click a card in the media bin | place it at the playhead |
| click the frame of a bin group | select the whole group |
| drag the frame of a bin group | move the group with its cards (a card of a group does not move it) |
| <kbd>Ctrl</kbd>+click / <kbd>Shift</kbd>+click a card | add it to the bin selection or take it out |
| drag a card | onto the timeline, or to another spot in the bin; on the timeline the whole file lands with the moment you pressed on (the scrubbed one) under the mouse |
| <kbd>Alt</kbd> / <kbd>Alt</kbd>+<kbd>Shift</kbd> while a card or a file is dragged over a track | its start / its end lands at the playhead, on the track under the mouse; press them once the drag has begun (a window manager takes Alt held with the press); pressed or released before the drop, the ghost follows |
| drag across the bin background | select cards with a frame; <kbd>Ctrl</kbd> or <kbd>Shift</kbd> adds to the selection |
| double-click a generator card | its parameters |
| click / drag / cross on a node of the effect graph | select / reorder / remove |
| <kbd>Ctrl</kbd>+wheel over the effect graph, a node included / middle drag / double-click empty space or **Frame all** | zoom smoothly around the mouse: zoomed out, the nodes show their values as text, then become small chips / pan / every node in view |
| <kbd>Delete</kbd>, the mute key, the zoom keys or <kbd>+</kbd> / <kbd>−</kbd> with the mouse over the effect graph | remove / switch off the selected effect / zoom the graph |
| double-click a layer's or a track's box in the graph | open its window |
| drag from the dot on a node's right to empty space | start a branch of the effect chain: the picker opens there |
| drag a wire onto a dot / off a Foreground, Key or Matte dot | connect / disconnect |
| drop a node on a wire | put the effect on that wire |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+click a node | show the picture after it; <kbd>Esc</kbd> brings the whole picture back |
| double-click a parameter label | reset the parameter to its default |
| the pipette beside a colour, then a click anywhere in the program | take the colour of the screen under the pointer (the preview's frame, a thumbnail); <kbd>Esc</kbd> puts the pipette down |
| drag the crosshair on the preview (an effect with a centre selected in its window) | move the effect's centre; with a curve on it, the key at the playhead |
| right-click a parameter label inside a reel | publish the parameter of the composition |
| click empty space in the curve graph | add a key to the active curve |
| drag / double-click / right-click a key | move it / delete it / its menu |
| wheel / <kbd>Ctrl</kbd>+wheel / middle drag over the curve graph | scroll / zoom smoothly around the mouse / move along time |
| drag the graph's ruler | move the main playhead |
| drag a segment's handle; <kbd>Shift</kbd>+drag sideways | the curve's tension or amplitude; the number of periods |
| right-click a segment of the curve graph | select it and open its shape menu (on a selected segment the menu acts on the whole selection) |
| <kbd>Ctrl</kbd>+click / <kbd>Shift</kbd>+click a segment | add it to the segment selection or take it out / select the run up to it |
| click empty space in the Color Curves square | add a point on that curve there, selected; a click on a point selects it |
| drag a point of a Color Curves curve | move it: a curve's end slides along its own axis, a hue point past the edge comes in at the other |
| double-click a point of a Color Curves curve, or <kbd>Delete</kbd> / <kbd>Backspace</kbd> | remove the point (never a curve's end) |
| <kbd>arrows</kbd> with the pointer over the Color Curves square | move the selected point by one code (0..255); <kbd>Home</kbd> / <kbd>End</kbd> select the first / last point |
| the pipette in the Color Curves window, then a click anywhere | on a tone curve a point on each of the four, on an attribute curve the centre and its two boundaries, at the colour under the pointer; the frame changes only when a point is dragged |
| drag across empty space in the curve graph | select the segments it covers; <kbd>Ctrl</kbd> or <kbd>Shift</kbd> adds to the selection |
| <kbd>Shift</kbd>+click a key | take it into the selection or out of it (the ends of selected segments are selected keys) |
| drag a selected key | move every selected key together: the same time and value shift, stopping before an unselected key |
| <kbd>Ctrl</kbd>+click the key-before / key-after button | lock every curve of the slot, not just one |
| <kbd>Tab</kbd> / <kbd>Enter</kbd> in a formula field | complete a name / apply |
| <kbd>Enter</kbd> / <kbd>Ctrl</kbd>+<kbd>Enter</kbd> in a title's text | apply / a new line |
| drag a point of the equalizer graph | its frequency and gain |
| wheel over the middle point of a band | its Q |
| drag the picture / a corner / the rotate handle / the anchor dot / a crop side in the transform frame | move / scale / rotate / move the anchor / crop |
| <kbd>Shift</kbd> while rotating | 15° steps |
| <kbd>Alt</kbd> while grabbing in the transform frame | a wider grab zone for the anchor dot |
| <kbd>Enter</kbd> / <kbd>Esc</kbd> while renaming a track, marker, area, bin group or published parameter | save / cancel the name |
| click a head on the VHS Tape drum, then **Clean** / **Dirty** / **Clogged** / **Chipped** | set the condition of that head |
| drag a title on the preview while its window is open | move the title |
| the zoom keys or <kbd>+</kbd> / <kbd>−</kbd> with the mouse over the preview | zoom the preview a step in or out around the mouse |
| <kbd>Ctrl</kbd>+wheel over the preview | zoom the preview smoothly in or out around the mouse: 10 % to 800 % of the project's pixels; the grey around the picture holds the frame, masks and handles that fall outside it |
| wheel / <kbd>Shift</kbd>+wheel / middle drag over a zoomed preview | move the picture |
| <kbd>Shift</kbd>+<kbd>0</kbd> (the numpad's too), a middle double-click, or the button at the preview's lower right | the whole picture again (Fit), in every style |
| drag a ring, a dial, a corner or a cross on the preview while an effect's node is selected | change that effect's radius, angle, corner or centre: Twirl, Vignette, Kaleidoscope, Halftone, Corner Pin, Radial Blur |
| drag / double-click the title bar | move the window / maximize or restore it |

The status line always shows what the thing under the mouse does.

## Other styles

**File › Preferences… › Layout & Controls style › Choose…** opens the tiles; the same window opens
once at the first start. A tile changes the keys, the wheel and the panels at once. **Customize**
changes the panels, the wheel and any key on top of the tile, and the search field finds a command
by its name or by its key. Esc and Enter stay what they are, and the play key stays a single key
with its tap, double tap and hold.

The keys that differ from the program's own:

### Like VEGAS Pro

| Keys | Action |
|---|---|
| wheel | zoom around the mouse |
| <kbd>Ctrl</kbd>+wheel / <kbd>Shift</kbd>+wheel | scroll tracks / along time |
| <kbd>J</kbd> / <kbd>L</kbd>, <kbd>K</kbd> | play backward / forward, faster on each press; <kbd>K</kbd> stops |
| <kbd>Q</kbd> | loop the region |
| <kbd>Ctrl</kbd>+<kbd>←</kbd> / <kbd>Ctrl</kbd>+<kbd>→</kbd> | previous / next stop |
| <kbd>Home</kbd> / <kbd>End</kbd>, <kbd>Ctrl</kbd>+<kbd>Home</kbd> / <kbd>Ctrl</kbd>+<kbd>End</kbd> | the start / the end of the project |
| <kbd>←</kbd> / <kbd>→</kbd>, <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> | one frame back / forward |
| <kbd>↑</kbd> / <kbd>↓</kbd> | zoom in / out |
| <kbd>Backtick</kbd> | the whole project in view |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | type a timecode to jump to |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | save as |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> / <kbd>Ctrl</kbd>+<kbd>O</kbd> | new / open a project |
| <kbd>Ctrl</kbd>+<kbd>M</kbd> | render |
| <kbd>F</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | ripple after the edit: the affected tracks / every track with the markers and areas |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | the auto-ripple button's next mode: off, affected tracks, with markers and areas, all tracks |
| <kbd>A</kbd> / <kbd>Shift</kbd>+<kbd>A</kbd> | the file selected in the bin onto the selected track: its start at the playhead / its end at the playhead |
| click on a track's name | select the track the bin's file lands on (click again to let it go) |
| double click on a bin card | place the file at the playhead (a click only selects the card) |

### Like Premiere Pro

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | split at the playhead |
| <kbd>J</kbd> / <kbd>L</kbd>, <kbd>K</kbd> | play backward / forward, faster on each press; <kbd>K</kbd> stops |
| <kbd>↑</kbd> / <kbd>↓</kbd> | previous / next stop |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | loop the region |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>X</kbd> | clear the region |
| <kbd>=</kbd> / <kbd>-</kbd> | zoom in / out |
| <kbd>Backslash</kbd> | the whole project in view |
| <kbd>Ctrl</kbd>+<kbd>M</kbd> | render |
| <kbd>Alt</kbd>+wheel | zoom around the mouse |
| <kbd>,</kbd> / <kbd>.</kbd> | insert / overwrite with the file selected in the bin at the playhead on the selected track: insert cuts the event there and moves what follows right by the file's length |
| click on empty track space | clear the selection; the playhead moves from the ruler |
| click on a track's name | select the track the bin's file lands on (click again to let it go) |
| double click on a bin card | place the file at the playhead (a click only selects the card) |

### Like DaVinci Resolve

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Backslash</kbd> / <kbd>Ctrl</kbd>+<kbd>B</kbd> | split at the playhead |
| <kbd>J</kbd> / <kbd>L</kbd>, <kbd>K</kbd> | play backward / forward, faster on each press; <kbd>K</kbd> stops |
| <kbd>↑</kbd> / <kbd>↓</kbd> | previous / next stop |
| <kbd>Ctrl</kbd>+<kbd>/</kbd> | loop the region |
| <kbd>Alt</kbd>+<kbd>X</kbd> | clear the region |
| <kbd>Ctrl</kbd>+<kbd>=</kbd> / <kbd>Ctrl</kbd>+<kbd>-</kbd> | zoom in / out |
| <kbd>Shift</kbd>+<kbd>Z</kbd> | the whole project in view |
| wheel | scroll tracks |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>=</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>-</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>0</kbd> | the whole interface larger / smaller / back to 100% (<kbd>Ctrl</kbd>+<kbd>=</kbd> zooms the timeline here) |
| <kbd>Alt</kbd>+wheel | zoom around the mouse |
| <kbd>F9</kbd> / <kbd>F10</kbd> / <kbd>F12</kbd> | insert / overwrite / place on top with the file selected in the bin at the playhead: on top takes the top track, or a new one above it when that is taken there |
| click on empty track space | clear the selection; the playhead moves from the ruler |
| click on a track's name | select the track the bin's file lands on (click again to let it go) |
| double click on a bin card | place the file at the playhead (a click only selects the card) |

### Like Final Cut Pro

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | split at the playhead (Cmd is Ctrl here, Option is Alt) |
| <kbd>J</kbd> / <kbd>L</kbd>, <kbd>K</kbd> | play backward / forward, faster on each press; <kbd>K</kbd> stops |
| <kbd>↑</kbd> / <kbd>↓</kbd>, <kbd>;</kbd> / <kbd>'</kbd> | previous / next stop |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | loop the region |
| <kbd>Alt</kbd>+<kbd>X</kbd> | clear the region |
| <kbd>Ctrl</kbd>+<kbd>=</kbd> / <kbd>Ctrl</kbd>+<kbd>-</kbd> | zoom in / out |
| <kbd>Shift</kbd>+<kbd>Z</kbd> | the whole project in view |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | type a timecode to jump to |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | render |
| wheel | scroll tracks |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>=</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>-</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>0</kbd> | the whole interface larger / smaller / back to 100% (<kbd>Ctrl</kbd>+<kbd>=</kbd> zooms the timeline here) |
| <kbd>Alt</kbd>+wheel | zoom around the mouse |

### Like After Effects

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd> | split at the playhead |
| <kbd>J</kbd> / <kbd>K</kbd> | previous / next stop |
| <kbd>Page Up</kbd> / <kbd>Page Down</kbd> | one frame back / forward |
| <kbd>B</kbd> / <kbd>N</kbd> | region start / end |
| <kbd>Shift</kbd>+<kbd>8</kbd> | add a marker |
| <kbd>=</kbd> / <kbd>-</kbd> | zoom in / out |
| <kbd>Shift</kbd>+<kbd>;</kbd> | the whole project in view |
| <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>J</kbd> | type a timecode to jump to |
| <kbd>Ctrl</kbd>+<kbd>M</kbd> | render |
| wheel | scroll tracks |
| <kbd>Alt</kbd>+wheel | zoom around the mouse |

### The settings code

The **settings code** under the tiles holds the style and everything changed on top of it, and the
language, Economy UI and the new-version check of File › Preferences…. Copy it or write it down;
entered in the field below it after a reinstall, it brings all of that back. A code from an older
version brings its keys and leaves the language and both switches as they are. The case does not
matter, and a typo is refused.

VEGAS, Premiere Pro, After Effects, DaVinci Resolve and Final Cut Pro are trademarks of their
respective owners. Kinetren is not connected with them or endorsed by them.
