# Layout & Controls styles

## Purpose

Which program the person's hands know: the table of keyboard commands that keys, menus and hints all read, the five styles with their keys, wheel and panels, the window that offers them at the first entry and from Preferences, and the settings code that carries the choice to another install.

## Requirements

### Requirement: Keys, menus and hints read one table, and our style is the old handler
Every key of `handle_keys` except Esc and Enter SHALL be a row of the command table in `controls.rs`. The menus and the hints that name a key SHALL print it from that table. The first tile's table SHALL give every press the meaning the old literals gave it, including the modifiers they ignored.
Why: the owner, L1: "Our own tile goes first"; his default was set key by key over the rounds. A label that is a second literal lies in any other style (rule 17).

#### Scenario: Our style keeps every key
- **WHEN** each chord of the old handler, its lax variants and the free keys are looked up in the default table
- **THEN** each gives the old command or none; the menu labels read as before; the default is Classic with the owner's wheel
- **PATH** start the program without choosing anything → the panels, the keys, the wheel and the menu labels are as they were
- **TEST** t1700 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: Every style is a clean table
- **WHEN** the five tables are read
- **THEN** no chord stands on two commands, every key can be carried by a code, Esc and Enter are nowhere, all five have Space on the transport, and the four other programs zoom on Alt
- **PATH** open each tile → the list has each key once; Space still plays, holds and reverses
- **TEST** t1701 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: No key is printed past the table
- **WHEN** the toolbar source and the key-naming hints of all five catalogs are read
- **THEN** no accelerator is a literal, each hint has a slot for the key
- **PATH** choose a style → hover the toolbar's buttons → each hint names that style's key
- **TEST** t1715 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: A style moves the keys, the wheel and the panels at once
A tile SHALL change the keys, what the wheel does and where the panels stand, in the frame it is pressed, with no restart. Other programs' keys SHALL do the program's matching action; what that program has and we do not SHALL be named on the tile. All four arrangements SHALL keep every panel, the menu and the window buttons reachable; Classic SHALL be drawn as before.
Why: the owner, L1: "as in the best-known commercial programs". Reconnaissance F-UI-007: a keymap alone leaves the wheel behind, and a preset that lies is worse than none.

#### Scenario: The key and what prints it move together
- **WHEN** Premiere is chosen with an event under the playhead
- **THEN** S no longer splits, Ctrl+K does; the scissors' hint and the Edit menu's item say Ctrl+K
- **PATH** pick the Premiere tile → press S → nothing happens → press Ctrl+K → the event is split → hover the scissors → the status line says Ctrl+K → open Edit → the item says Ctrl+K
- **TEST** t1706 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: J, K and L run the transport
- **WHEN** a style has them: L, L, L, L, then J, then K; L, L and Space; separately in our style J and K
- **THEN** 1×, 2×, 4×, 4×; −1×; a pause with the base speed back; a pause by Space ends the run too; the speed widget shows the temporary speed; in our style the letters do nothing
- **PATH** pick the Premiere tile → press L → it plays → press L again → the speed strip shows 2× → press J → it plays backward → press K → it stops
- **TEST** t1707 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: The wheel follows the style
- **WHEN** the wheel turns over the tracks with Alt, Ctrl and no modifier, in our style, in Premiere's, and with a cell changed by hand
- **THEN** ours zooms on Ctrl only and scrolls bare; Premiere zooms on Alt, not Ctrl; the changed cell acts; the eased tail of Ctrl+wheel zooms only where Ctrl zooms
- **PATH** pick the Premiere tile → hold Alt and turn the wheel over the tracks → the timeline zooms around the mouse → hold Ctrl and turn it → it does not zoom
- **TEST** t1708 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: Each arrangement keeps every panel and the window controls
- **WHEN** each of the four arrangements is drawn at 1440×860
- **THEN** Classic has no header row and the old panel order; in the others the bin, the timeline and the meters stand where the arrangement says, and the menu and the close button stand at the window's top
- **PATH** pick the Premiere tile → the preview takes the top, the bin and the meters stand beside the timeline, a thin row carries the menu and the window buttons → press File → the menu opens
- **TEST** t1709 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: A style with Ctrl+= takes it from the interface zoom
- **WHEN** the Resolve style is chosen and Ctrl+= is pressed; our style is chosen again
- **THEN** the timeline zooms, the interface scale does not move; our style gives the interface zoom back
- **PATH** pick the Resolve tile → press Ctrl+= → the timeline zooms in, the buttons stay their size → pick our tile → Ctrl+= scales the interface as before
- **TEST** t1717 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: The style window, ours first, the marks credited
The window `kt_controls` SHALL show five tiles with a schema of the panels and no product's mark, ours first with its name over "like Vegas". The trademarks SHALL be credited to their owners, the program SHALL say it is not connected with them. The window SHALL say where the choice changes later. Preferences SHALL have one row with a door to it. Writers of the choice SHALL stay in `prefs_window.rs`.
Why: the owner, L1: "Our own tile goes first with the caption "like Vegas". Do not forget to note the trademarks and rights, that they belong to those to whom they belong."

#### Scenario: Tiles, marks and the door
- **WHEN** the window opens; a tile is pressed; another is pressed; Preferences' row is pressed
- **THEN** ours is first with its caption; the marks line, the not-connected line and the where-to-change line are shown; a press changes the style and shows what it lacks; the window stays; Preferences opens it
- **PATH** File › Preferences… → the Layout & Controls style row → Choose… → five tiles, ours first, "like Vegas" under it, the trademarks under the tiles → press a tile → the panels move behind the window
- **TEST** t1710 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: File → New keeps the style
- **WHEN** a style is chosen and a new project is made
- **THEN** the style and its keys stay
- **PATH** pick a tile → File › New → the keys and the panels are the same
- **TEST** t1716 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: The first entry asks once
At the first start that has the welcome window, the style question SHALL open before it, and the welcome window SHALL wait for its answer. A project passed by hand SHALL not spend the question. Esc SHALL keep the default. A record written by an older build SHALL count as asked.
Why: the owner, L1: "On first entry into the program or in the settings - offer to choose". The live run saw the welcome window drawn over the tiles, in a harness that was green.

#### Scenario: Asked once
- **WHEN** the first start with a project on the command line; the first start without one; Esc; the next start; a store of an older build
- **THEN** no question; the question, with the welcome window held back; the default stays; no question; no question
- **PATH** start the program for the first time → the style window stands alone, no welcome window over it → press Close → the welcome window opens → start again → no question
- **TEST** t1714 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: Any key can be changed, a taken key is asked
Customize SHALL offer the panels, the four wheel cells and every command, searchable by name and by key. A press SHALL give the key to the command; a key that is taken SHALL name its holder in the row outside the scroll, with Take it and Leave it; nothing SHALL move until the answer. Esc and Enter SHALL be refused with the reason, and Esc SHALL only let go of the capture. Play SHALL take one bare key. While listening, the program's keys SHALL sleep. It SHALL work again after the first time.
Why: the owner, L2: "everything can be customized". Rules 14, 16, 20.

#### Scenario: A key is assigned twice in a row
- **WHEN** Split gets Q, then W; Esc while listening; Enter while listening; a chord on Play; the window closes
- **THEN** each press assigns and does not act; Esc lets go, the window stays; both refusals show their reason; S no longer splits, W does
- **PATH** Customize → type "split" in the search → press the cap → it says "press a key…" → press Q → the cap says Q, the reset arrow appears → press the cap → press W → the cap says W
- **TEST** t1711 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: Every key name has its glyphs
- **WHEN** the printed name of every key a code can carry is checked against our fonts
- **THEN** none draws a square: the arrows print as words, their symbols are not in the fonts
- **PATH** Customize → press a cap → press the left arrow → the cap says Left
- **TEST** t1718 (`src/apps/kt-app/src/font_tests.rs`)

#### Scenario: A taken key is asked
- **WHEN** Split asks for M, the answer is Leave it; again, the answer is Take it; the command, then the style, are reset
- **THEN** the row names the marker command; Leave changes nothing; Take moves the key and the marker has none, its hint printing a dash; both resets return the table
- **PATH** press Split's cap → press M → under the list "M is already on: Add or remove a marker" with Take it from there and Leave it there → press Leave it there → nothing moved
- **TEST** t1712 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: Changes stay on top of the style
- **WHEN** a key is bound, bound back, unbound, reset; one of a command's two keys is given up
- **THEN** a change equal to the style is not stored; "no key" is carried by the code; the other key stays
- **PATH** Customize → change a key → the arrow appears → change it back → the arrow goes
- **TEST** t1705 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: The settings code carries the choice
The code SHALL carry the style, the arrangement, the wheel and every changed key, as Crockford Base32 in groups of five with a version and a CRC-16. A factory style SHALL take at most 10 characters. It SHALL read lower case, O for 0, I and L for 1, spaces and dashes. A wrong code SHALL be refused with its reason and SHALL change nothing. Its numbers SHALL be frozen. The store SHALL keep the same string, and a tile SHALL keep its last changes.
Why: the owner, L2: "get a "save code" of the settings, so that on a reinstall one can type it in (like saves in old games)". Reconnaissance F-UI-007: a short code holds the data only when the state is small, and only with an alphabet and a check made for hands.

#### Scenario: A code given today opens tomorrow
- **WHEN** the two frozen literals are decoded and the same choices are encoded
- **THEN** they match byte for byte: a renumbered table turns this red
- **PATH** write a code down → update the program → enter it → the same keys and panels
- **TEST** t1702 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: A code survives how a person writes it
- **WHEN** a code is entered in lower case, with spaces, with no separators, with O and I for 0 and 1
- **THEN** each gives the same choice; a factory style is at most 10 characters
- **PATH** copy the code by hand on paper → type it back in lower case → Apply → it is taken
- **TEST** t1703 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: A wrong code is refused
- **WHEN** every single letter of a code is changed in turn; garbage; a short string; an empty string
- **THEN** each is refused, none is applied
- **PATH** change one letter of the code → Apply → the error says there is a typo → the tile and the keys did not move
- **TEST** t1704 (`src/apps/kt-app/src/controls_tests.rs`)

#### Scenario: The code in the window and after a reinstall
- **WHEN** a typo is entered; the right code in lower case; the store is read by a new start; a tile is left and picked again
- **THEN** the refusal is shown and nothing changed; the choice is in force; the new start has it; the tile brings its changes back
- **PATH** under the tiles the Settings code with Copy → reinstall → enter the code in the field → Apply → the tile, the panels and the keys are back
- **TEST** t1713 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: The region's interior is cut out by a key and the Edit menu
"Cut out the region interior" SHALL be a command of the key table, bound to `C` in our layout and
unbound in the borrowed layouts, and SHALL have an Edit menu item with its chord; the key, the Edit
item and the empty-space item SHALL run one body, which cuts out the interior of the region from
every event it crosses and leaves the rest in place, as one undo step. Without a region the key and
the Edit item SHALL say so and change nothing.
Why: the owner, `v26.10` line 35 — "a cut(scissors) function of a region is needed, and it should also work
from the keyboard (is the "C" key free?)"; the action lived only in the empty-space menu (F-TL-015).

#### Scenario: C and Edit › Cut out the region interior give the same cut
- **WHEN** a region 20 000–40 000 ticks lies over an event and `C` is pressed; the cut is undone and Edit › "Cut out the region interior" (chord `C`) is clicked
- **THEN** no material is left inside the region, the remainders end and start at its edges, one undo restores the events, and the Edit item gives exactly the cut `C` gave
- **PATH** draw a region over part of an event (I, O) → press C → the event's middle is gone, both remainders stay where they were → Ctrl+Z → the event is whole → Edit menu → "Cut out the region interior" with C on the right → click → the same gap
- **TEST** t3102 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: No region, other layouts
- **WHEN** there is no region and `C` is pressed; the key list of every borrowed layout is read
- **THEN** the project is unchanged and the notice says "Nothing to cut out: draw a region first"; our layout prints `C` for the command, every borrowed layout prints no key
- **PATH** clear the region → press C → nothing is cut, the status line says to draw a region first
- **TEST** t3103 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A colour is taken from the screen with the eyedropper
Every colour button of the program SHALL carry an eyedropper beside it. A click on it SHALL arm it:
the cursor becomes a crosshair and the status line says to click a colour. While armed, the next
click anywhere in the program window SHALL be taken by the eyedropper alone — nothing under it acts
— and SHALL write the screen's colour under the pointer into that row as one history step. Esc, or the
eyedropper again, SHALL put it down without writing. Where the screen cannot be read the bell SHALL
say so. The texts SHALL exist in all five catalogs.
Why: kkt-26.11.01b line 3 (B2): "greenscreen has no eyedropper to click the same preview frame or
to take a colour from the screen anywhere else".

#### Scenario: The key colour is picked from the preview's frame
- **WHEN** a Greenscreen slot's pipette is clicked, then the preview's picture is clicked
- **THEN** the status line said to click a colour; the key colour is the screen's colour there, written as one history step; the preview did not start playing; the pipette is down
- **PATH** double click a clip → its effects window → + effect… → Greenscreen → the pipette beside Key → the cursor is a crosshair, the status line says to click a colour → click the preview's picture → Key shows the frame's colour, the background goes transparent
- **TEST** t3120 (`src/apps/kt-app/src/input_work_tests.rs`), live scenario `src/scripts/live/eyedropper.py` (`./scripts/live-check.sh`)

#### Scenario: Esc or the pipette again puts it down
- **WHEN** the pipette is armed and Esc is pressed; then armed and clicked again
- **THEN** each time it is down, the effects window is still open and no colour was written
- **PATH** the pipette → crosshair → Esc → the arrow is back, the window stays → the pipette twice → the arrow is back
- **TEST** t3121 (`src/apps/kt-app/src/input_work_tests.rs`)

#### Scenario: Every colour button has it
- **WHEN** the kt-app sources are read for colour buttons; the catalogs are read
- **THEN** every colour button has the eyedropper call beside it; the three eyedropper texts exist in all five catalogs and the armed line names Esc
- **PATH** any colour row — a title's fill, a tint, a transition's colour — shows the pipette after its colour swatch
- **TEST** t3122 (`src/apps/kt-app/src/input_work_tests.rs`)

### Requirement: Fit the preview is a command of the controls table
"Fit the preview" SHALL be a command of the closed list with a frozen number, bound to Shift+0 in every style and shown in
the preview's zoom menu with its key; egui's interface zoom SHALL keep Ctrl+0.
Why: one table for keys and labels (rule 17); a settings code given before this command must still open.

#### Scenario: The command and the old code
- **WHEN** the key list is read in each style, Shift+0 and Ctrl+0 are pressed, and a settings code made before this command is entered
- **THEN** the command stands in View with Shift+0 in every style; Shift+0 fits the preview and Ctrl+0 resets the interface zoom; the old code opens with the command at its default
- **PATH** Help → Keys → the View group holds "Fit the preview — Shift+0" → zoom the preview out → Shift+0 → it is whole; Ctrl+0 → the interface returns to its own size
- **TEST** t4229 (`src/apps/kt-app/src/layout_tests.rs`), t1702 (`src/apps/kt-app/src/controls_tests.rs`)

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

### Requirement: A zoomable canvas has the one view behaviour
Every zoomable canvas SHALL read its input through one shared reading and move through one shared glide: Ctrl+wheel and a
pinch anywhere over the canvas (by the pointer's rectangle, over its nodes and handles too), smooth and anchored at the
pointer; the wheel SHALL pan an axis the content overflows and SHALL NOT also scroll the window; a middle drag SHALL pan;
Frame all SHALL fit the content. A glide SHALL ask frames only while it moves; a change of the canvas's layout SHALL be
shown at once.
Why: the owner's kkt-26.12.05 z5/z6 — the graph's Ctrl+wheel worked "every other time", nothing was smooth, Frame all did
nothing; the preview had "the same cheapness".

#### Scenario: The shared glide and anchor
- **WHEN** the glide runs at frame times of 1/60, 0.1, 0.25 and alternating; a zoom is anchored at a point; Frame all fits a content
- **THEN** it converges without overshoot at every one; the point under the pointer stays; the content is inside the margin
- **PATH** (no gesture: the shared view's arithmetic under the preview's and the graph's gestures)
- **TEST** t4412, t4413 (`src/apps/kt-app/src/canvas_view.rs`)

#### Scenario: The preview zooms continuously and glides
- **WHEN** Ctrl+wheel is turned over the preview, up to the range's end and down
- **THEN** the zoom walks continuously to 400 % and to 25 %, the canvas glides to it, a look composes nothing and the program at rest asks no frame
- **PATH** the pointer over the preview → Ctrl+wheel up → the picture grows smoothly around the pointer, the corner says a percent → on to 400 % → Ctrl+wheel down to 25 % → hands off: nothing moves
- **TEST** t3599 (`src/apps/kt-app/src/idle_tests.rs`), t3597, t4229 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A key is read as pressed
A command key SHALL be read as the key the person pressed: where Shift with NumLock on turned a numpad digit into a
navigation key, the physical digit SHALL be read.
Why: the owner's z6 — Shift+0 on the numpad did not fit the preview.

#### Scenario: Shift and the numpad's 0 fit the preview
- **WHEN** the preview is zoomed in and Shift with the numpad's 0 is pressed (the event's key Insert, its physical key the digit)
- **THEN** the preview is at Fit
- **PATH** the preview zoomed in by Ctrl+wheel → Shift held, numpad 0 pressed → the picture is whole again, the corner says Fit
- **TEST** t4414 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Every zoomable view is one canvas
The effect graph, the preview, the curve editor and the timeline SHALL share one canvas view. Ctrl+wheel and a pinch
anywhere over the canvas, its children included and nothing above it, SHALL zoom it smoothly about the pointer, keeping
the canvas point under the pointer fixed at every frame of the ease. A middle drag SHALL pan it. Frame all (its key, the
corner or menu item, a double click on empty canvas) SHALL ease the content into the viewport and keep it framed while
nothing else moves the view. The zoom keys SHALL act on the canvas under the pointer. Where Shift+Num0 is bound, the
numpad's shifted 0 (Shift+Insert) SHALL do the same over a canvas. An ease SHALL repaint only while it moves. The effect
graph SHALL be drawn through the view's transform with text and widgets sized by the zoom and its chips as a lower level
of detail of the same layout.
Why: the owner, kkt-26.12.05 z5, z6; UI checklist 31; invariant 12.

#### Scenario: The anchor holds through the ease, on a long axis too
- **WHEN** a canvas view over a 10-hour time axis is zoomed by three Ctrl+wheel notches at a pointer, and the harness steps frames until the ease ends
- **THEN** at every frame the canvas point under the pointer is within 0.5 px of where it was; the zoom ends at 1.2³ of the start; no repaint is asked a frame after the ease
- **PATH** over the timeline of a ten-hour project, rest the mouse on an event → turn Ctrl+wheel up three notches → the timeline grows smoothly, the event stays under the pointer the whole time → stop → nothing moves any more
- **TEST** t4438, t4439 (`src/apps/kt-app/src/canvas_view_tests.rs`)

#### Scenario: The graph zooms over a node, pans, and frames all
- **WHEN** the effects window holds a chain of six effects; Ctrl+wheel is turned with the pointer over a node, then over empty canvas; a middle drag is made; Frame all is pressed; the window is resized
- **THEN** both wheel turns zoom about the pointer; the nodes' text grows with them and stays sharp; the middle drag moves the graph both ways; Frame all brings every node into view; the resize re-frames only while framed
- **PATH** open an event with six effects → double-click it → the graph shows all six → turn Ctrl+wheel up over the third node → the graph grows smoothly around that node, its sliders larger → turn it down over empty space → it shrinks around the pointer; past a point the nodes become text, then chips, in place → hold the wheel and drag → the graph slides → press Frame all → the six nodes ease into view
- **TEST** t4440 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: The graph's layout is today's at zoom 1
- **WHEN** the graph's test chains are laid out at zoom 1, pan 0
- **THEN** every node, chip, end and wire rect equals the fixture captured from the code before this change
- **PATH** open the effects window of each test chain → at the opening zoom of 1 every node stands where it stood before this change
- **TEST** t4441 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: Levels of detail without flicker, and a bounded glyph atlas
- **WHEN** the zoom is swept from 0.3 to 2 and back in eased steps, and held at 0.75 ± 0.02 for ten frames
- **THEN** the level changes once each way at its threshold, never back and forth at 0.75; the font atlas grows only by the whole pixel sizes passed
- **PATH** in the effects window turn Ctrl+wheel down slowly → the detailed nodes become text nodes at one point, then chips at another, each change once → turn it back up → they return once each
- **TEST** t4442 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: A long chain opens banded, and the bands stay after a zoom
- **WHEN** a chain of thirty effects opens in a narrow window, the window is widened, then the graph is zoomed and the window narrowed
- **THEN** it opens framed in bands; widening re-bands while framed; after the zoom, narrowing moves no node
- **PATH** open an event with thirty effects in a narrow effects window → the graph shows them in bands with nothing hidden → widen the window → the bands re-flow → turn Ctrl+wheel once → narrow the window → no node moves
- **TEST** t4443 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: The preview zooms smoothly, its overlays follow, and the numpad frames it
- **WHEN** a mask is drawn on the preview, Ctrl+wheel is turned over its vertex, Shift+Insert is pressed over the preview, then Shift+Num0
- **THEN** the picture zooms smoothly about the pointer and the vertex stays on its picture point at every frame; Shift+Insert and Shift+Num0 each bring the preview back to Fit
- **PATH** draw a mask on the preview → turn Ctrl+wheel over its corner → the picture grows smoothly around the corner, the corner handle stays on the same spot of the picture, the corner button reads the rounded percent → press Shift and the numpad's 0 (NumLock on) → the picture eases back to Fit
- **TEST** t4444 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The curves and the timeline ease about the pointer
- **WHEN** an automation lane and the timeline are each zoomed by Ctrl+wheel at a key and at an event, panned by a middle drag, and fitted
- **THEN** the key and the event stay under the pointer through the ease; the middle drag moves time (and tracks on the timeline); fit shows the whole carrier and the whole project; no decode is requested during the timeline's ease
- **PATH** open an automation lane → turn Ctrl+wheel over a key → the lane grows smoothly around the key → hold the wheel and drag → time slides → click fit → the whole curve shows → on the timeline turn Ctrl+wheel over an event → it grows around the event → middle-drag → time and tracks slide
- **TEST** t4445 (`src/apps/kt-app/src/layout_tests.rs`), t4446 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Every canvas answers every gesture, and rests
- **WHEN** each entry of `CANVASES` is opened in the harness and given Ctrl+wheel over a child and over empty space, a middle drag, Frame all by key and by double click, and Shift+Insert where Shift+Num0 is bound; then all four stand open on the heavy showcase at rest with the mouse moving over a static place
- **THEN** each gesture changes the content's screen rect as stated; at rest no frame is asked by any canvas and the processor stays idle
- **PATH** open the effects window, the preview, an automation lane and the timeline in turn → in each, Ctrl+wheel over a child and over empty space zooms around the pointer, a middle drag pans, Frame all fits, Shift with the numpad's 0 fits where it is bound → leave all four open and move the mouse over a static place → nothing redraws
- **TEST** t4447 (`src/apps/kt-app/src/canvas_view_tests.rs`, `src/apps/kt-app/src/idle_tests.rs`)

### Requirement: Ours and VEGAS are two tiles
The Layout & Controls window SHALL offer six tiles, ours first under the program's own name with no "like …" line, then
VEGAS. Choosing ours SHALL give the keys, wheel and panels it gave before; choosing VEGAS SHALL give the plain wheel
that zooms the timeline and J, K, L on the transport. A project or a store of a person who had our tile SHALL keep it.
Why: the owner, 2026-11-07: "we make a separate tile for us, and for vegas a separate one for them too".

#### Scenario: Two tiles, one unchanged
- **WHEN** the person opens Layout & Controls, sees the tiles, picks VEGAS, rolls the wheel over the timeline and presses L, then picks the program's own tile
- **THEN** six tiles stand with ours first and without "like"; under VEGAS the wheel zooms and L plays; under ours every key and the wheel are those of the frozen table
- **PATH** File › Preferences… → Layout & Controls… → six tiles show, the first says "Kinetren" → click "VEGAS Pro" → the tile is marked; close; roll the wheel over the timeline → the timeline zooms; press L → it plays; reopen → click "Kinetren" → the wheel scrolls in time as before
- **TEST** t4256 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: The settings code carries the language, the economy UI and the update check
A code made by this build SHALL carry them; entering it SHALL apply them with the keys; entering a code of the former
version SHALL change none of the three.
Why: the owner, 2026-11-07, answer 2.

#### Scenario: Old code, new code
- **WHEN** a code is made with Russian, economy UI on and the update check off, and entered after a reset to the defaults; then a version-1 code is entered
- **THEN** the first sets all three; the second sets its keys and leaves the language and both switches
- **PATH** Layout & Controls… → Settings code → copy the code → Preferences… → set English, economy off → Layout & Controls… → paste the code → Enter → the menus are Russian and economy UI is on; paste a code of the former version → the keys change, the language stays
- **TEST** t4257 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: The interface scale always has a key
A style that binds Ctrl+=, Ctrl+− or Ctrl+0 SHALL give the interface scale Ctrl+Alt+=, Ctrl+Alt+−, Ctrl+Alt+0; the key
list SHALL name whichever keys change the scale in the chosen style.
Why: the owner, 2026-11-07, answer 3; today Resolve's and Final Cut's styles leave the scale without a key.

#### Scenario: The scale under a style that takes Ctrl+=
- **WHEN** Resolve's style is chosen and Ctrl+Alt+= is pressed twice, then Ctrl+Alt+0
- **THEN** the interface grows two steps and returns; Ctrl+= zooms the timeline; the list shows Ctrl+Alt+= for the scale
- **PATH** Layout & Controls… → click the Resolve tile → close; press Ctrl+Alt+= twice → the interface grows two steps; press Ctrl+= → the timeline zooms; Ctrl+Alt+0 → the interface is back
- **TEST** t4258 (`src/apps/kt-app/src/controls_tests.rs`)

### Requirement: A failed cell of a gallery is one cell
A panic while one cell of a gallery is computed SHALL be that cell's failure: it stays Loading and is not
asked again until the windows close, and the cells behind it come.

Why: found-defects 843 — one cell's panic poisoned the lock of the scene, and every later cell of the
session panicked on it.

#### Scenario: One broken cell
- **PATH** An event's effects window → + effect… → one cell stays Loading → the cells beside it fill → pick another effect → its gallery fills too
- **WHEN** the computing of one cell panics
- **THEN** it is marked failed and the next cell comes
- **TEST** t3264 (`src/apps/kt-app/src/fx_thumbs.rs`)

### Requirement: A value-axis curve is edited by points with the keyframe graph's gestures
A curve row SHALL be drawn by one curve editor: a square with both axes fixed 0..1 (the diagonal is "do
nothing" and MUST NOT move), the curves of one plugin as tabs inside ONE rectangle, the selected curve in
its colour, its points as circles. The point gestures SHALL be one module for every editor of points: a
press on a point grabs it — by the PRESS point, within a grab zone of 9 px —, a press on empty space adds a
point on the curve, a drag moves, a double-click deletes (never an end), the arrows move by 1/255. One
gesture SHALL be one undo step. The ends of a tone curve SHALL move along `x` only, the ends of an attribute
curve along `y` only; a point of a cyclic curve dragged past an edge SHALL come in at the other. The
selected point's `x` and `y` SHALL be two fields in codes 0..255. Each curve SHALL be reset alone. The
keyframe editor (`automation::draw`) SHALL keep its behaviour and SHALL take its point gestures from the
same module; a second grab constant MUST NOT exist.
Why: the card's item 221 — two editors that each kept its own gestures drifted apart; and the Lumetri
complaint that a point placed by the eyedropper cannot be grabbed.

#### Scenario: The gestures on a curve
- **PATH** open a clip's effects → add Color Curves → the square stands with the diagonal, the nine tabs above it → click on the diagonal at a quarter of the width → a point appears there, selected → drag it down → the shadows fall, the history has one step for the drag → double-click the point → it is gone, one step → press on an end of the Luma curve and drag it right → it slides along the bottom edge only → select the point again and press an arrow → it moves by one code
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`); the arrow's one-code move is walked on the real display by `scripts/live/color_curves.py`

#### Scenario: The seam of a hue curve
- **PATH** open the Hue→Hue tab → drag a point past the right edge → it comes in at the left, the curve is one line across the seam
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Reset one curve
- **PATH** move points on Luma and on Red → click "reset this curve" with Red selected → Red is the diagonal again and Luma keeps its points
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The eyedropper places points that can be grabbed at once
- **PATH** open the Hue→Sat tab → press the eyedropper and click a colour in the preview → three points stand on the curve: the centre at that hue, selected, and its two boundaries → press the centre → it is grabbed by the first press
- **TEST** t4921 (`src/apps/kt-app/src/layout_tests.rs`)
