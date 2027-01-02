# Timeline interface

## Purpose

The GUI contract of kt-app (eframe/egui): the cost of a frame and the repaint policy, the video display
clock, the layout and gestures of the timeline, the effect windows and input fields, thumbnails and the preview of
events, localisation — everything the owner demanded in the words "UI/UX is made for the
user" and that is fixed by harness tests.

## Requirements

### Requirement: Repaint only on motion, the cost of a frame is bounded
The UI SHALL request a frame only while something is MOVING: any animated state
MUST converge and release the repaint. At rest NO frame is requested: a background thread that has
something to show wakes the UI (`wake`), and a state on a clock asks for exactly the frame it needs
(`KtApp::rest_wake`). During playback the delay is 16 ms, and it is a ceiling on the rate as well: a wake, an
ease or a texture upload while something moves lands on the next frame of that cadence (`wake::pace`), never a frame of its
own. The preview's frame key SHALL be a tick
aligned to the project's fps grid, and not a raw tick. In the draw paths there MUST NOT be allocations
or clones of structures per frame: snapshots are `Arc` clones of the caches keyed by the model's
revision, the preview's composition buffer is reused. Thousands of painter primitives (the waveform,
the meters' glow) SHALL be drawn as one mesh. UI caches invalidated by the epoch of the burst cache
SHALL be throttled during playback (the coverage bars — no more often than 4 Hz).
Why: the "burning" meters kept 60 fps while idle and heated the whole system, the raw tick
re-uploaded the preview texture 60 times a second, and the epoch changes with every insertion — during playback
this is a storm of polls under the cache's mutex (invariant 12 of the root AGENTS.md). A tick of 4 Hz
then drew the whole window for nobody: 36 % of a core at rest on the software rasterizer, and the
owner's "IS IT IN THERE COUNTING BITCOINS OR WHAT, ON PAUSE".

#### Scenario: When idle the frames are rare, 60 fps during playback
- **WHEN** the application is idle (paused, nothing moves) or is playing
- **THEN** at rest there are no frames: the last one asks for no next frame at all, a status line and unsaved work ask for exactly their moment, and during playback the delay is 16 ms; pausing the player parks the threads
- **PATH** leave the program with nothing moving → the window stands and draws nothing; press Play → the picture and the meters move at full rate; press Pause → the meters fall and stop
- **TEST** t20 (`src/apps/kt-app/src/app.rs`), t1833 (`src/apps/kt-app/src/idle_tests.rs`), t20 (`src/libs/kt-engine/tests/player_dynamic.rs`)

#### Scenario: A warm run is drawn over the frames that show it
- **WHEN** an event is reversed, stretched by a speed, or both, and part of its source is warm in the cache
- **THEN** the cache is asked about the material the event reads (`clip_material_window`: under a speed its span) and each warm run is drawn where the event shows that material (`clip_timeline_span`: reversed mirrored, a speed's span laid over the event); before, the forward line drew a reversed event's bars mirrored and a stretched one's unstretched (found-defects 1180, invariant 4)
- **PATH** reverse a video event → play its first moments of source → its green coverage bar stands at the event's right end, over the frames that show that material
- **TEST** t3680 (`src/libs/kt-model/tests/nest.rs`), t3681 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: While playing the UI draws at the cadence, not once per wake
- **WHEN** the program plays, its threads compose pictures, the timeline's ease follows the playhead and a detached window follows the time
- **THEN** no UI frame begins sooner than 16 ms (33 ms in the economy mode) after the previous one BEGAN for anything the program asks itself: a wake (`wake::now`, `soon`, `later`), a frame's own repaint (`wake::repaint`: the preview texture filled, a canvas or timeline ease) and a detached window's ask for the main one (`wake::repaint_root`) wait for the next frame of the cadence; only input starts a frame earlier. On a screen with no vsync the UI drew one frame per composed picture on top of the cadence, ~110 frames a second at a normal load and ~460 under a full live run, and llvmpipe held about 9 cores drawing them (found-defects 1177)
- **PATH** open the heavy showcase → press Play → the picture and the playhead move as before; the window draws at most ~62 frames a second
- **TEST** t3670, t3676 (`src/apps/kt-app/src/wake.rs`: egui takes its predicted frame time off a delayed repaint, `wake::after` adds it back), t3684 (a frame asked at once while playing is ONE frame, not egui's double repaint: found-defects 1182); live `idle` (the play's UI frames a second, at most 75, the preview's vfps beside them, and who asked them); every live scenario's `done()` (a second of play above 75 frames with no input is red, naming `ui_causes`)

#### Scenario: The meters converge and release the repaint, and go out when paused
- **WHEN** the sound has stopped or the transport is stopped
- **THEN** the meter's "activity" means the movement of the bars, not "the bar is above the minimum"; the decay converges to the floor within the normal fall time and the repaint is released; the measurement under the cursor holds only while the cursor is moved; the glow of a row depends on its own dB row, not on the level along the whole height
- **TEST** t38, t121 (`src/apps/kt-app/src/meters.rs`)

#### Scenario: The preview key is aligned to the grid, V-fps is honest
- **WHEN** the playhead moves within one frame cell
- **THEN** the preview key does not change and the texture is not re-uploaded; the V-fps counter of the performance panel counts the NEW frames shown, not the ui frames
- **TEST** t39 (`src/apps/kt-app/src/app.rs`)

#### Scenario: The meters' glow is one mesh
- **WHEN** the meters with the zonal glow are drawn
- **THEN** the glow is one vertical mesh with stops at the zone boundaries (not hundreds of ellipses), is drawn BEFORE the LED segments of both bars and does not go onto the panel
- **TEST** t40 (`src/apps/kt-app/src/meters.rs`)

### Requirement: Video display clock is interpolated; the playhead lives in audio frames
The DISPLAY position during playback SHALL be interpolated between the steps of the master clock
(the cpal callback, a quantum of up to 42.7 ms) with the smoothed output latency; the raw
playhead of the transport MUST NOT be read for display during playback. Navigation "strictly to the right of the
current position" SHALL work on values aligned upward to audio frames: the transport stores 48 kHz frames, and the round-trip "tick → frame → tick" truncates downward.
Why: without interpolation video physically did not show more than 24 frames/s at
any quality and backend; without alignment the "Forward" button silently got stuck at
one point (capability `transport`).

#### Scenario: Interpolation covers all cells of the grid
- **WHEN** the audio quantum is 2048 samples, the UI is 60 Hz
- **THEN** the display position passes every cell of the frame grid without skips; without interpolation the ceiling is 24 frames/s
- **TEST** t56 (`src/libs/kt-engine/src/player.rs`)

#### Scenario: "Forward" advances the cursor
- **WHEN** the user presses "Forward" at a stop point lying on a tick that is not a multiple of 15
- **THEN** the cursor moves on to the next point, rather than staying a tick to the left of the target; "the end" accounts for the markers and the boundaries of the region to the right of the material
- **TEST** t94 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The timecode shows the display clock and works during playback
- **WHEN** the timecode input mask (Ctrl+L) is opened during playback
- **THEN** the input goes into the same rectangle and monospace font, the digits are typed right to left, the digit events are consumed from the queue (they do not go to the hotkeys), the time shown is the interpolated display clock; to the left of zero the timecode is drawn with a sign
- **TEST** t98 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Numerical stability of UI animations
UI animations SHALL use an analytic solution (an exponential) or
exponential smoothing, rather than an explicit integration scheme: `stable_dt` after an
idle period arrives up to 250 ms. The animation tests SHALL run bad dt values (0.1, 1/30,
alternating). Everything that goes into the sound SHALL be clamped in the engine.
Why: the fader flew to 400 dB in three frames — "painful to the ears".

#### Scenario: The fader does not diverge on bad dt
- **WHEN** the fader's animation receives dt 0.1 s, 1/30 s and their alternation
- **THEN** the value moves monotonically towards the target and does not diverge; the master volume is clamped by the engine independently of the UI
- **TEST** t84 (`src/apps/kt-app/src/meters.rs`), t84 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: Holding the space bar accelerates, and does not toggle
- **WHEN** the space bar is held for longer than 220 ms
- **THEN** the speed multiplier moves towards the ceiling of 4× along an exponential (stable on bad dt), play/pause does not toggle, releasing returns the base speed and the sign of the reverse; a short press is the ordinary play/pause; the speed widget shows the TEMPORARY speed
- **TEST** t120 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Panels stay within bounds, the interface runs to the edges, edges do not steal clicks
A panel MUST NOT grow because of its content (for width `auto_shrink`, the columns are not a `Grid` with Extend, with a `max_size` safeguard); the preview does not collapse when the column's content is long. The interface SHALL be drawn on the full `content_rect` without the default 8 px. The limits set at the owner's request MUST NOT change without a new request: the left column 420 px, the meters panel 90 px, the minimum window 640×640, the ceiling of the timeline's height. The resize edges (8 px for the side, 16 px for the corner) SHALL send `BeginResize` at the press itself, and everything within 16 px of the window's edge (window buttons, menus) SHALL fall into the zones without resizing. After `StartDrag`/`BeginResize` the pointer SHALL be released explicitly (X11 does not send ButtonReleased).
Why: "the preview disappeared without trace", "AGAIN I cannot change the width of the widget" and "the media widget is squeezed in width FOR THE THIRD TIME" — three rounds in a row.

#### Scenario: The panels share the space with the preview and do not grow
- **WHEN** the left column receives long content, the separator is dragged, the edges and corners of the window are pressed
- **THEN** the column stays within its bounds, the preview takes the centre; the separator lives at the ACTUAL edge of the panel and is draggable; the edges give the resize cursor and `BeginResize`; the resize zones do not steal clicks from the buttons; the top zone is given to the preview
- **TEST** t76 (`src/apps/kt-app/src/layout_tests.rs`), t77 (`src/apps/kt-app/src/app.rs`)

#### Scenario: Dragging the window from the top is continuous and takes no space
- **WHEN** the window is dragged by the invisible strip above the preview in the maximised window
- **THEN** the strip works across the full width, including above the preview, and does not take height from the preview; clicks on the preview are accepted below it
- **TEST** t85, t97 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The meters and the minimum window
- **WHEN** the window is shrunk, the meters panel is stretched
- **THEN** the window is not smaller than 640×640, the meters take the full width of their panel up to the edge, the width limit of the meters is 90 px, and an LED segment lights up entirely or not at all and does not cross the zone boundary at any grid step
- **TEST** t86, t97 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The buttons at the window's edges are clicked
- **WHEN** the window button (minimise/close) 16 px from the edge is pressed and released, and also the meters' separator
- **THEN** the window command is sent after an EXPLICIT release; the resize does not intercept the press
- **TEST** t101 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The width of the media bin and of the cards
- **WHEN** the bin's cards are moved onto the timeline, the poster is selected
- **THEN** the bin's layout does not change from the move; the poster is the most informative frame (flat frames are filtered out); the limit of the column's width is not squeezed "by analogy" with its neighbours
- **TEST** t87 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: The height of each track is its own, and this is a convenience, not an edit
- **WHEN** the bottom edge of a row in the gutter is dragged, the menu item resets the height
- **THEN** the override beats the computed height and is clamped to [THIN_ROW_MIN, ROW_H_MAX]; the "unsaved" asterisk does not light up — the row's height lives in the workspace, not in the project
- **TEST** t262 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A live probe in the real window, not in the harness
- **WHEN** the panel's limit, a drag, a key or an input that the harness has already shown green are checked
- **THEN** the probe is done in the real kt-app window (X11/XTest, ImageMagick screenshot): the harness catches the layout, the probe catches "what the person sees"; one does not replace the other (the lesson of "you did not check", capability `durability`)
- **TEST** `src/scripts/ui-probe.py` (`geom`/`drag`/`key`/`type`), live scenarios `src/scripts/live-check.sh`

### Requirement: Panel order and one hint in one place
Everything that is filled in during a frame (the hover hint) SHALL be drawn at the END of the frame by a separate non-interactive layer; a panel drawn before the sources MUST NOT read it. The hint SHALL be exactly one — the bottom right of the status line through a single sink, priority hover → mode → message → standby line; there are no pop-up instruction tooltips. The test SHALL check what is DRAWN, not the internal field.
Why: "WHERE HAVE THE BUTTON HINTS GONE?!" — the status bar was a second panel of the frame and always read an empty hint; the tests read the field after the frame and were falsely green.

#### Scenario: The hint reaches the status line
- **WHEN** the cursor is over a button, a zone of the timeline, a combo box, the preview, the meters
- **THEN** the rendered status line contains the contextual hint; the timeline has hints per zone (marker, region border, ruler, track, trim, clip, empty place)
- **TEST** t83 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The hints of shared widgets inside windows also arrive
- **WHEN** a parameter widget inside `Window::show` (where there is no `&mut KtApp`) is hovered
- **THEN** the hint goes through the sink and is shown in the same place of the status line; an unknown kind of generator is announced loudly, not as an empty cell
- **TEST** t518 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Do not waste space; text fits
A new strip, row or column SHALL be introduced only when it is proven that
the content cannot be placed in an already occupied place. The name of a label SHALL be written on
the time caption row, the name of a bin group — in the gap of the frame's top line,
a long track name — as a tag with a backing a row BELOW the clip's name, the name of a transition
kind — inside the transition window. A long name SHALL be truncated rather than stretch the strip, by the one helper of the rule "Text
fits" (capability `ui-reach`). Obvious captions ("zoom:", "FPS:", "(loop)") and
duplicating a highlight with text MUST NOT exist.
Why: the strip for labels stood empty in any project without labels; "do not make a mess out of letters… write the names of the tracks EXACTLY under the names of the clips".

#### Scenario: The track's tag and the cursor's trail
- **WHEN** a track's name is long, the cursor is playing
- **THEN** the tag stands on the row below the clip's name and does not stick out past the track; the full name is in the hint; the cursor's gradient glows from the side of play and does not run onto the cache's stripes
- **TEST** t102 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Bin groups without extra height
- **WHEN** cards are merged into a group, selected with a frame, dragged, searched with Ctrl+F
- **THEN** the frame is the union of the cards, the name is in the gap of the top line, the lock is a group of one member; dragging drags the whole group by one delta; deleting media cleans up the groups and the layout
- **TEST** t99 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Bin cards' texts never meet
- **WHEN** six files with long names are in the media bin (free layout), one card moved into the second place before the others came, and the files are missing
- **THEN** each card's name is one row cut with an ellipsis inside its card; a card added later goes to a free place, where the cards are drawn, never onto another; a picture's or a missing file's "no end" length (1000 hours) is not shown; the Layout & Controls tiles' captions are cut inside their tiles the same way
- **PATH** add six files with long names to the bin, one of them moved into the second place → every card's name ends with "…" inside its own card, no two cards lie on each other, no length of a thousand hours is shown
- **TEST** t3761 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A clamped bin is laid out once, not per frame
- **WHEN** 300 cards keep places for a column far wider than the bin's, so every one is clamped; the pointer moves over the bin for twenty frames; then one card is moved
- **THEN** where the cards are drawn is laid out once and the pointer's frames read it (no search per frame); the moved card lays them out again (bin-card-names, spec-features' B1: the quadratic search ran on every hover frame)
- **PATH** a bin of 300 cards kept for a far wider column, all clamped → move the mouse over the bin → the cards stay where they are drawn and the bin answers at once → drag one card → the cards are laid out again around it
- **TEST** t3761b (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Long names are truncated in all languages
- **WHEN** a caption is longer than its budget (menu headings 160 px, rows of the performance panel 190 px) in any of the five languages
- **THEN** the caption is truncated with an ellipsis and does not push the panel; two-column rows are measured as assembled, not as templates
- **TEST** t128, t127 (`src/apps/kt-app/src/layout_tests.rs`), t255 (`src/apps/kt-app/src/reach_tests.rs`, capability `ui-reach`)

### Requirement: A useful default; an action does not switch off a neighbouring state
The useful mode SHALL be on by default, and a modifier turns it OFF (the magnet on a move; Ctrl removes it). Esc SHALL clear the region, but not the loop.
Edits of the CONTENT and edits of CONVENIENCE SHALL live in two baskets: only content raises the asterisk and starts the autosave; convenience (region, loop, zoom,
scroll, the bin's layout, track names) is written in passing and never looks like an edit. A new flag "something has changed" MUST NOT be introduced.
Why: the asterisk lit up from scrolling, Esc switched off the loop, the magnet did not work without the two edges hitting at the same time.

#### Scenario: The move magnet
- **WHEN** a clip is dragged towards a neighbour; the clip's link group stands on the same boundaries; Ctrl is held
- **THEN** the edge sticks to the target (the candidate "without snap" does not take part in the comparison), the partner is excluded from the targets, the yellow line returns together with the result; Ctrl temporarily removes the magnet; on the old formula the test gives 93910 instead of 90000
- **TEST** t95 (`src/apps/kt-app/src/timeline.rs`), t95 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Content dirtiness ≠ convenience, Esc does not switch off the loop
- **WHEN** the user moves the region/zoom/the bin's layout, then presses Esc
- **THEN** the asterisk does not light up, the autosave is not started; the region is cleared, the loop remains armed (the button's third state — "armed without a region")
- **TEST** t96 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Navigation, follow and file DnD
A jump to a stop point SHALL show the cursor even when paused (a deferred reveal where the sizes and zoom are known). The follow mode SHALL restore itself:
playing + the region entirely visible + the cursor inside + ≥ 1.5 s after a manual
scroll; a Shift-vertical does not switch follow off. Shift+A/Shift+D SHALL pull the edge of the
region from the jump. A file drop SHALL land under the mouse with a silhouette: on X11 the position
is read from the X server directly (winit does not give coordinates during DnD), on Wayland —
an honest fallback to the playhead; the hover position lives until the drop itself. A single
click on the preview SHALL wait for the double-click window (300 ms): a single one — play/pause,
a double one — detaches/returns the preview.
Why: Home/End left the window in place; a drop always landed on the playhead, because
the hover was erased by an unconditional `take()` in the same frame.

#### Scenario: Jump and follow
- **WHEN** Home/End while paused; it is playing and the user has turned the wheel
- **THEN** the cursor is shown; follow returns only after the grace period, with the region visible
- **TEST** t88 (`src/apps/kt-app/src/layout_tests.rs`), t72 (`src/apps/kt-app/src/timeline.rs`)

#### Scenario: Shift+A / Shift+D pull the edge of the region
- **WHEN** there is no region and Shift+D is pressed
- **THEN** the right edge goes to the new position, the left one — to the position BEFORE the jump; the cursor is not thrown back to the start of the region; the asterisk does not light up
- **TEST** t119 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The media bin scrolls itself at the edge and by the wheel during a drag
- **WHEN** a card is dragged towards the bin's bottom edge; the wheel is turned over the bin during a drag
- **THEN** the list moves along the auto-scroll curve (bypassing egui's gate that mutes the wheel over a ScrollArea during a drag), the card's position is NOT rolled back; the border of "move onto the timeline" is taken by `clip_rect`, not by `max_rect` inside the ScrollArea
- **TEST** t118 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: File DnD and a click on the preview
- **WHEN** a file is dragged over the timeline and dropped; the preview is clicked once and twice
- **THEN** the hover position is kept until the drop and taken only at the drop; the geometry "x → tick, y → row" — only through the frame's geometry cache; a single click gives play/pause after the window expires, a double one cancels the single and toggles detaching
- **TEST** t47, t74, t51 (`src/apps/kt-app/src/app.rs`)

### Requirement: Timeline row geometry is one and has no divisions by height
Mapping of positions outside drawing SHALL go only through the frame's geometry cache with the rows from `Project::rows()`; there MUST NOT be own formulas "offset(kind)+lane". Rows of DIFFERENT height: the service rows (morph/camera) are three times lower than the clip tracks, a floor of 10 px for the height; the tops of rows are prefix sums inside the cache. Not a single division by the row height: "which row" — by the table, "the share within a track" — by the clip row, the zoom anchor — by the same table. The limits of the vertical layout 30/84/16/120 MUST NOT change.
Why: the formula `(rel / lane_h).floor()` lies on mixed heights — exactly so
the drag of a clip computed the row; "to avoid losing space, make the morpher tracks three times shorter in height".

#### Scenario: A bijection of rows in an arbitrary order
- **WHEN** the rows are shuffled, a clip is dragged across other people's rows
- **THEN** `row_of`/`key_at_y` is a bijection, the drag sticks to the nearest row of ITS OWN kind, the file drop computes the row and the tick with the same geometry
- **TEST** t47, t50 (`src/apps/kt-app/src/timeline.rs`)

#### Scenario: Thin service rows
- **WHEN** the set of rows is mixed (clips + morph/camera), a thin row is clicked with the mouse, zoomed vertically
- **THEN** the height ratio is 3, the floor is 10 px, the prefix sums are correct, `row_at_y` is bijective, the clicks LAND in the thin row (the case "computed correctly, but there is nowhere to click" is caught only by the harness), the zoom anchor does not drift
- **TEST** t245, t246 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A track from the menu is placed under the clicked row
- **WHEN** a right click on the canvas, "add a video/audio/morph track"
- **THEN** the new track is placed RIGHT UNDER the clicked row (not at the end), the track names move on insertion/deletion/reordering, and the order and the insertion are one undo step
- **TEST** t122 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Gestures on the event's top strip: fades and level
The upper strip of an event (35 % of the row's height, at most 12 px) SHALL be a gesture zone: the fade handle at each edge, the level line (for video — opacity, for audio — gain from silence at the bottom to +6.02 dB, 0 dB — the middle). The corner fade is a transition with a zero external offset; the handle sticks to the corner within 3 px, a pushed-in fade disappears entirely. Below the strip everything is as before (the body, the trims, the transition windows). The handles SHALL be visible on the selected and on the hovered event; the grab zones of the handles are a third of the width, the middle is always free. A repeated gesture on a configured transition SHALL edit ONLY the offsets of the window. The preview of the material (waveform/filmstrip) during gestures SHALL shift only on a trim of the left edge.
Why: "in Vegas you can do a fade… by pulling the upper corner"; "fades for audio and video looking the same" (the v1 volume rail stood in the fade zone); a repeated overlap erased the chosen transition kind; "the sound's preview scrolls to the left, although the sound does not change".

#### Scenario: The corner fade and the level
- **WHEN** the upper corner of an event is dragged, the level line is dragged, the edge of a transition window without a neighbour is dragged
- **THEN** the fade appears inside the event (the body and `source_in` are untouched), a pushed-in one disappears; the level is written as `SetOpacity`/`SetGain`; a fade window without a neighbour is dragged as usual (test 157 holds)
- **TEST** t173, t176, t157 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Level is reachable on a narrow event
- **WHEN** an event 20 px wide
- **THEN** the fade handles each take a third of the width, the line is drawn from 6 px, the middle moves the event (U5.3 of R.72 took the level gesture off a narrow event, a later word of the owner than R.40) and the event menu has a number field for the same value
- **TEST** t278 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A repeated gesture does not erase the transition look
- **WHEN** the corner of a configured wipe fade is dragged further; with a Move drag, the pair is again overlapped with a configured look
- **THEN** the look, the parameter curves and the audio curve survive; only the window offsets change
- **TEST** t460 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Material preview moves only when the start is trimmed
- **WHEN** an event is moved deep into its neighbour; the left edge is trimmed
- **THEN** the waveform and the filmstrip stay in place when moving, and when the start is trimmed they shift by the edge delta (without `.max(0)`)
- **TEST** t169 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: An impossible action is an error; paired ways are identical; names say what and where
A gesture's stop (neighbour, occupied place) SHALL be shown as an error: the obstacle
is highlighted in red, a hint in error style overrides hover, and if the obstacle lies
outside the view — the side, the distance and a red arrow at the edge of the row. The obstacle
lives for exactly one frame. An action available both by gesture and by menu item SHALL have one
body and take the context into account the same way. The menu item name SHALL say WHAT and WHERE
will happen, and remain distinguishable in every language.
Why: "the hint is pale and faded… everywhere such situations are made as
errors"; "marker here with a selected region must produce a region marker";
"Remove crossfade… turns out to be the fadeout from the end that removes it". Two paths to
one action SHALL also share one catalog name, with the chord in the chord column, not in the
translated text: the Edit menu's "Split / cut region" promised a cut-out that neither it nor `S`
ever did (owner's decision 2026-10-26, change `split-menu-label`: rename, keep the action).

#### Scenario: Stop against a neighbour outside the view
- **WHEN** an event is moved onto an occupied place, the obstacle is not visible
- **THEN** the hint in error style names the side and the distance, a red arrow at the edge of the row; a visible obstacle is highlighted
- **TEST** t172 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: "Marker here" = gesture M
- **WHEN** a region is selected and the menu item "Marker here" is invoked (including a click on the region edge)
- **THEN** a range marker is placed over the region, as with gesture M; the item name changes with the context
- **TEST** t170 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Transition menu items are distinguishable in all languages
- **WHEN** the labels "remove fade / crossfade" and "fade in / fade out" are read in each catalog
- **THEN** the four actions (fade/crossfade × our start/our end) have different labels, and "at the start / at the end of the event" is present
- **TEST** t171 (`src/apps/kt-app/src/i18n_tests.rs`)

#### Scenario: Overlap transition is reachable by the same gestures
- **WHEN** right-click on the overlap zone of two events; double-click on the window of an overlapping transition
- **THEN** the menu offers "Transition from…" (the neighbour ladder is equal to the joint one), double-click opens the properties
- **TEST** t466 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The Edit menu's split is the event menu's split and the S key
- **WHEN** a region is drawn and the playhead stands inside an event with nothing selected; Edit → "Split at playhead" is clicked; the edit is undone and `S` is pressed instead; the label and chord of the Edit item and of the event menu's split item are read in each of the five catalogs
- **THEN** both paths split the same events at the same tick and leave the region's interior in place; the Edit item shows the event menu's label with `S` in the chord column; no catalog's split label contains a chord; the toolbar scissors button's hint is the split label followed by its key
- **PATH** a region over part of an event, the playhead inside the event → Edit menu → the item reads "Split at playhead" with S on the right → click → the event is cut in two at the playhead, the region still covers both halves → Ctrl+Z → the event is whole again → S → the same cut at the same place
- **TEST** t870 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Multiple selection, marquee, moving a batch, double clicks
The selection SHALL be a set: Ctrl+click adds/removes and does not move
the cursor, a plain click selects one and places the cursor. The frame starts ONLY from
empty space (Ctrl+drag always; a plain drag — in the "Selection
tool" button mode); Ctrl on an event still disables snapping. Moving a batch moves EVERYTHING selected, whichever piece is grabbed: the selected morph and
camera blocks go with the events by the same shift, each on its own row, in the same undo step; a
press on a selected event or block keeps the selection. A frame in progress is anchored in the
timeline's time and rows, not on the screen: a wheel scroll or zoom during it keeps its corner on
the moment it was pressed at. Moving a batch moves along
time and, by as many rows as the event under the pointer, across the tracks of that event's kind (the
selected events of the other kind and the link partners keep theirs; kkt-26.11.29 F1); mutual shifts do
not change, the stop is the first contact of any participant or the first or last track of the kind,
the commit is one batch from the ORIGINAL starts with the crossfade handles returned.
Operations that make no sense on a set require exactly one selected item and say so.
Double-click on an event — the FX window; a TRIPLE click on an event, Shift+double-click and the
menu item — the region from the event (one body: the span of the event's link group); double-click
on the ribbon of a range marker — the region along its bounds plus selection of its events.
A triple click SHALL leave nothing of its second click behind: the FX window that this gesture's
double click opened closes again, a reel that it expanded in place collapses again; on the level
line, whose double click resets the level, the third click does nothing more.
COPY (Ctrl+C and the menu item) SHALL take, in this order: (1) when the selection is exactly ONE
event (with its link partners, which travel with it anyway) — that event, whole, whether a region
exists or not; (2) otherwise, when a region exists — what lies in the region on all tracks,
cropped to it; (3) otherwise — the selected events with their link groups. The status line SHALL
name which of them was taken ("the selected event", "the region", "the selected events") and the
count; a region left in place by rule (1) is not cleared. The selection of morpher layers and
cameras does not take part in Copy (unchanged).
Why: "area selection is missing… ctrl… or as in Vegas — a toggle button";
the hint promised "double-click — FX" since R.18, but the gesture set a region.
ktprompts 26.10.18 (2026-10-27), the owner: "4. If I selected one event, copy-paste must take it,
not the region I selected. 5. A triple click on an event selects a region over its bounds." Before
this, the region always won: a loop region kept for listening made a click on one event and
Ctrl+C copy every event of every track inside the loop.

#### Scenario: Ctrl+click and frame
- **WHEN** Ctrl+click on events; Ctrl+drag from empty space; a plain drag from empty space without the button
- **THEN** the set grows and shrinks, the cursor stays; the frame catches ANY intersection and creates no region; without Ctrl a region is created as before
- **TEST** t202 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: "Selection tool" button
- **WHEN** the button is turned on by a click
- **THEN** a plain drag over empty space catches events with the frame; turning it off returns to the region
- **TEST** t203 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Three-step batch move
- **WHEN** two events are selected and one of them is dragged (press → 8 px → target)
- **THEN** both have moved by one shift, the unselected one stays in place, the durations are intact, the stop counts the block as a whole, undo returns it in one step
- **TEST** t204 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A selection moves everything it caught
- **WHEN** a frame catches an event, the morph block and the camera block over it; the event is dragged 30 px to the right; undo; the frame again, and the morph block is dragged 30 px to the right
- **THEN** the morph and camera blocks moved by the event's shift, each on its own row; one undo brings all three back; grabbed by the morph block, the event and the camera block go by its shift and the selection stays (kkt-26.12.07 J1: "the morpher is selected but when trying to move it - only the main events move" — the press on the event cleared the service blocks' selection before the move)
- **PATH** a frame over event 2 and the morph and camera blocks above it → all three are lit → drag event 2 to the right → the morph and camera blocks travel with it while the button is held and stay there on release → Ctrl+Z → all three are back → the frame again → drag the morph block to the right → event 2 and the camera block travel with it
- **TEST** t3763 (`src/apps/kt-app/src/layout_tests.rs`); live `selection_carry`

#### Scenario: A frame in progress keeps its corner in time under the wheel
- **WHEN** the frame is pressed at 0.6 s and dragged to 0.9 s; the wheel slides the view and Ctrl+wheel zooms it out while the button is held; release
- **THEN** the frame's corner stays at 0.6 s on the ruler and the frame remembered starts at 0.6 s, not at the tick now under the screen point of the press (kkt-26.12.07 J1: "the selection will stay relative to the screen position, but it should be recomputed by the timeline zoom")
- **PATH** the selection tool → press on an empty spot at 0.6 s → drag to 0.9 s → turn the wheel (the view slides) → Ctrl+wheel (the view zooms out) → the frame's corner stays at 0.6 s on the ruler → release → the frame remembered starts at 0.6 s
- **TEST** t3764 (`src/apps/kt-app/src/layout_tests.rs`); live `selection_carry`

#### Scenario: The frame becomes a named area
- **WHEN** after the frame, "save as area" is invoked
- **THEN** the area is created along the frame bounds in one history step, the name is made unique, the prefix on insertion is available from the same window
- **TEST** t248 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Operations over the whole selection
- **WHEN** Del, copy-paste, morpher targets on the set
- **THEN** they go over the whole selection in one history step; right-click on a member of the selection does not break the batch
- **TEST** t205 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Double clicks
- **WHEN** double-click on an event, Shift+double-click, double-click on the ribbon of a range marker (harness with a step of 0.02 s, a separate one for each gesture)
- **THEN** the FX window; a region from the event; a region from the marker with the events inside selected; with several overlapping, by flag/name
- **TEST** t206, t207 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: One selected event wins over the region
- **WHEN** a region covers three events on two tracks; one of them, which has an audio partner, is clicked; Ctrl+C; Ctrl+V at a free place
- **THEN** the clipboard holds that event and its partner, whole (not cropped to the region), and the paste puts exactly these two; the region is still in place with the loop state unchanged; the status line names "the selected event" and the count 2; on the code before the change the clipboard held all three events cropped to the region
- **PATH** drag on the ruler → the region over three events → click one event → it is highlighted, the region stays → Ctrl+C → the status line "Copied the selected event: 2" → move the playhead to empty time → Ctrl+V → the event and its audio appear there whole
- **TEST** t924 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Several selected events, nothing selected, no region
- **WHEN** a region exists and two events of different link groups are Ctrl+clicked; Ctrl+C; then Esc and the region is set again with nothing selected; Ctrl+C; then with no region two events are selected; Ctrl+C
- **THEN** the first copy is the region block (every crossing event, cropped) and the status line says "the region"; the second is the region block too; the third is the two events with their groups and the status line says "the selected events"
- **PATH** drag on the ruler → region → Ctrl+click two events → Ctrl+C → "Copied the region: N" → Esc → drag the region again → Ctrl+C → "Copied the region: N" → Esc twice → Ctrl+click two events → Ctrl+C → "Copied the selected events: 2"
- **TEST** t925 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Copy after a double-click on a range marker
- **WHEN** a range marker crosses three events and is double-clicked; Ctrl+C; separately a range marker that crosses exactly one event is double-clicked; Ctrl+C
- **THEN** with three events the region block is copied (cropped to the marker's range, the marker travels with it), as before the change; with one event the marker's range crops that one selected event, so its part under the marker and its partner's are copied (kkt-26.11.01b B10, change region-crops-copy) and the status line says "the selected event's part under the region"
- **PATH** double-click the ribbon of a range marker over three events → region over it, three events highlighted → Ctrl+C → "Copied the region: 3" → double-click a range marker inside one event → one event highlighted → Ctrl+C → "Copied the selected event's part under the region: 2"
- **TEST** t926 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A region that crops the one selected event copies its part
- **WHEN** a region covers the first part of an event with an audio partner and part of another event on the same track, and the event is clicked AFTER the region; Ctrl+C; Ctrl+V at a free place; then the event is clicked and the same region is set after it; Ctrl+C; then a region away from the selected event; Ctrl+C
- **THEN** the first clipboard holds the clicked event and its partner cropped to the region and nothing of the other event, the paste puts these two parts; a region set after the click copies itself with its events, cropped (kkt-26.11.29 F2: what was done last is copied); the region away from the event copies the region's own events, not the selected one
- **PATH** drag a region over an event's first part that also crosses the event before it → click the event → Ctrl+C → "Copied the selected event's part under the region: 2" → Ctrl+V elsewhere → only that part and its audio appear; click the event → drag a region over it and its neighbour → Ctrl+C → "Copied the region: 3"
- **TEST** t3105 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Ctrl+X cuts what Ctrl+C copies
- **WHEN** a region covers parts of two events; Ctrl+X; the playhead moves; Ctrl+V; then one event is selected with no region; Ctrl+X; Ctrl+Z
- **THEN** the clipboard holds the region's parts and the region's interior is empty on every track, the parts outside it stay in place, the paste puts the cut parts; the selected event goes whole and one undo brings it back
- **PATH** drag a region over parts of two events → Ctrl+X (or Edit › Cut) → the region's interior is empty, the status says what was copied → move the playhead → Ctrl+V → the cut parts stand there; click one event → Ctrl+X → it is gone → Ctrl+Z → it is back
- **TEST** t3751 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: Several selected events go to other tracks
- **WHEN** two video events on V1 and an audio event are selected and one video event is dragged a row down, then on below the last video track, then a row up
- **THEN** both video events stand on V2 shifted together in time and the audio event keeps its track; past the last video track they stay on V2; up again they stand on V1
- **PATH** Ctrl+click two video events and an audio event → drag one video event down a row → both video events move to V2 together, the audio stays on A1 → drag on further down → they stop at V2
- **TEST** t3750 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: An event with a fade is lengthened by its edge
- **WHEN** a video event with a corner fade-in is dragged by its left edge below the top strip, and an audio event with a corner fade-out by its right edge
- **THEN** both events grow by the drag and their fades stand at their new ends unchanged
- **PATH** an event with a fade-in → the pointer on its left edge below the top strip → drag left → the event is longer, the fade-in at its new start
- **TEST** t3748 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: A fade is pushed in to nothing at every zoom
- **WHEN** at 2000, 1000, 300, 90 and 30 ticks a pixel a corner fade's inner edge is dragged below the top strip to within a pixel of the event's corner, on a video fade-in and an audio fade-out
- **THEN** both fades are gone at every zoom
- **PATH** an event with a fade-in, any zoom → drag the fade's inner edge to the event's corner → release → the fade is gone
- **TEST** t3749 (`src/apps/kt-app/src/layout_tests.rs`); live `timeline_gestures` (`src/scripts/live/timeline_gestures.py`)

#### Scenario: Triple click on an event sets the region over it
- **WHEN** an event with an audio partner and no FX window open is triple-clicked on its body (harness step 0.02 s between clicks); separately with the FX window of another event already open
- **THEN** the region equals the span of the event and its partner, the event is selected, no FX window of this event is open after the third click; the already open FX window of the other event stays open; one triple click adds no history step
- **PATH** triple-click the body of an event → the FX window flashes open on the second click and is gone after the third → the region band over exactly the event and its audio → press L → the loop plays exactly the event
- **TEST** t927 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A click elsewhere does not turn a double click into a triple
- **WHEN** an event is clicked, and 0.06 s later another event is double-clicked (inside egui's triple window, twice the double-click window; the program widens that window by its busy frame, up to 2.6 s for a triple); then the same event is clicked a third time
- **THEN** the double click opens the second event's FX window and sets no region (a triple is three clicks of ONE gesture: the click before the third must itself be a double, `clicks::effective`); the third click of this gesture is the triple of t927 and sets the region over the event. Every double and triple click of the program is read through `clicks::double`/`clicks::triple` (found-defects 817)
- **PATH** click one event → double-click another event right away → its effects window opens, no region band → click it a third time → the window closes, the region band stands over the event
- **TEST** t3130 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Triple click on a reel and on the level line
- **WHEN** a reel instance is triple-clicked on its body; separately the level line of an audio event set to −6 dB is triple-clicked
- **THEN** on the reel the region covers the instance and the reel is NOT left expanded (the second click's expansion is undone); on the level line the gain is 0 dB (the double click's reset, one history step) and the region is unchanged
- **PATH** triple-click a reel instance → it expands on the second click and collapses back on the third → the region band over the instance → triple-click an audio event's level line → the line jumps to 0 dB, the region stays where it was
- **TEST** t928 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Three ways to a region over an event are one body and are promised
- **WHEN** for the same event the region is set by a triple click, by Shift+double-click and by the menu item "Region over this event"; the event's hover hint and the menu item's chord column are read
- **THEN** the three regions are equal; the hint of an event names the triple click next to "double click — FX" in all five catalogs; the menu item's chord column names the triple click; the hint does not promise a gesture the timeline does not perform (t83 family)
- **PATH** hover an event → the status line "… double click — FX, triple click — region …" → right-click it → "Region over this event   3×click" → click the item → the same region as the triple click gave
- **TEST** t929 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Model edits from the UI go through wrappers; autosave is background and guarded
Any model edit from the UI SHALL go through the application wrappers (`apply`,
`apply_batch`, `apply_batch_restoring`, `apply_coalesced`), which advance the model
revision; live paths send a command ONLY when the value has actually changed.
Periodic autosave SHALL run in the background (a snapshot in the UI, serialization and writing
in a separate thread), not during a gesture or playback; the asterisk is cleared
only if the revision has not changed since the snapshot. All project writes SHALL go through
a guarded write, which does not write if a newer version is already on disk. Editing the region and
the loop MUST NOT rebuild the engine (`set_project`): the loop reaches the player by a separate
command, while content edits are conveyed to the player.
Why: FX edits made after a snapshot looked saved and were lost; a synchronous
write every 30 s dropped the FPS to zero; a background snapshot overwrote a fresh Ctrl+S; on a
1961-event project every shift of the region emptied the ring and gave underruns.

#### Scenario: Autosave in the background and clearing the asterisk
- **WHEN** there are edits, the autosave interval passes; after the snapshot one more edit is made
- **THEN** the write does not run on the UI thread, frames do not stall; after the write the asterisk stays lit if the revision has moved ahead
- **TEST** t194 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A live gesture edit advances the revision
- **WHEN** a background write is in flight, the user edits the FX chain with a window gesture
- **THEN** the revision has grown, the asterisk stays, the edit is in place; a frame without mouse movement produces no command
- **TEST** t200 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The guarded write does not go backwards
- **WHEN** a write rev=3 arrives after the written rev=5; then rev=9
- **THEN** the first does not touch the file, the second is written; a background autosave does not overwrite a fresh Ctrl+S
- **TEST** t199 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The region does not rebuild the engine, the content must
- **WHEN** the boundary of a region is moved / Loop is pressed; content is edited
- **THEN** the number of renderer rebuilds does not grow from the region; a content edit rebuilds
- **TEST** t286 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Effect windows and input fields: one widget per meaning
A numeric parameter SHALL be drawn only by the shared widgets of the parameter row/grid,
with the range, step and unit from the model spec; the labels come from the catalog.
The chain strip SHALL be one per event and morpher (master checkbox, a checkbox and a cross
at the slot, reordering by mouse, copy-paste); for a morpher the strip is one and starts
with a pinned morph slot. The FX window SHALL drive the whole link group in one session and
one undo step; "Cancel" rolls back all chains. Editing a parameter while a live
curve exists SHALL be a curve command, not a base one, and the test SHALL assert the model
through characters typed into the field. The morpher source field SHALL accept a file
from the system, a bin card, a picker with search, and a dialog. Curves SHALL draw
ONE automation widget (graph ↔ table), the axis is the event's material, the value scale is
taken from the curve's keys, and editing time sorts only on release.
Input SHALL be drawn in the same rectangle and font as the value it replaces ("you can't just slap an inputfield there"); everything that takes focus gives it back
on close.
Focus of an input field SHALL be released by ONE rule for the whole program: a pointer press outside the
rectangle of the focused field (on the timeline, preview, toolbar, another window) returns
focus in the same frame, and hotkeys (Space, M, Del, Ctrl+Z…) act at once, with any
window open. A field MUST NOT take focus back by itself without a new click into it.
Why: Gain was −24…24 in one window and −48…24 in another; slowed drew a graph,
pan3d a table; "I type into the rate field, and it snaps back to the previous
value"; Ctrl+L after Enter killed all hotkeys. R.63: egui hands focus from a
`TextEdit` only on Esc/Tab/another focusable widget; a click on the timeline
(`Sense::click_and_drag`) does not touch it — "however I poke at the rest of the
interface, space does not lead to pause until I close the effect window".

#### Scenario: One chain strip, fields per the specs
- **WHEN** the event window and the morpher window are open
- **THEN** the master checkbox is in both (the widget is shared); the batch slot switch removes the effect from the targets without losing it; the field ranges match the spec
- **TEST** t217 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The morpher source field
- **WHEN** a file, a bin card is dropped into the field, or chosen with the picker
- **THEN** a file that was not there is added and substituted in one undo step; "Cancel" rolls the session back
- **TEST** t218 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: One window per link group
- **WHEN** FX is opened from the partner of the pair
- **THEN** a second window is not created; the window drives both chains in the collapsed forms; the rollback returns both; for the video instance of warp the reverb handles are hidden and the frame mode is shown; the reverb handles are visible exactly once
- **TEST** t219, t248c (`t248_video_warp_shows_only_what_matters`, `src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Automation in the FX window — one history step
- **WHEN** a curve is added, keys are added, slots are moved, Cancel is pressed
- **THEN** the curves move in parallel with the chain; each gesture is one undo step; Cancel returns both the chain and the curves
- **TEST** t193 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Automation widget: mapping and stable input
- **WHEN** a key on a forward, reversed and accelerated event is converted material ↔ timeline; in the table t=0.5 is typed after t=1.0
- **THEN** the conversion converges in both directions; the rows are not re-sorted until release
- **TEST** t221 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A key value typed into the field reaches the model
- **WHEN** in a live FX window "3.0" is typed into the parameter field with a live curve (the coordinate comes from the real layout, since DragValue has no accessibility node)
- **THEN** the curve in the model contains 3.0 (on the old code — 1.0); a character without a change of the command value produces no command
- **TEST** t281 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Transition window
- **WHEN** double-click on the transition window; choice of the look and the audio curve; "Cancel"; the transition dies
- **THEN** the look and the curve reach the model on the same parameter grid; the rollback returns the original look; each gesture is one history step; the window of the dead transition closes by itself
- **TEST** t227 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Camera window
- **WHEN** double-click on the camera block; edits; the camera is deleted
- **THEN** the window opens; the edits are one undo step; the window of the dead camera closes
- **TEST** t231b (`t231_camera_editor_opens_and_edits`, `src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Morpher window: targets, time, one strip with the morph slot
- **WHEN** the morpher is open in "below" / by-targets mode; "+M" is pressed in the toolbar
- **THEN** the mode and the explanation are visible; the "by time" checkbox is one history step; the frozen list is shown by name; "+M" creates a layer on top in one step, the strip is one, the morph slot is first and cannot be reordered, the effects of both kinds lie in it and are unpacked back by kind
- **TEST** t242, t244 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Insert prefix window
- **WHEN** Ctrl+V with a named item in the buffer; Esc; a second Ctrl+V; Enter
- **THEN** without a named item there is no window; Esc leaves no trace and releases focus; the second Ctrl+V opens the window again; confirmation is one history step with the frozen insertion position
- **TEST** t250 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Presets and paired widgets (capability `automation`)
- **WHEN** a chain/preset is inserted into the morpher; the preset name window; the frequency-response graph is dragged and turned with the wheel
- **THEN** the curves move with the chain (a silent branch is impossible by type); the name window follows the rules (it grows from input — probe the buttons after the redraw); the graph writes to the same place as the field; the wheel is consumed only at its own point
- **TEST** t343, t345, t346, t349, t350 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A click past the field releases focus, keys stay alive while a window is open
- **WHEN** in the FX window one clicks into the formula field and types; then clicks on the timeline (empty space), on the preview, on the toolbar; presses Space; the same with the name field in the track window and the search field of the picker; clicks again into the field and types
- **THEN** after a click past the field it has no focus, Space starts playback (on the previous code — no, while the window is open), text typed before the click is kept; the field accepts input again after a click into it; the test presses from the point of a person and asserts `is_playing()`
- **TEST** t750 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/formula.py`

### Requirement: Thumbnails, sidecar and the event preview compute the same map as render
Scrolling/zooming the timeline MUST NOT generate decode requests (invariant 8):
waveforms come from the peak pyramid, thumbnails from the media index; while there is no index, placeholders.
Everything that may fail in the worker SHALL publish a FAILURE (a negative
cache); the thumbnail sources are LRU. Thumbnail keys are quantized FROM ZERO OF THE FILE (a shared
cache bin ↔ timeline). The translation "event tick → source frame" SHALL be one
function for the filmstrip, the waveform and the picker thumbnails, taking warp AND reverse into account;
the warp map is cached by the pair (revision, number of clips). A generator SHALL get
a thumbnail both without a file and without a DB.
Why: a storm of FFmpeg opens of ~250/s at rest and 1.6k/s on mouse movement; a slowed and
reversed clip drew something other than what played.

#### Scenario: Peaks and thumbnails without a DB, and for media added after start
- **WHEN** the project is unnamed (no DB); media is added after the service has started
- **THEN** the pyramid is built, thumbnails arrive
- **TEST** t23 (`src/apps/kt-app/src/util.rs`)

#### Scenario: Negative caches and LRU of sources
- **WHEN** the duration/key failed to be obtained; ≥ 4 media
- **THEN** a repeated request is not queued, `invalidate_media` resets both caches; exactly the oldest source is evicted, the file is not reopened for every key
- **TEST** t69, t71, t62 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: One "tick → material" map knows about reverse
- **WHEN** an event is reversed without warp; an event at 0.5×; the warp slot is off
- **THEN** the first column of a reversed event is the last frame of the piece (the old formula gave 0); by the middle of the event a quarter of the material is consumed; a disabled slot removes the stretch; the filmstrip step is taken from the consumed span; the map cache is not rebuilt per frame
- **TEST** t549 (`src/apps/kt-app/src/thumbs.rs`), t249 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Generator thumbnail without a file
- **WHEN** a `gen:` source without a file, with a cache folder and without one
- **THEN** the service returns the look (video without audio), zero duration and a real thumbnail of the given colour
- **TEST** t476 (`src/apps/kt-app/src/thumbs.rs`)

### Requirement: Missing sources do not block; returning ones are swapped on the fly
An unavailable file SHALL get a stub (a frame with the file name, silence), the project
opens, the preview is complete, and every missing file is named in a notification. Rendering
SHALL warn before starting and count the stubs in the summary, rather than being cancelled.
A returned file SHALL be reopened in the background and swapped in at the player. Strict
opening remains strict where a stub is harmful (adding media, polling
permissions).
Why: "the absence of source files must not be a blocker"; of ten missing
files the user saw one, and the preview hung in "Loading".

#### Scenario: Opening with stubs
- **WHEN** a project with two missing files
- **THEN** both are named in the notifications, the set of stubs contains both, the preview is complete
- **TEST** t209 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Render with stubs
- **WHEN** rendering with unavailable sources
- **THEN** the settings window warns before starting, the export proceeds, the summary counts the stubs and the lost layers
- **TEST** t210 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Source returns
- **WHEN** the missing file is available again
- **THEN** the source is reopened in the background and replaces the stub at the player; the cache of the new source is filled (the project version is bumped)
- **TEST** t211 (`src/apps/kt-app/src/layout_tests.rs`), t211 (`src/libs/kt-engine/tests/player_dynamic.rs`)

### Requirement: Render file name by template
The export file name SHALL be `kt-<project>-<region>-<N>s.mp4`; the region segment
is substituted only if the bounds match a named range marker;
user text is sanitized.
Why: `kp-render-<unix-time>.mp4` distinguished files only by the number of epoch seconds
(the owner's wording — the template verbatim).

#### Scenario: Template matrix
- **WHEN** an unnamed project; a region without a marker; a region by a named marker
- **THEN** `untitled`; the region segment is omitted; the marker name is substituted, the length is the whole number of seconds of the actual range
- **TEST** t201 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: The GPU backend is honest; device loss is announced once
The video-FX engine SHALL be created from the eframe device on the first frame and
injected into the player; if it was not created there is no picture and the performance panel line
says "FX: no device". A device lost, or refusing a frame, in the middle of a session poisons the
engine, the warning is said exactly once for that loss, and the line says what happens: "FX: GPU
restarting: attempt N of 5" while the program restarts the device by itself; "FX: GPU lost: <reason>"
or "FX: GPU refused a frame: <reason>" when it has given up — the reason is the failure's source
(video-plan, "A loss is named by its source"), never the one word `DeviceLost`. The export builds its
own headless engine.
Why: the UI queue must not share time with a 4K export; a lost picture without a notice
would look like a broken project. The reason names the source since video-device-recovery: before it
the line and the notice said "(DeviceLost)" for a broken rule of our own as for a card that was reset.

#### Scenario: GPU loss
- **WHEN** the device is lost during a session
- **THEN** the notice is shown once for that loss, there is no picture from that executor, the program restarts the device by itself, and the backend status is honest at every step
- **PATH** a project plays → the device is lost: the picture goes, one notice says that the video device is being restarted, the Performance panel's line counts the attempt → a device stands: the picture is back where the playhead stands, the line is as it was → the device is lost and stays lost: after the fifth attempt the notice says once that the picture is off and the line says what happened, in words
- **TEST** t185 (`src/apps/kt-app/src/layout_tests.rs`), t4670 (`src/apps/kt-app/src/idle_tests.rs`)

### Requirement: The performance panel tells the person the truth
The underrun counters SHALL be labelled (render / callback); callback starvation
is also shown in milliseconds of silence; "FPS" means UI frames, video is discussed in
V-fps and "V-skipped cells". The SPEED SHALL be judged by the release build:
the dev profile is built with `opt-level = 1`, and the tempo measurement is `kt-cli probe --time`.
The performance panel SHALL be a section of the Diagnostics window, not a box of the left column:
the column belongs to the media bin, and the always-visible layer is the status line (vfps, cache,
underruns in ms). The Diagnostics window SHALL carry all three graphs — Quality (FPS, V-fps,
A-hit, V-hit), FFmpeg activity (Total, Open, Read, V-dec, A-dec) and Cache churn (evict, miss,
no-read) — next to every line the box had, the cache occupancy bar and the problem log; the
graphs SHALL share the window's height, so a larger window shows larger graphs. A graph SHALL
be redrawn from what was built for its last sample: a frame without a new sample rebuilds
nothing, and an open Diagnostics window SHALL NOT make an idle program repaint more often.
Why: the user read `Underruns X/Y` as L/R; in the debug build the audio render
of a dense edit ran at 112 % of real time against 10 % in release. The owner, kkt-26.11.01
item 14: "Perfomance should be moved into the diagnostics window, so there are three graphs there" — the box
squeezed the bin all the time, and diagnosing a slow spot meant looking in two places.

#### Scenario: Underrun labels and silence in ms
- **WHEN** the performance panel and the status line show starvation
- **THEN** both counters are labelled, the callback silence is expressed in milliseconds
- **TEST** t289 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Tempo is measured by the tool, not by eye
- **WHEN** one needs to answer "does the audio render keep up with real time"
- **THEN** `probe --time` prints the fraction of real time and `OVER BUDGET`, not a UI impression; without a video device the timed half skips with the child's words where the test's own process makes no engine either (the probe itself ran), and `KT_REQUIRE_GPU=1` requires it
- **TEST** t290 (`src/apps/kt-cli/tests/cli.rs`, capability `transport`)

#### Scenario: The left column is the bin's, the panel is in Diagnostics
- **WHEN** the editor is open with a project and the Diagnostics window is closed
- **THEN** no "Performance" title, graph or perf line is painted in the left column; the bin's
  rectangle reaches the bottom of the column; the gauge button of the toolbar and View →
  Diagnostics… both open the window
- **PATH** look at the left column → only the media bin, down to the bottom; click the gauge
  button in the toolbar → the Diagnostics window opens with its "Performance" section at the top;
  close it with the cross; View → Diagnostics… → the same window opens again
- **TEST** t1145 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: Nothing of the former box is lost
- **WHEN** the Diagnostics window is open
- **THEN** it paints the three graph titles (Quality, FFmpeg activity, Cache churn) and every
  line the box had — cache MB, underruns render/out, preview size, clips and media, latency and
  callback, V-shown and V-skip/back, the FX backend, the compose cost, the FFmpeg totals — and the
  "Save the playback journal" button; the "Economy UI" switch lives only in File › Preferences…, with its hint
- **PATH** open View → Diagnostics… → the window shows, top to bottom: the "Performance" rows in
  two columns, the GPU/FX/compose/FFmpeg lines and "Save the playback journal", the cache
  occupancy bar, the three graphs one under another, the problem log; File › Preferences… → hover "Economy UI"
  → the status line says what the switch does
- **TEST** t1146 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: The graphs grow with the window
- **WHEN** the Diagnostics window is dragged by its bottom-right corner to a larger size
- **THEN** each of the three graphs gets taller, all three and the log stay inside the window,
  and the window keeps the size it was given over the next frames (it does not grow by itself)
- **PATH** open Diagnostics → drag its bottom-right corner down and right → the three graphs
  stretch to the new height, the log stays at the bottom; leave the mouse → nothing moves
- **TEST** t1147 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: Diagnostics opens at its floors
- **WHEN** the Diagnostics window opens for the first time (egui knows no size of it) on a screen with the room
- **THEN** it opens tall enough for the instruments, the three graphs at their floor and the journal's six lines: the third graph ends above the journal's head row, and a corner drag gives each graph a quarter of the growth
- **PATH** click the gauge button → the window shows the Performance rows, the memory line, all three graphs whole and the journal under them, nothing under a fold; drag its corner down → each graph grows by a quarter of what the window grew
- **TEST** t2304 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: An open Diagnostics window does not heat an idle program
- **WHEN** the Diagnostics window is open and nothing plays or moves
- **THEN** the frame asks for its next repaint no sooner than the idle tick (≥ 100 ms) and the
  graphs rebuild nothing between frames; during playback they follow the samples
- **PATH** open Diagnostics and leave the mouse → the graphs stand still, the program is idle;
  press Space → the lines run; Space again → they stop
- **TEST** t1148 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: A graph is drawn from its last sample's build
- **WHEN** a rolling graph is drawn several times without a new sample, then gets one sample,
  then is drawn in a larger rectangle
- **THEN** the repeated draws reuse the built lines (no rebuild), the new sample rebuilds once,
  the larger rectangle rebuilds once; the auto-scale moves only on a sample, so ten draws of the
  same data paint the same scale
- **PATH** open Diagnostics and press Space → the lines step on every half-second sample and hold
  still between samples; the scale eases to a new peak over a few samples, as fast at the idle
  tick as at 60 fps
- **TEST** t1149 (`src/apps/kt-app/src/graphs.rs`)

#### Scenario: An open Diagnostics window stands still at rest
- **WHEN** Diagnostics stands open over a still program
- **THEN** it asks no frame of its own: the load watch asks one only when work its graphs count moved (not a UI frame's own counting), and once after, for the drop to zero; a sample that repeats the last adds no column, so the graphs stand still and are drawn once (found-defects 847, hover-rest-2: it asked a frame every 500 ms, 52 % of a core at rest; the decision: a live instrument moves only with what it shows)
- **PATH** the toolbar's gauge → Diagnostics opens with its three graphs → leave the mouse still → the graphs stand still and the processor stays idle → play a moment → they move → pause → they record the drop and stand still again
- **TEST** t4602 (`src/apps/kt-app/src/idle_tests.rs`), live scenario `idle` (Diagnostics' step)

### Requirement: Localization — five catalogues, not one label missed
The source language of literals SHALL be English; UI text SHALL live only in the
catalogs `i18n/{en,ru,es,zh-Hans,ar}.toml` and be taken via `tr`/`tf!` with
positional placeholders; there is no plural form ("noun: N").
Catalogs SHALL be complete, with no extra keys and no unused ones. Every
non-ASCII character of string literals and catalogs SHALL have a glyph in the six
loadable fonts; icons come from Phosphor (PUA) or as vectors; ideographs and
Arabic come from Noto subsets assembled by a script. The font order MUST NOT
change. Arabic is reordered WORD BY WORD (shaping atoms); the content of a
`TextEdit` — never. Every window SHALL have an explicit id. Strings in a background
thread MUST NOT be translated. The language on first launch comes from the OS locale; the choice
is stored outside the project. Layout is checked with the real fonts in all languages.
Cyrillic (U+0400…U+052F) SHALL appear only in `i18n/ru.toml`, in the endonym `Русский` of the
`[lang]` section of every catalog, and in test data declared as such; a non-Russian catalog and
a committed project fixture MUST NOT carry it.
Why: the user twice got a square placeholder stub; changing a window title
would reset its position; per-character reversal makes an Arabic phrase worse.
2026-10-27 (ktprompts 26.10.18 item 10): "in a composition's fx-chain there is a published
element with parameters, and in the English version it literally says «Лента»" — t131 already
kept Cyrillic out of string literals, so the word came from somewhere a literal guard does not
look: a name the program itself stored in the project.

#### Scenario: Glyphs of all non-ASCII characters
- **WHEN** the kt-app sources (recursively) and the `i18n/*.toml` catalogs are scanned, expanding `\u{…}`
- **THEN** every non-ASCII character has a glyph; test code is cut off at `#[cfg(test)]` with zero indentation
- **TEST** t100 (`src/apps/kt-app/src/font_tests.rs`)

#### Scenario: CJK and Arabic subsets are rebuilt from the catalogs
- **WHEN** a new ideograph or an Arabic ligature is added to a `i18n/*.toml` catalog
- **THEN** the Noto subsets are rebuilt by the script from the catalog contents (`python3 scripts/subset-fonts.py`), otherwise t100 turns red on the new glyph; the full font is not put into the binary
- **TEST** t100 (`src/apps/kt-app/src/font_tests.rs`) after `src/scripts/subset-fonts.py`

#### Scenario: Catalogs are complete and used
- **WHEN** the build generates tables from the catalogs
- **THEN** a missing/extra key, a mismatch of placeholders, PUA in a catalog, an ASCII comma in Arabic break the build; a key that nobody calls by its FULL path is red; the parser is strict
- **TEST** t125 (`src/apps/kt-app/src/i18n_tests.rs`)

#### Scenario: Arabic — the order of words, not of letters
- **WHEN** a phrase of two Arabic words is rendered; the search sections are read
- **THEN** the leftmost glyph of the word is the last logical letter, the second word is to the left of the first; the sections `[fxreg.kw]`/`[lang]` are not reordered
- **TEST** t126 (`src/apps/kt-app/src/i18n_tests.rs`), t126 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Language switch on the fly and locale detection
- **WHEN** three windows are open, the language is switched; first launch with `LC_ALL`/`LANG`
- **THEN** the window positions are kept (explicit id); `zh_TW`/`zh_HK` → simplified, `C`/`POSIX` → English; the user's choice overrides
- **TEST** t129 (`src/apps/kt-app/src/layout_tests.rs`), t130 (`src/apps/kt-app/src/i18n_tests.rs`)

#### Scenario: Literals in English
- **WHEN** `src/**/src/**/*.rs` of the whole workspace is walked
- **THEN** zero Cyrillic in string and character literals outside test code
- **TEST** t131 (`src/apps/kt-app/src/i18n_tests.rs`)

#### Scenario: Cyrillic only where it is the subject
- **WHEN** the catalogs `en`, `es`, `zh-Hans`, `ar` are scanned value by value, and the committed project and exchange fixtures (`src/fixtures/**` `.kt`/`.otio`/`.ktproj`, the live-scenario projects) are scanned as text; a Cyrillic word is temporarily put into `es.toml` and into a copy of a fixture
- **THEN** the only Cyrillic found in the four catalogs is the endonym `Русский` of `[lang]`; a fixture carries Cyrillic only if it is in the test's declared list of Cyrillic test data, each with a reason; both temporary additions are red with the file and the key or line
- **PATH** there is no gesture: the guard reads the catalogs and fixtures and names the file and the key or line of a Cyrillic word that does not belong there — it is verified by running the test, not by mouse
- **TEST** t933 (`src/apps/kt-app/src/i18n_tests.rs`)

### Requirement: Compositions in the interface (capability `compositions`)
Gestures over the reels SHALL obey the shared layout rules: what plays is decided
in one place; entry and exit are identical by look and cursor; Enter — a cascade inward,
Esc — a cascade outward; the selection lives in one reel; inside a reel, zero is not a wall
for gestures but is a wall for the cursor; the reel preview is ordered once per key and
does not depend on scrolling; the badges and author names are drawn verbatim.
The composition parameters of an INSTANCE SHALL be edited in the FX window of that instance — by the pinned
head of the chain strip (the same machinery as the generator: `HeadSlot`, `ChainSel::Head`),
where the author's handles with their widgets by type, the reset, and the same automation section live;
a separate instance parameters window MUST NOT exist; the menu item and the double-click on the instance
lead to this window with the head selected. The author's "Public parameters" window (inside the reel)
remains.
Why: the content contract is in capability `compositions`; only the layout and interactions
are fixed here. R.63: "composition parameters open in a separate window,
when they can be placed in the same fx-chain" — and the owner's ban on windows without an obvious
purpose.

#### Scenario: Entry, exit, cascades and minimap
- **WHEN** the reel is collapsed and expanded by hand; entered by four paths and exited with Esc; Enter pressed twice
- **THEN** the look and the cursor return identically (a scene with the SHIFTED instance), Esc exits last, the minimap and the ×N badge stay in place; inside the reel, the reel plays; entry brings the look to the cursor
- **TEST** t430b, t456, t457, t458, t552, t553, t597 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Expansion strip in place
- **WHEN** one expands in place, edits from the strip, clicks in another strip, presses Esc; expands inside a full entry; changes the context
- **THEN** the document and what plays do not change; the edit reaches the reel; the selection moves with a message; Esc collapses the strip to the exit; the strip opens inside an entry too and survives a context change
- **TEST** t570, t571, t572, t573, t634, t636 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Zero inside a reel
- **WHEN** an event inside a full entry is dragged to the left of zero; the view is scrolled to zero at the root and in the reel
- **THEN** the event goes past zero, the cursor never does; the view goes to zero only in the reel; there are no bare `.max(0)` over the time of a gesture
- **TEST** t637, t637b (`src/apps/kt-app/src/layout_tests.rs`), t637c (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Bin, project drop, insertion by click
- **WHEN** a `.otio` is dropped onto the window; inserted from the strip to the click point; a track is added under the ceiling
- **THEN** the program asks and does not lose work; insertion as a composition is one step; the pair lands at the click point; the new track is the top layer; the reel is a bin object with all its verbs
- **TEST** t576, t577, t578, t594, t596 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Reel preview is a service, not a drawing
- **WHEN** the reel is visible on the timeline, is scrolled and zoomed; the project is opened a second time; instances are overridden in different ways
- **THEN** a request is placed once per key, scrolling orders no work, the second opening has zero renders (the disk tier), the preview key is per instance
- **TEST** t599, t601, t640, t680 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Instance parameters window and badges
- **WHEN** the FX window of an instance is open (double-click, menu item "Composition parameters"); the handle name is set by the author; overrides zero/N; a number and a colour are edited, the reset is pressed; a curve is added via "Automation: add curve…"
- **THEN** the strip head is pinned first and shows the author's handles, each type with its own widget; the reset sends `ClearOverride`; the name is drawn verbatim (galleys, not the accessibility tree); the pin and the count appear only when non-zero; the curve is visible with the same automation widget, the keys are in the instance's material; there is no separate parameters window (`InstParamsWin` removed); the assertions of the earlier t683/t684/t685/t691 are performed on the strip head
- **TEST** t754 (`src/apps/kt-app/src/layout_tests.rs`), t683, t684, t685, t691 (`src/apps/kt-app/src/layout_tests.rs`, moved to the strip head by the owner's decision R.63), t693 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Any layout edit is accompanied by a harness test that asserts the consequence
A change of layout or interactive behaviour SHALL be accompanied by a test in
`layout_tests.rs` (egui_kittest, real frames without a window and GPU, real
fonts). The test SHALL assert WHAT THE PERSON SEES AND DOES (the rectangle
grew, the click landed, the window command went out), not "the field was set"; probe FROM THE POINT
WHERE THE PERSON ACTS; check the click, not the hover; a drag — in three steps;
a double click — with a small step and its own harness; the release — as an explicit event;
the test MUST turn red on the old code. The harness is not proof: the item
is closed by a live scenario and by the build of what the user launches.
Why: three layout breaks in a row were caught by nothing; the metres limit was green
in the test, while the user launched a stale `target/debug/kt-app` that had not been rebuilt.

#### Scenario: Click, not hover
- **WHEN** the test of the "Close" button at the top edge
- **THEN** the press and the release are checked with their consequence (the window command), not the appearance of a hint
- **TEST** t76 (`src/apps/kt-app/src/layout_tests.rs`), t101 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Three-step drag and double click with its own harness
- **WHEN** the harness drags an event and double-clicks
- **THEN** press → 8 px → target (otherwise the capture offset is counted at the target); the double click with `with_step_dt(0.02)` and a new harness for each gesture
- **TEST** t204, t207 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The "no dead ends" mechanism (capability `ui-reach`)
- **WHEN** any UI is edited
- **THEN** there are no orphaned commands, each entity has a full set of verbs, a click reaches its target without `dnd_drag_source`, a long name is truncated
- **TEST** t252, t253, t254, t255 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Shapes, derived graph and formula in the automation widget
The shape of a segment SHALL be edited from the same automation widget as the keys: by right-clicking
the SECTION between two keys (neighbouring sections are not touched), with the shape's parameters
shown next to it; the same actions are available for a selection of several sections. The target of a right
click (a section or a key) SHALL be fixed AT THE MOMENT of pressing and held while the menu is open: the movement
of the pointer towards the menu items MUST NOT close it and MUST NOT change the target; the section under the menu
SHALL be highlighted on the graph, and the menu header SHALL name its bounds (the times of both
keys of the material and the fractions of the event) — the person sees BETWEEN WHAT they are setting the shape.
The graph SHALL draw the VALUE of the curve — a line built by the same evaluator that the render uses, with a
step no coarser than one pixel per frame — and not the segments between keys: a zigzag is seen as a zigzag,
a step as a step, the segment formula as its own line; there is no second drawing formula.
A section with a shape that has a parameter SHALL have a HANDLE under the mouse at the middle of the section:
a vertical drag edits the main parameter of the shape (the tension for third order and ease,
the amplitude for the zigzag), a horizontal drag with Shift — the number of periods; the handle is drawn at
the section under the pointer and at the selected one, the number is shown next to it for the duration of the drag, and the history
step is one per gesture.
The "curve as a parameter" block (the choice of shape for all segments and its parameters, the formula layer, the link,
delete the curve) SHALL be ONE per effect slot, generator and reel instance, and SHALL
refer to the curve that the person SEES as selected: the block header names it by its name
and colour, and the choice of curve is made by a click on its name, on its line or on its field; a block
without a named curve MUST NOT exist.
A curve with a DERIVED source (a link or a formula) SHALL be drawn distinguishably from
a keyed one and MUST NOT be edited with the mouse: it has no keys, and dragging a point would silently
create a third truth about the value; at the same time its VALUES SHALL be drawn — resolved by the same code
as the render (`resolve_derived`), and not from an empty list of
keys; the `t` of the preview SHALL be counted from the start of the material, as in the render. A curve with a
FORMULA LAYER SHALL be drawn with two lines: `k` (the keys with shapes, edited with the mouse) and
the layer's result (dashed, not editable) — the person sees both what they set and what
sounds. A derived curve SHALL show what drives it — the source address or the text of the
formula — and have one action "unlink" that turns it into ordinary keys at the current
values. A link SHALL be assigned by the "Driven by…" DOOR in the same block: the choice of event (by
default its own) and the properties from the passport of its carriers (slots, geometry, generator), with the
same recalculation text next to it; an unresolvable address is named as an error, not silence.
The formula field SHALL hold the TYPED text between frames (the text lives in the widget state,
not re-read from the model every frame): an unfinished input is not erased, a parse error is shown with its position and
name and is not applied to the model; the text is applied to the model on confirmation (Enter, loss of focus) — and MUST NOT be applied on the
first legal prefix (typing `t*2` does not turn the curve into "t" after the first letter, the keys
are not zeroed before confirmation). The formula reference SHALL be IN THE BLOCK (a collapsible
group: the variables `t`/`k`/`src`/`s`/`a`/`b` with their purpose, functions with their arity, operators)
and in the status line (the field hint names the variables; the error "no such name" lists the
closest by prefix); Tab in the field SHALL complete the name by prefix in place, without a list
over the interface. The shape default and the command "apply to all" are reachable from the same place
as the other actions on the curve. The width of the numeric fields, the formula field and the shape choice
SHALL be fixed by the galley of the longest value and MUST NOT depend on the window width. All new controls SHALL have a
hint in the status line.
Why: the owner asked for "the final graph is also drawn, but not edited with the mouse";
an editable derived graph would be exactly the "mute dead end" for which the project
paid seven rounds. R.63: "I write it, and it either erases the formula or nothing
happens" — the field re-read the model every frame, applied on the first legal letter
and zeroed the keys, while the graph drew empty `keys`; "the context menu simply disappears,
I can't reach it in time" — the target was computed from `hover_pos()` every frame. R.67: "visually
the user cannot see at all what kind of curve is there, and there is not even a way to
control it with the mouse instead of typing digits" — the graph drew straight lines between the keys, and t698 checked
the model, not the drawing; "only one field changes, although I set zigzags in two fields" —
"the shape of all segments" silently affected the active curve; "view curves — I don't
understand at all how to assign them" — there was no door; "no reference, no hints at all";
"the fields grow in width again with the window". Popups over the interface are forbidden (`ui-reach`, rejected),
therefore the reference is a group in the block, and completion is Tab in place.

#### Scenario: The shape is edited per section, neighbours intact
- **WHEN** a right click on a section selects a shape, then its parameter is edited, then the shape is applied to all sections of the curve
- **THEN** only the selected section changes and only its parameters; the graph is redrawn by the same value function that the render uses; "to all" is one undo step
- **TEST** t698 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A derived curve is visible but not edited with the mouse
- **WHEN** the handle's source is a link; a drag and a double-click are made on its line; then "unlink" is pressed
- **THEN** the line is drawn distinguishably and labelled with its source; neither the drag nor the double-click changed the model; "unlink" gave ordinary keys at the current values in one step
- **TEST** t706 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The formula field explains the error and does not spoil the model
- **WHEN** text with an unclosed bracket is typed into the formula field, then with an unknown name, then a correct one
- **THEN** the first two show an error with its position in the line and do not touch the model; the correct one is applied; the field has a hint in the status line
- **TEST** t709 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The formula is typed in full, the keys stay alive until confirmation, the curve is drawn
- **WHEN** on a curve with three keys, `sin(t)*0.5` is typed into the formula field character by character with pauses of several frames, then Enter; then `t*` is typed and focus is moved away; then the text is erased
- **THEN** after each character the field shows what was typed (in the previous code `sin(` disappeared on the next frame); until Enter the curve's keys are intact and the model is untouched (in the previous code `t` was applied on the first letter and zeroed the keys); after Enter the source is the formula, and the graph draws a line with a non-zero number of points, equal to `resolve_derived` at the same ticks; the unfinished `t*` is not applied when focus leaves, and the error is named; empty text returns the keys by "unlinking", not silently
- **TEST** t749 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/formula.py`

#### Scenario: The section menu stays under the pointer and says what the shape is between
- **WHEN** right click on a section between keys at 1.0 s and 2.0 s; the pointer is moved 40 px to the menu and the shape is clicked; right click on a key and the same movement towards the "Delete" item
- **THEN** the menu did not close from the movement (in the previous code it disappeared on the very first frame outside the section); the header names 1.000 and 2.000 s and the fractions of the event; the section is highlighted (a backing is drawn between the x of the keys); the shape lay on this section; the key menu likewise stays and deletes exactly that key
- **TEST** t751 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/formula.py`

#### Scenario: The graph draws the shape as it sounds
- **WHEN** a curve has a zigzag section (4 periods, amplitude 0.2), a step section and a formula section `a + (b-a)*s*s`; the graph is drawn at two zoom levels
- **THEN** the drawn line at 16 equally spaced x between the keys of each section matches `curve_value` at the same ticks to within a pixel (in the previous code — a straight line between the keys: a deviation at the zigzag peak of ≥ 10 px); the zigzag has no fewer than 8 extrema; the number of points of the line is no less than the width of the section in pixels / 2
- **PATH** open the FX window of an event with an effect → add a parameter curve → place three keys by clicking on the graph → right click on a section → "Zigzag" → between the keys a trembling line is visible on the graph, not a straight one
- **TEST** t784b (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/curves.py`

#### Scenario: The shape parameter handle under the mouse
- **WHEN** on a zigzag section the pointer goes to the middle of the section, the handle is dragged up by 20 px; on a third-order section — down; on a zigzag section with Shift — to the right
- **THEN** the zigzag amplitude has grown, the tension has decreased, the number of periods has grown — each as one history step; during the drag the number is shown next to the handle; the graph is redrawn with the new value; a straight line and a step have no handle
- **PATH** hover over the middle of the zigzag → a small square appears → drag it up → the zigzag is taller, the amplitude number is next to it → release → Ctrl+Z restores it
- **TEST** t785b (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/curves.py`

#### Scenario: The curve block refers to the visible curve and is one for all carriers
- **WHEN** a slot has two curves; the person clicks on the name/line/field of the second, chooses "shape of all segments — zigzag" and edits the amplitude; the same is done in a generator and in the head of a reel instance
- **THEN** the zigzag went onto the SECOND curve, the first is untouched (in the previous code the shape went onto the invisibly active first); the block header names the second curve by its colour; the reel instance has the same block (the same fields and the same labels, one code) — "shape of all segments", the layer, the link and deletion are available there too
- **PATH** FX window → two curves → click on the name of the second → the block under the graph is labelled with its name and colour → choose "Zigzag" → the second line trembles, the first stays as it was
- **TEST** t785, t791 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/curves.py`

#### Scenario: The formula layer over the keys, in the graph and in the field
- **WHEN** on a curve with keys and a zigzag, `k * 0.5 + 0.1` is typed into the layer field and Enter is pressed; then the field is cleared and Enter pressed
- **THEN** the graph shows two lines: `k` (solid, the keys with diamonds) and the result (dashed); the keys and the zigzag are intact; after clearing, there is no dashed line, `k` is as before; the edits go into the session of the FX window (one history step per gesture, as for the whole window); when the field is closed, focus is released (Space again sets pause)
- **PATH** curve block → "Layer" field → type `k*0.5+0.1` → Enter → a dashed line half as low appears above the keys → erase → Enter → the dashed line disappears
- **TEST** t787e (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/curves.py`

#### Scenario: The link door assigns the source
- **WHEN** in the curve block "Driven by…" is pressed, one's own event and a property of the neighbouring slot are chosen; then another event and its property; then the link is removed with "unlink"
- **THEN** the curve has a link source with the address of the chosen property, the curve name shows the address, the line is dashed; for the other event the address carries its number; an impossible address (across the reel boundary) is named as an error in the status line; "unlink" returns the keys; the item is reachable from the FX window, the generator and the reel instance
- **PATH** curve block → "Driven by…" → list "this event / others" → choose a property → the curve name becomes "amount <- fx.0.radius", the line is dashed → "Unlink" → the keys are back
- **TEST** t788 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `src/scripts/live/curves.py`

#### Scenario: Formula reference in the block and in the line, completion by Tab
- **WHEN** the "Reference" group in the curve block is opened; `cl` is typed into the formula field and Tab is pressed; `foo(t)` is typed and Enter; the cursor stays in the field
- **THEN** the group lists all variables and all functions of the evaluator with their arity (the list equals the evaluator's registry, not a copy); Tab completed to `clamp(` without a popup list; the error names `foo` and the closest names; the status-line hint for the field names `t`, `k`, `src`; no layer above `Order::Middle` appeared
- **PATH** curve block → "Reference" → one sees `t — seconds of material`, `k — keys…`, `clamp(x, lo, hi)`… → type `cl` in the field, Tab → it becomes `clamp(` → type `foo(t)`, Enter → below, the error "no name foo; there is floor"
- **TEST** t789 (`src/apps/kt-app/src/layout_tests.rs`), t789b (`src/apps/kt-app/src/reach_tests.rs`), live scenario `src/scripts/live/curves.py`

#### Scenario: Field width does not depend on the window width
- **WHEN** the FX window with a curve block is opened at screen widths of 900 and 1800 px; the rectangles of the numeric fields, the formula field, the layer field and the shape choice are measured
- **THEN** the width of each field is the same at both widths (in the previous code the shape choice and the formula field grew beyond the window); the width of a numeric field equals the galley of the longest passport value plus the field
- **PATH** open the FX window → stretch the main window twice → the fields in the curve block stayed the same width
- **TEST** t790 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Project settings window — one body with quick access
Project settings SHALL be edited in the "Project settings" window: the raster by two fields with
validation (even, 16…8192), the frame rate — a list of divisors of 90 000 in 1…120 plus a field with
the check `90000 % fps == 0` (an unexpressible value is refused with a reason in the error style, not
silence), the audio rate, the default conform rule, the pitch engine, the segment shape.
The combo in the preview panel SHALL remain a quick access to the same commands (one body,
rule 17). The window SHALL open from the project menu and from the address in the status line,
release focus on closing, and open again. Applying the window SHALL set the flag
of explicit project settings.
Why: "at least there is no project settings window as in serious programs" (the owner,
R.62); five resolution presets express neither 1440×1080 nor a vertical project.

#### Scenario: Validated fields and reopening
- **WHEN** the window is opened twice in a row; 1441×1080, 29.97 fps, 1440×1080, 50 fps are entered
- **THEN** the odd width and 29.97 are rejected in the error style with a reason; 1440×1080/50 are applied by one command; the preview combo shows the same; focus is released; the flag of explicit settings is set
- **TEST** t720b (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Source setup — the first clip sets the project, a mismatch is reported
Placing a video on the timeline of the root, where there are NO events and the project settings are not explicit, SHALL
adopt the project raster equal to the source's view (with the pixel aspect ratio, aligned to even) and the fps of the source, if it divides 90 000; otherwise the fps is not touched and the status line
says why. Inside a reel the rule does not apply. Explicit settings MUST NOT be changed
by placement (rule 20). Placing a source whose view differs from the container raster
by more than 1 % SHALL report in the status line (one hint in one place) that the source was conformed by the project rule and where this can be changed ("Event geometry / Project settings"); badges and questions MUST NOT exist (rule 4).
Why: Premiere asks "change sequence settings to match the clip", Kdenlive — "adjust project settings to match the clip"; silence is the worst part of today's defect
(rule 16).

#### Scenario: An empty project takes the settings of the first clip
- **WHEN** 1440×1080/25 is dropped into an empty project with implicit settings; then, after the settings window was applied, 640×480/30 is dropped; then 29.97 is dropped into the empty project
- **THEN** the first case — the project becomes 1440×1080/25 in one undo step together with the placement; the second — the settings are untouched; the third — the raster is adopted, the fps is as before, the hint names the reason
- **TEST** t721 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A mismatch is reported with its address
- **WHEN** 4:3 is dropped into a 16:9 project; then 16:9
- **THEN** in the first case the hint names the rule and the address "where to change it"; in the second there is no hint; the event is placed in both cases
- **TEST** t722 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Leading node in the chain strip and thumbnails in source proportions
The effect strip of a video event SHALL show the leading node "Geometry" first on creation,
with the leading flag; the cross at the leading node SHALL give an error with a reason, rather than go dark;
the catalog SHALL contain "Geometry" as an addable node; the conform rule SHALL be
localized in all five catalogs. The labels of the fields of the leading node SHALL carry the same publishing door
as the labels of any slot (address `ParamOwner::Geometry`): inside a reel, a right
click on the label of the zoom, position, crop, rotation or anchor of the leading "Geometry" publishes
a handle, as for the second "Geometry" node in the chain. Filmstrip thumbnails SHALL be ordered as
the source view in the thumbnail frame and drawn with the colour margins of the row; scrolling and zooming still
do not generate decode requests.
The form of the leading node in the FX window SHALL be a "Transform" section after the industry model:
collapsible groups (frame / position / crop), X/Y pairs on one line, a unit on each
number (× for zoom, ° for rotation, % for crop and anchor), a slider for zoom and rotation next to the
number, a frame diagram showing the crop and the anchor, and one action "reset geometry".
The value shown by the field and the value given by the on-screen gesture SHALL be ONE number
(rule 17).
Why: the combo `Fit/Fill/Stretch` showed `Debug` names and did nothing; the filmstrip
of a vertical clip was squashed — the first place where the user could see the defect.
R.63: "for what reason can the parameters of the first geometry not be published, while the
second one can?" — the leading node's address is the event field `geometry`, and there was no owner
variant for it; the door was closed deliberately (`(!lead_sel).then(...)`). R.64: "plain boring
input fields, even Vegas does it better" — and the owner's direct clarification "item 2", that is
the "Transform" section with groups, sliders and a diagram, not a bare grid of numbers.

#### Scenario: The leading node in the editor
- **WHEN** the editor of the chain of a new video event is open; the cross at the leading node is pressed; the node is dragged after Blur; a second "Geometry" is added
- **THEN** the leading node is first and marked; the cross is an error with a reason; reordering and the second node are one history step each; the rule's labels come from the catalog, the glyphs are in the font
- **TEST** t716b (`src/apps/kt-app/src/layout_tests.rs`), `i18n_tests.rs`, `font_tests.rs`

#### Scenario: Changing the rule on pause rebuilds the preview
- **WHEN** the project is paused, and in the settings window the rule is changed from "fit" to "fill"
- **THEN** the preview is rebuilt without any cursor movement: a pixel of the field becomes a pixel of the source; the project version is part of the preview key
- **TEST** t722b (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/conform.py`

#### Scenario: Thumbnails of a vertical clip
- **WHEN** a vertical clip is on a track with a filmstrip; the timeline is scrolled and zoomed
- **THEN** the thumbnail is in the proportions of the source with margins on the sides (centred in the cell); the sidecar table `thumb_meta` carries the thumbnail size of the media (old squashed ones are not read); there are no decode orders on scroll/zoom
- **TEST** t719 (`src/apps/kt-app/src/thumbs.rs`, `src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The leading geometry is published by the same door
- **WHEN** inside a reel a right click on the "Zoom" label of the leading node and on the "Zoom" label of the second "Geometry" node; outside the reel — the same
- **THEN** in both cases inside the reel there is a publish item (in the previous code the leading one had none); the handle lands in the reel with the address `Geometry`; outside the reel there is no item; the instance field shows and edits the zoom of the leading geometry, the instance preview changes
- **TEST** t752b (`src/apps/kt-app/src/reach_tests.rs`), t752c (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The "Transform" form instead of a bare grid of numbers
- **WHEN** the leading "Geometry" node of a video event is open; the groups are collapsed; zoom and rotation are edited with a slider and a number; "reset geometry" is pressed
- **THEN** position and anchor are set as X/Y pairs on one line, each number has its own unit, the frame diagram shows the crop and the anchor, the collapsed state of a group is a state of the window (not of the project), the slider and the number edit ONE value, the reset returns the node to its default in one history step
- **TEST** t759 (`src/apps/kt-app/src/layout_tests.rs`), t759b (`src/apps/kt-app/src/i18n_tests.rs`)

### Requirement: Track on screen — badges, properties window, chain, lock as a refusal
The track header SHALL carry a row of badges M / S / lock / FX under the name (service rows —
only the lock); the width of the header strip SHALL be fixed by the galley of the row and not change
with state (rule 3), the grab zone of a badge is at least 14 px (rule 1); the badge works
repeatedly and during playback. The same verbs SHALL be in the right-click menu and on the
hotkeys ALT+M / ALT+S — one body (rule 17); bare M and S remain with the marker and the cut
(the owner's bindings), and the target of the key is the track of the SELECTED event; without a
selection — the row under the pointer. The "Track properties" window SHALL edit the name, level,
blend mode, switches AND THE CHAIN in one session, each gesture one undo step, release focus and
close with the Esc cascade. The track chain SHALL be drawn by the same strip widget as that of the
event and the morpher; a track has no automation widget, and envelopes that arrived
with an inserted chain SHALL be rejected with a reason and the address where to put them. A gesture over an
event of a locked track SHALL be shown as an error with the track highlighted, not silently.
The name and the height of the track SHALL go through undo.

DUCKING in the track window SHALL be shown by TWO COMPRESSORS — with the same parameter widget
as any compressor, without its own form of separate fields: on the left the compressor of THIS track
(the background) with the selected key, on the right — the real compressor of the KEY track, drawn muted and editable
right from here; if there is no compressor on the key — it is created by one
action and one history step. The choice of key SHALL be a list of the audio tracks of the same reel with
their names; the target track is absent from the list, tracks that would give a cycle are absent too,
and the reason is named (rule 16). Ducking MUST NOT have its own window, nor a separate set
of four numbers. The edits of both compressors SHALL go in the same window session and the same
undo step as the other track properties, and the device parameters SHALL live in the project (in the
track chain), not in the user storage.
Why: "Dead ends: you can create it, you can't control it" — seven rounds; rule 13 forbids a strip
the full height of the track for the sake of three buttons, so the badges stand under the name in the place already taken.
R.63 (the owner): "meaningless copy-pastes of the same code pile up everywhere, when one can even
visually show the user that ducking works in the program, for example through
two compressors"; "this is trivially more conveniently done through fx-audio on the whole track".

#### Scenario: The badges are hit, do not jump, work repeatedly
- **WHEN** from the person's point M, S, lock, FX on a clip track and the lock on a morph row are pressed, twice in a row, including the edge of a badge at the window edge; the states change
- **THEN** each press reaches the model (the window edge does not steal clicks), the width of the header strip does not change, a repeated press clears the state, a service row has no M/S/FX, ALT+M and ALT+S do the same and do not take the marker and the cut
- **TEST** t742 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The track properties window
- **WHEN** the window is opened twice; the name, level, mode, switches are edited; "Cancel"
- **THEN** each edit is its own undo step (kkt-26.11.29 F6), "Cancel" rolls back everything, focus is released, the limits come from the passport
- **TEST** t743 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The track chain in its window
- **WHEN** the track window is open; a chain WITH ENVELOPES is inserted into the strip
- **THEN** the strip is the same as that of the event, the effect goes into the model in one step, the curves are dropped with a named reason and an address, not silently; the labels from the catalogs, the glyphs in the font
- **TEST** t744 (`src/apps/kt-app/src/layout_tests.rs`), `i18n_tests.rs`, `font_tests.rs`

#### Scenario: A lock refuses a gesture
- **WHEN** an event on a locked track is dragged, trimmed, cut, deleted; its mute is edited
- **THEN** each gesture is an error with the track highlighted and the reason; the model is untouched; the mute is applied
- **TEST** t745 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Ducking — two compressors, not its own form
- **WHEN** in the window of the background audio track the key is selected — the speech track; the speech has no compressor yet; then the threshold on the background and the threshold on the speech are edited; then the window is closed with "Cancel"
- **THEN** two compressors are shown with the same widget (the second is muted); the speech compressor is created in one history step; both edits are one window session, a step each (kkt-26.11.29 F6); "Cancel" rolls back both; there is no ducking window of its own, no separate ducking fields, the parameters live in the project
- **TEST** t775 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The key list does not offer the impossible
- **WHEN** the key choice is opened on a track which already serves as the key of another track; and on a track where the key points to a deleted track
- **THEN** the list contains neither the track itself nor those that would give a cycle, and the reason is named in the status line; a dead key is shown as "no key" and cleared by one action
- **TEST** t776 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Transform frame over the preview picture — gestures, damping, one arithmetic with render
The preview SHALL show the transform frame of the leading "Geometry" node of the SELECTED
video event while the display of controls is on: the outline of the frame, eight zoom handles, a
rotation handle, the anchor point and four crop handles. A gesture over the frame SHALL edit the `EventGeometry`
of the same event: the body — the position, the corner and side handles — the zoom, the rotation handle — the angle,
the anchor point — the anchor, the crop handles — the crop. All gestures SHALL run at the tempo of the gesture (the picture
is rebuilt on each movement) and be recorded in the history as ONE step per gesture.

The frame geometry on screen SHALL be computed by THE SAME placement function that builds the geo-program
of the render, and the inverse conversion "shift on the canvas → parameter value" SHALL be its pair:
no second placement arithmetic is introduced into the program. The number that the gesture gives and the number
in the field of the FX window SHALL coincide.

A SMALL FRAME has no right to eat the move: when a side of the frame on screen is smaller than three
grab zones, the eight zoom handles SHALL be drawn and caught OUTSIDE the edges of the frame, and
its body SHALL remain under the move. The rotation handle and the anchor point stay in their
places. The rule SHALL act on the size ON SCREEN, not on fractions of the canvas: the same
geometry at different fractions of the preview gives a different frame.

Dragging the ANCHOR MUST NOT move the picture: the position is compensated by the same history step,
and this holds at any rotation of the layer. The anchor SHALL be grabbed by ITS OWN point without a modifier
(a narrow zone, so as not to take the move of the picture — it sits at the centre of the frame), and a modifier
SHALL only widen its zone to the common one: a gesture available ONLY with Alt never reaches the
program at all — the window manager intercepts Alt+drag. The other handles SHALL be
large enough to hit at the first try (the grab zone is at least 14 px even with a frame of a few pixels)
and MUST NOT overlap: when the frame is smaller than the sum of the grab zones, the priority goes to the handle nearest the pointer.

A parameter with a LIVE CURVE SHALL be edited by a gesture with a KEY at the cursor — by the same rule as
the FX window field — and not by a constant; the frame SHALL show the EFFECTIVE geometry (the base under the
curves) in that case, that is, exactly what the render draws.

The controls SHALL fade during playback and return on pause; the display of controls SHALL
be ON by default (the "Transform" mode), and the toggle — on the preview itself
(a button in the corner of the frame) and in its menu; the state of the toggle is a property of the workplace,
lives in the user storage and comes back at the next launch: switched off — remembered,
reinstalled the program — on again. The frame diagram in the "Transform" form SHALL FIT the frame
into its own rectangle at any zoom and position (the scale of the diagram is chosen by the span of the frame
and the canvas; the canvas is drawn inside the same diagram): at 2× zoom a frame twice
the size of the canvas is visible, not an empty rectangle. Without a gesture the controls MUST NOT raise the cost
of a frame: no allocations in the draw path, no repaint when idle (invariant 12). An event without a leading
node (audio, a foreign placeholder) gets no frame, and the impossibility is named by a status-line
string, not by silence.
Why: R.63 item 6 of the owner — "AT MINIMUM we must have editing right in the preview that is
convenient"; the industry hides the controls during play (FCP — always, AE — automatically), and the compensation
of the anchor on a rotated layer is a defect of After Effects confirmed by quotations, which we have no reason
to repeat (`docs/features/ui/viewer/on-screen-controls.md`). R.67: "instead of
control in the preview we have only meagre control inside the fx widget" — the frame was
off by default, was not remembered, and was switched on only from the right click on the preview,
so for the person it did not exist (checklist rule 4: a useful thing is on by default); "if you scale even by 2x — you simply have nothing in the preview" — the diagram was clipped by its own rectangle.

#### Scenario: Move, zoom and rotation edit the same numbers as the fields
- **WHEN** a video event is selected; the frame is dragged by the body, by a corner handle and by the rotation handle
- **THEN** the event's `pos_x`/`pos_y`, `zoom` and `rot` change; the values in the fields of the FX window match the on-screen gesture to the last digit; one history step per gesture; the intermediate frames go to the player; rotation with Shift steps by 15°
- **TEST** t760, t760b (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The anchor moves, the picture stays — and on a rotated layer too
- **WHEN** the anchor is dragged on a layer without rotation and on a layer rotated by 30°
- **THEN** the anchor values change, while the placement of the picture on the canvas stays the same in both cases (a comparison of the placement rectangle before and after); the position compensation is part of the same history step
- **TEST** t761 (`src/libs/kt-fx/tests/placement.rs`), t761b (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Crop with its own handles, the margins are transparent
- **WHEN** the four crop handles are dragged
- **THEN** `crop_l`/`crop_t`/`crop_r`/`crop_b` change; the frame follows the cropped view by the conform rule; the cut-off part is transparent (not black)
- **TEST** t762 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A small frame gives its handles outward, the body stays its own
- **WHEN** the frame is smaller than three grab zones on a side (the "as is" rule with a small source or a stub): the pointer is moved over each zoom handle and to the centre of the frame
- **THEN** the handles are caught OUTSIDE the edges of the frame and drawn there too; the centre of the frame gives a MOVE, not a handle; on an ordinary frame the handles stay on the edges, as before
- **TEST** t781 (`src/apps/kt-app/src/layout_tests.rs`), t782 (`src/libs/kt-fx/tests/placement.rs`)

#### Scenario: Hitting a handle and priority with a small frame
- **WHEN** the pointer is moved over each of the handles, including on a frame whose size is smaller than the sum of the grab zones; separately — onto the anchor point and onto a point a few pixels away from it
- **THEN** the grab zone of each handle is at least 14 px, the hit is unambiguous (the nearest to the pointer), the frame body does not intercept a handle gesture; the anchor is grabbed at its own point, aside from it — already the body; with a modifier — the zone is common
- **TEST** t763 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A gesture over an animated parameter sets a key
- **WHEN** the event's `pos_x` has a live curve, and `pos_y` does not; the frame is dragged by the body
- **THEN** the constant `pos_x` is intact, a key appeared in the curve at the cursor with the new value; `pos_y` edits the base, no curve is created for it; the history step is one; before the gesture the frame showed the value of the CURVE under the cursor
- **TEST** t762b (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Controls fade during playback and do not heat the idle state
- **WHEN** playback is started; then pause; then idle without pointer movement
- **THEN** during playback there are no controls, on pause they are back; in idle there are no additional repaints and no allocations in the draw path
- **TEST** t764 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The frame is there at once, switching off is remembered, the diagram fits
- **WHEN** the program is launched without storage; a video event under the cursor is selected; then the display is switched off with the button on the preview and the program is restarted; separately — on the event a 2× zoom and a position beyond the edge of the frame are set, the "Transform" form is opened
- **THEN** on the first launch the frame is drawn without any action (in the previous code — never, until the right-click item was found); after switching off and restarting there is no frame, and the button shows "off"; deleting the storage returns the default "on"; the form's diagram draws both the frame and the frame's whole content inside its own rectangle (all four corners of the frame inside; in the previous code — none)
- **PATH** open the project → click a video event → the frame with handles is immediately on the picture → the button in the corner of the preview switches it off → close and open the program → no frame, the button shows "off" → switch on → it is there
- **TEST** t794 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/geomctl.py`

#### Scenario: Live scenario of a gesture over the picture
- **WHEN** in the real kt-app an event is selected, the frame is dragged by the body, by a corner, by the rotation and by the anchor
- **THEN** the preview pixel changes on move, scale and rotation and does NOT change on the anchor move; the file after saving carries the new geometry values
- **TEST** `src/scripts/live/geomctl.py` (live scenario, `./scripts/live-check.sh`)

### Requirement: The preview share is similar to the project frame
The preview fraction SHALL give a size similar to the project frame: the aspect ratio of the preview differs
from the aspect ratio of the project by no more than half a pixel on the short side. The conform rule on the preview and in the export SHALL give
one and the same frame in fractions of the canvas.
Why: rounding both axes to even independently gave 1920×1080 → 240×134 at 1/8 and 120×66
at 1/16 (1.791 and 1.818 against 1.778), so "fit" computed a different frame on the preview than
in the export, and the on-screen control would show something other than what goes into the file.

#### Scenario: All fractions are similar to the project frame
- **WHEN** the preview fraction is 1/1, 1/2, 1/4, 1/8 and 1/16 with a project frame of 1920×1080 and of 1080×1920
- **THEN** the aspect ratio of each fraction matches the project's within half a pixel; the "fit" frame in fractions of the canvas is the same at all fractions
- **TEST** t765 (`src/apps/kt-app/src/app.rs`, `src/libs/kt-fx/tests/conform.rs`)

### Requirement: Head of the chain strip of a reel instance — a short label, not an accent
The head of the chain strip of a reel instance SHALL be labelled with a pin and the NAME OF THE REEL,
truncated by the same rule as the slot name (the full name is in the status-line hint), and
drawn in the colour of an ordinary slot, not the accent; the selected head SHALL take the same
width as the unselected one. The chain strip with a head SHALL leave the slots no less
room than without it, minus one slot width.
Why: R.67, the owner: "why should the user block fx-chain with a long label
"Composition parameters"? It is also blue… if you select it, you get a long blue
rectangle" — rules 7 (the text fits) and 13 (do not waste space) of the checklist.

#### Scenario: The head is short and not blue
- **WHEN** a reel instance with a 40-character name is opened in the FX window; the head is selected
- **THEN** the width of the head is no more than the width of the slot with the longest name (truncated with an ellipsis), the colour of the label equals the colour of the slot label, the width of the selected head equals the unselected one; the status-line hint carries the full name
- **PATH** FX window of the instance → at the start of the strip "📌 Reel…" the width of a slot → click on it → the highlight of the same width → the full name at the bottom of the line
- **TEST** t793 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/forms.py`

### Requirement: A chord with Alt or Ctrl does not also fire its bare letter
A hotkey that is a bare letter (split `S`, marker `M`, region `I`/`O`, loop `L`,
navigation `A`/`D`) SHALL act only when neither Alt nor Ctrl is held. A chord that adds
Alt or Ctrl to that letter (`Alt+S` solo, `Alt+M` mute, `Ctrl+S` save, `Ctrl+L` go to
timecode) SHALL perform only its own action. Shift is not covered by this rule: `Shift+A`/`Shift+D`
are the same jump with the region edge dragged along.
Why: the split condition excluded only Ctrl, so `Alt+S` toggled solo AND split the event
under the playhead in the same frame. The t742 check of `Alt+S` asserted only the solo, so
the split went unnoticed. Found while building the full shortcuts reference (2026-10-26).

#### Scenario: Alt+S only solos
- **WHEN** an event is selected and the playhead is inside it; `Alt+S` is pressed; then `Alt+M`
- **THEN** the event's track is soloed, then muted; the number of events and the selected event's range are unchanged; a bare `S` afterwards still splits it
- **PATH** a clip is selected, the playhead stands inside it → Alt+S → the S badge in the track header lights up, the clip stays whole (no cut line at the playhead) → Alt+M → the M badge lights up, the clip is still whole → S → the clip is cut in two at the playhead
- **TEST** t868 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A chord read on a stalled frame stays a chord
- **WHEN** one frame reads Ctrl down, S down and Ctrl up together, so the frame's own modifiers no longer hold Ctrl, with the playhead inside the selected event
- **THEN** the project is saved and the event is not split: a chord is what was held when its key went down
- **PATH** the playhead inside a selected event → the interface stalls for a moment → Ctrl+S pressed and released meanwhile → the picture comes back → the status line says the project was saved, the event is whole
- **TEST** t1672 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A fixed dark theme and one decision about the window frame

The interface SHALL be drawn with our dark visuals whatever theme the system reports: the theme
preference is Dark, and our visuals are those of the dark style. A light system theme (wine
reports one; some Linux desktops do) MUST NOT bring egui's default light style into any part of
the interface.

The window frame SHALL be one decision, asked by everything that depends on it (the window
builder, the window buttons, the resize edges, the no-resize zone of the menus):
- borderless — our own title row with the logo, the menus and the window buttons — by default,
  on Linux and on real Windows;
- the system frame when the program runs under wine, or when `KT_DECORATIONS=1`;
- borderless when `KT_DECORATIONS=0`, also under wine.

With the system frame our window buttons are not drawn and the resize edges are the system's;
the logo and the menus stay in our row below the system bar.

A test build SHALL take the program's frame — borderless, with our row — whatever wine's window
manager does with a borderless window: the harness has no window manager, and its tests press
our buttons and drag our edges, as the program has them on Linux and on real Windows. Wine
decides for the program only; `KT_DECORATIONS` still wins in a test of the system frame (found-defects 948).

Why: `set_visuals` changes only the current theme's style, so a light system theme switched
egui to its default light style and painted the standard parts white over our dark panels
(the owner, under wine, 2026-10-26). wine lets the window manager decorate every window, a
borderless one too; the frame covered the top 22 px of our window — the menus and the window
buttons — and cut the status bar. The owner's priority: real Windows stays borderless with no
Windows title bar; under wine it must simply work.

#### Scenario: A light system theme does not reach the interface
- **WHEN** the harness reports a light system theme to the program for several frames, and then a dark one
- **THEN** the context's theme stays Dark throughout, the panel and window fills are ours (`theme::PANEL`, `theme::WINDOW`) and the inactive widget fill is our dark one — the same values as with no system theme reported
- **PATH** there is no gesture: the system switches to a light theme while the program is open → the preview's settings strip, the buttons and the windows stay dark, nothing turns white
- **TEST** t862 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The frame decision per environment
- **WHEN** the decision is computed for: no variable, not under wine; no variable, under wine; `KT_DECORATIONS=1`, not under wine; `KT_DECORATIONS=0`, under wine
- **THEN** it is borderless, system frame, system frame, borderless; with the system frame the window buttons are not drawn (the harness finds no window-button rectangle), with borderless they are
- **PATH** there is no gesture: the program starts under wine → a system title bar, below it our row with the logo and the menus, no window buttons of ours; started with `KT_DECORATIONS=0` → our row with the window buttons at the top, no system bar
- **TEST** t863 (`src/apps/kt-app/src/window_frame.rs`, the harness part in `layout_tests.rs`)

#### Scenario: A test build takes the program's frame
- **WHEN** the interface's tests run in a test build under wine
- **THEN** wine does not decide: the harness's app is borderless, with our title row, the window buttons and the resize edges, as on Linux and on real Windows. Under wine the job's harness had the system frame and found no Close button, no resize cursor and no drag strip: nine tests red (found-defects 948). The program under wine is the owner's decision still: the system frame
- **PATH** there is no gesture: the Windows job runs the test build under wine → its app has our row with the window buttons, as the same tests find them on Linux
- **TEST** t4614 (`src/apps/kt-app/src/window_frame.rs`; the second half reads the harness's own app and was red under wine only — on Linux the build was always borderless), and the nine of stage 28's Windows job: t1709, t76 (two), t83, t85, t86, t129, t101, t3937

#### Scenario: Under wine and on real Windows
- **WHEN** the Windows build runs under wine (default settings, a window manager) and on real Windows 10/11
- **THEN** under wine: a system title bar, below it our row with the logo and File/Edit/View, the status bar whole; on real Windows: no Windows title bar, our row at the top with the window buttons, resize from the edges and maximize work
- **PATH** wine: start `kinetren.exe` → the system title bar, below it the logo and File / Edit / View, the menus open on a click → no white strips anywhere; real Windows: start `kinetren.exe` → our row at the top with minimise/maximise/close on the right, no Windows bar → drag the right edge → the window resizes → double-click the row → maximised without covering the taskbar
- **TEST** the wine part — a scripted run in the build container (`src/scripts/wine-shot.sh`, screenshot checked by the agent and kept in `target/wine-out`); the real Windows part — a manual check recorded in `tasks.md`

### Requirement: The bottom toolbar row never cuts off a button
When the bottom toolbar row of the timeline does not fit the window's width, the button groups that
do not fit SHALL move, as whole groups and from the row's end, into a "more" (⋯) menu button that
stays at the row's right end; every moved button SHALL work from that menu exactly as from the row
(the same body, the same hint). When the row fits, there SHALL be no "more" button. The transport
group and the timecode SHALL never move. The row's height does not change.
Why: found by the `tour-lessons-fixes` executor while walking the lessons (kkt-26.11.01): the row
needs about 1460 points, and in a narrower window its tail — Render, Search, Diagnostics, Save — was
clipped with no way to reach it; item 12 of the same round is "nothing looks through a needle's eye".

#### Scenario: Render stays reachable in a narrow window
- **WHEN** the main window is 1100 points wide, then 1700
- **THEN** at 1100 the row ends with a "more" button inside the window, every button of the row is
  either inside the window or in that menu, and clicking Render in the menu opens the render window;
  at 1700 there is no "more" button and Render is in the row
- **PATH** make the program window 1100 wide → the toolbar under the timeline ends with "⋯" at the
  right edge, nothing is cut → click "⋯" → a menu row with Undo/Redo, Render, Search, Diagnostics,
  Save → click Render → the render window opens; widen the window to 1700 → "⋯" is gone, Render sits
  in the row
- **TEST** t1132 (`src/apps/kt-app/src/window_fill_tests.rs`)

### Requirement: Masks are drawn and edited on the preview picture with the frame's gestures
While a mask owner is being edited, the preview SHALL show its masks over the picture through the
same placement the render uses (a picture or slot mask follows the event's Geometry node; a track
mask is in the canvas) and SHALL hide the R.64 frame (one set of handles at a time). Tools: Rectangle
and Ellipse draw by a drag (Shift — square/circle, Alt — from the centre); Pen adds a corner vertex by
a click and a smooth vertex by a click-drag, closes on a click on the first vertex or Enter, Esc drops
an unfinished path, Backspace removes its last vertex. Editing: a drag of a vertex, a tangent, a scale
or rotation handle, the body, or the feather handle on the dashed outer contour; Alt+click on a
vertex toggles corner/smooth; a double-click on a segment inserts a vertex; Delete removes the
selected vertex (a path keeps three — the refusal is shown as an error). Grab zones are the frame's;
the nearest handle wins; every drag is recomputed from the press and is ONE history step; a row with
a live curve gets a key at the cursor only by the gesture. During playback the contours follow the
animation and the handles are hidden. A click on the picture outside every handle and contour still
plays and pauses.
Why: R.64 — "editing right in the preview, convenient"; F-MSK-001's admission that a contour needs a
third kind of editor, introduced once and shared by every owner.

#### Scenario: A rectangle drawn from the preview menu is one step
- **WHEN** a video event is selected under the playhead; the preview's right-click menu → Mask → Rectangle; a drag over the picture; then undo
- **THEN** the event has one rectangle mask covering the dragged box (in source coordinates through the placement), the picture outside it shows the lower layer; the frame's handles are hidden and the mask's are shown; undo removes the mask in one step
- **PATH** right click on the picture → Mask → Rectangle → the cursor is a cross → drag a box over the face → the box stays, outside it the track below shows through, eight handles sit on the box → Ctrl+Z → the mask is gone
- **TEST** t1276 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The pen draws a Bézier path
- **WHEN** the Pen tool is armed; three clicks and one click-drag place four vertices; a click on the first vertex closes; separately — an unfinished path is dropped by Esc
- **THEN** a path mask with four vertices, the dragged one smooth with mirrored tangents, the others corners; after Esc nothing was created and a second Esc leaves mask editing (the frame returns)
- **PATH** Masks → Pen → click, click, click-and-pull → a curved segment appears under the cursor → click the first point → the path closes and cuts the picture → Pen again, two clicks, Esc → the dots disappear → Esc → the transform frame is back
- **TEST** t1277 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: Dragging a point of an animated path keys the whole path
- **WHEN** a path is keyed by its stopwatch at one tick; the playhead moves; a vertex is dragged; separately — a mask without curves is merely drawn for many frames
- **THEN** every shape row has a key at the new tick and only the dragged vertex moved; drawing without a gesture writes nothing; the drag is one history step
- **PATH** in the mask row click the stopwatch → move the playhead → drag a point → the path bends; the graph below shows keys at both ticks on every point
- **TEST** t1278 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The preview click and the playback around masks
- **WHEN** a mask is being edited; a click on the picture far from every handle and contour; then playback starts
- **THEN** the click plays and pauses as before; during playback the contour is drawn at the animated position and no handle is hit-tested
- **PATH** with a mask selected click an empty corner of the picture → playback starts → the mask's line moves with the animation, its points are gone → click again → it stops, the points are back
- **TEST** t1282 (`src/apps/kt-app/src/mask_tests.rs`)

### Requirement: A menu label never carries its key; a chord is shown only where it holds
A menu item's translated label SHALL NOT contain its key or gesture. The key SHALL be drawn in the
chord column (`widgets::menu_item`), and a gesture there as a translated chord text (like
"Enter, 2×click"). An item SHALL show a chord only where pressing it in that context does exactly
what the item does. Paste from a context menu pastes at the click, so it shows no `Ctrl+V`. Delete
morpher shows `Del` only when that morpher is the whole selection.
Why: `i18n/README.md` rule 3; five `[tl.menu]` labels carried "(Ctrl+C)", "(Ctrl+V)", "(Del)" and
"(Shift+double click)" in the text, and two of those promises were false where they stood (owner,
2026-10-26: do it, and put the gesture in the chord column).

#### Scenario: No menu label carries a key, and the chords shown are true
- **WHEN** every `[tl.menu]` and `[menu.*]` value (except the `*_accel` chord texts) is read in each of the five languages; the event menu and the empty-space menu with a region are opened by a right click; the morpher Delete chord is asked for with that morpher alone in the selection and with a second morpher selected
- **THEN** no label contains `Ctrl+`, `Del`, `Supr`, `Shift+` or a key in parentheses; Copy shows `Ctrl+C`, Region over this event shows the translated triple-click chord ("3×click" in English; it was "Shift+2×click" until `selection-copy-target` made the triple click the simplest way), Delete clips in the region shows `Del`, both Paste items show no chord; Delete morpher shows `Del` only when it is alone in the selection
- **PATH** right-click a clip → the menu: "Copy" with Ctrl+C on the right, "Paste" with nothing on the right, "Region over this event" with 3×click on the right → Esc → draw a region, right-click empty track space → "Delete clips in the region" with Del on the right
- **TEST** t871 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: The video compose cost is a number, in the panel and in the probe
The performance panel SHALL show the compose time of the last shown video frame and its
average over the last second, in milliseconds, next to the existing FX backend line ("FX:
GPU (<adapter>)", "FX: GPU lost: <reason>" or "FX: no device"). `kt-cli probe <project> <from> <to> --time`
SHALL print, after the audio section, a video section: the frames composed, compose ms p50 /
p95 / max, the backend, and the passes and sub-samples per frame. The section is computed on
a warm cache, without the UI, through the same plan executor as the preview. The SPEED is
judged on a release build, as for audio.
Why: ktprompts v26.10.18 item 8. "fps drops" could not be split between the grid, the
morpher's strength slot or the GPU readback, because there was no number for
the video compose. `probe --time` measured only the audio render (R.43, item 301).

#### Scenario: The probe and the panel name the cost and the backend
- **WHEN** `kt-cli probe` is run with `--time` over a project with a morpher event grid 12×30 on a 4 s event; and the same project is played in the harness with the performance panel open
- **THEN** the probe prints the video section with the frame count of the range, p50/p95/max in ms, the backend, and per-frame passes and sub-samples equal to the counters of t946; the panel shows "Compose" with a millisecond value that changes while playing, next to the FX backend line, and stops repainting when playback stops
- **PATH** open the project with the morpher grid → open the Performance panel → it shows "Compose — ms" under "Preview 960×540" and the line "FX: GPU (<adapter>)" (or the line that names why there is no device) → press Play → the compose value updates while the grid grows from 1×1 to 12×30 → press Stop → the last values stay and the panel no longer repaints
- **TEST** t947 (`src/apps/kt-cli/tests/cli.rs`, `src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A window does not grow by itself
The width and height of a window SHALL change only by the person's resize gesture or by content
that became larger in its own right (a slot added, a group expanded, a longer name). Repeated
frames with the same content — pointer motion, hover, playback, idle repaints — MUST NOT change the
size of any window by more than one physical pixel in total, at any display scale, including
fractional ones and the program's own zoom (1.1, 1.2, 1.25, 1.3, 1.5). A width once reached by such growth is not a "size the person
chose" and SHALL NOT be remembered as one.
Why: kkt item 2 (2026-10-27), the owner: "on my other system the morpher window endlessly tries
to grow in width; other windows don't do this. Move the mouse anywhere in the main window or the
morpher window — it widens fast; don't move it — slowly." Growth that follows the frame count
is a ratchet: every frame may only add, never take back (egui 0.36 `Resize` keeps the maximum of
the requested and the last content size). The R.67 lesson "one scroll per window" removed the
window-level scroll from the FX and transition windows, but the morpher, camera, notices and
diagnostics windows kept it, because nothing held the rule for all windows. Found 2026-10-28: the
window-level scroll under the program's style grows the morpher window one physical pixel per frame
at zoom 1.1 (the owner's first Ctrl+=), 1.3, 1.35, 1.85 — and a frameless button grows two points
while hovered, which a content-sized window keeps for good.

#### Scenario: Every window keeps its size over frames at fractional scales
- **WHEN** each window of the registry that the harness can open (the morpher, transition and camera windows in their own scenes) is opened at display scale 1.0, 1.1, 1.2, 1.25 and 1.5, and 300 frames are run with the pointer moving over the main window and over the window itself
- **THEN** the window's outer rectangle at frame 300 differs from the one at frame 3 by at most one physical pixel in width and height; a window that fails is named with its scale and both widths
- **PATH** open the morpher window from the morph block's double-click → move the mouse over the timeline and over the window for five seconds → the window's right edge stays where it was
- **TEST** t918 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The owner's morpher scene does not widen
- **WHEN** a morpher layer in batch mode with a chain of twelve slots, two area references and an open curve graph is opened at the program's zoom 1.1, 1.2, 1.25, 1.3 and 1.5 (the program's own style applied); 600 frames are run with the pointer moving over the main window, then the same over the morpher window, then the same with no pointer motion and a frame every step
- **THEN** the width at the end equals the width at frame 3 within one physical pixel in all three runs; the window-level scroll is absent (one body scroll); the test fails on the code before the change in the same scene that the first investigation stage recorded as growing
- **PATH** put a morpher layer on a morph track → double-click it → the morpher window → add effects until the strip wraps → open a curve → move the mouse around the main window → the morpher window's width does not change
- **TEST** t923 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/winshell.py` (the real program, Ctrl+= once and twice — zoom 1.1 and 1.2, the owner's case)

### Requirement: An editing window refuses a kind of effect or an event only for a technical reason it names
The morpher window's effect picker SHALL offer every effect kind of the registry, video and audio
together, as its preset list already does; a picked audio effect SHALL land in the patch's audio chain
and act on the audio targets. An event carrying slowed reverb (a time warp, with or without a speed
curve, a shaped curve or a formula) SHALL be copied, pasted, cut to the clipboard and split at the cursor
by the same gestures and with the same result as any event: no refusal, the chain and the curves travel,
every piece's material is the integral of its speed. Where a window does refuse something, it SHALL say
the technical reason in the status line, and that reason SHALL hold in the current engine.
Why: ktprompts v26.10.18 items 1 and 3 — "the morpher does not let me put audio effects on", "slowed does
not let me copy-paste the event and cut it — childish excuses". The morpher's single strip (R.35 S2) passed
"video" to the picker by oversight; the "cannot cut a warped clip" answer outlived its reason (R.39).

#### Scenario: The morpher picker offers audio effects
- **WHEN** the harness app has a morpher over an audio and a video track; its window is opened; "+ effect…" is clicked; "pitch" is typed in the search; Pitch shift is picked; the window is closed and the project rendered
- **THEN** the picker lists the audio kinds (Reverb, Pitch shift, EQ, Compressor, …) next to the video kinds; Pitch shift appears in the morpher's single strip after the morph slot; the model holds it in the patch's audio chain; the audio target sounds shifted inside the block and unchanged outside it
- **PATH** right-click the morph track → "Add morpher" → the purple block appears → double-click it → the morpher window opens with one chain strip starting with the purple morph slot → click "+ effect…" → the gallery lists video effects and, under their own heading, audio effects → type "pitch" → Pitch shift remains → click it → the strip shows "Pitch shift" after the morph slot → close the window → press Space → inside the block the sound is higher
- **TEST** t912 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: A slowed event is copied, pasted, cut and split like any event
- **WHEN** the harness app has an audio event with slowed reverb at 0.8× and a speed curve 0.5→1.5 (linked to its video event); the event is selected and Ctrl+C, then the cursor moved and Ctrl+V; S is pressed with the cursor in the middle of the original; one half is selected, copied (Ctrl+C), deleted (Delete) and pasted elsewhere (Ctrl+V) — the program has no Ctrl+X; a region over half the event is copied and pasted
- **THEN** no gesture is refused and no error note appears (the split was refused before this change: the right half's speed keys moved with the anchor to a negative tick, and validation rejected the whole batch — `BadFxAuto`); the pasted copy has the same chain, bypass and curves, and sounds byte-for-byte like the original over its length; the split pieces' entry points are the integral of the speed and their joint has no material gap; the link partner is split and pasted with it; the region copy holds the piece by the same integral
- **PATH** click the slowed event → it is outlined → Ctrl+C → the status line says "1 event copied" → click the ruler further right → Ctrl+V → a copy with the same "Slowed reverb" badge appears at the cursor with its video partner → click the middle of the original on the ruler → press S → the event and its partner split into two → click the right half → Ctrl+C → Delete → it disappears → click the ruler elsewhere → Ctrl+V → it reappears there, the filmstrip continuing where the left half ended
- **TEST** t917 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: A name the program chose follows the interface language
A reel that the program named by itself — the default reel name of the collapse
gesture, with or without the number `unique_name` adds — SHALL be SHOWN in the current
interface language wherever a reel name is shown (the head of an instance's chain strip, the path
crumbs, the media bin card, the reel's settings window title, search hits, the rename dialog's
prefill). A name is "chosen by the program" when it equals the default reel name of ANY of the
five catalogs, optionally followed by a space and a number; any other name is the person's text
and is shown exactly as stored. The stored name in the project file SHALL NOT change by being
shown; renaming stores what the person typed. Lookups by name (search, the rename uniqueness check)
SHALL compare both the stored and the shown form.
Why: ktprompts 26.10.18 item 10. The default name is written into the file silently at collapse
(`tr(msg.nest_default_name)`, no question asked), so a reel created in the Russian interface
carried «Лента» into every other language — a word the person never typed. Existing files are
covered too, because the rule reads the name, not a flag.

#### Scenario: A default reel name is shown in the current language
- **WHEN** a selection is collapsed twice in the Russian interface (names «Лента», «Лента 2»), a third reel is renamed «Интро», the project is saved and reopened in English; then switched to Chinese
- **THEN** in English the reels are shown as "Reel", "Reel 2" and «Интро»; in Chinese as the zh-Hans default name, its "2", and «Интро»; the project file still holds «Лента», «Лента 2», «Интро» byte for byte; renaming "Reel 2" to "Outro" stores "Outro"
- **PATH** in the Russian interface select two events → Collapse into a reel → the bin card «Лента» → View → Language → English → the bin card reads "Reel", the instance on the timeline reads "Reel" → right-click it → Rename the reel… → the field shows "Reel" → type "Outro" → Enter → the card reads "Outro" in every language
- **TEST** t932 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Every place that shows a reel name uses the shown form
- **WHEN** a reel stored as «Лента» has an instance with one published parameter; in English the instance's FX window is opened, the reel is entered (crumbs), its settings window is opened, the bin is shown and Ctrl+F searches "Reel"
- **THEN** the head of the instance's chain strip reads "📌 Reel" (the owner's case), the crumbs, the settings window title, the bin card and the search hit all read "Reel"; the search finds the reel by "Reel" and by «Лента»
- **PATH** double-click the reel instance → the FX window → the head of the strip "📌 Reel", the published parameter below it → Enter the reel → crumbs "Root › Reel" → Ctrl+F, type "Reel" → the reel is found
- **TEST** t934 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Event gesture zones follow the event's size on screen
On an event the trims SHALL be tested before the level line, so a press in the outer columns of an
event (its bottom corners included) always starts a length drag. The level line's grab SHALL scale with
the row's height on screen. On a row too low or an event too narrow for three separate zones, there
SHALL be no level gesture at all: only move, trim and the corner fades. The thresholds are set in
design.md and named next to their constants. Moving an event by its body SHALL never change its gain or
opacity. The hover cursor and hint SHALL name the zone that a press would take.
Why: the owner, `ktprompts_v26.10` USABILITY 5.1–5.3: "so many times I wanted to quickly move events,
and the volume change keeps triggering". The level line was tested first and at a fixed 5 px. On a
16–30 px row that covered a third of the row, including the corners.

#### Scenario: The bottom corner is a trim, a low row has no level gesture
- **WHEN** an audio event with gain −6 dB on an 84 px row is pressed 2 px inside its right bottom corner and dragged; separately — the same event on a 24 px row is pressed on its level line in the middle and dragged sideways; separately — on a 300 px wide event at 84 px the level line is dragged
- **THEN** the first changes the length, not the gain; the second moves the event and its gain is unchanged; the third changes the gain
- **PATH** zoom the rows out until they are low → drag an event by its middle → it moves, the volume stays; zoom back in → drag the bottom right corner → the event gets longer; drag the level line in the middle → the volume changes
- **TEST** t1628 (`src/apps/kt-app/src/layout_tests.rs`), t1629 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: An event's gain goes down to silence, and a non-default level is written on the event
The event's gain SHALL span from +6.02 dB down to silence. The level line's bottom and the menu's
number field's floor SHALL give silence, and the field SHALL read `mute` there. The upper half of the line keeps today's mapping, so 0 dB
stays at the middle. A gain or opacity other than the default SHALL be written as a small chip after
the source name in the event's label row (for example `−12 dB`, `40 %`, `mute`). It SHALL use no new
strip (rule 13), be truncated with the name by the shared rule, and be absent at the default.
Why: the owner, `ktprompts_v26.10` USABILITY 6: "let the gain go down to mute, not only to −6 … show
somewhere on the event what gain/opacity is set". The track's fader reached −60 dB, the event's line
stopped at −6.02 dB, and the line's height was the only indicator.

#### Scenario: Down to mute, and the chip says so
- **WHEN** an audio event's level line is dragged to the bottom; separately — a video event's opacity is set to 40 % in the menu; separately — both are reset
- **THEN** the event renders silence (see `audio-render`), its label row shows `mute`; the video event shows `40 %`; after reset there is no chip
- **PATH** drag an audio event's level line all the way down → the label reads "name · mute", play → silence → double-click the line → back to 0 dB, the chip is gone
- **TEST** t1630 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A range marker's end is grabbed where it is drawn and does not snap to itself
The end of a range marker SHALL be grabbed on the ruler at the nearest end within the grab radius. On
the ruler it wins over a coincident region edge. Below the ruler a coincident region edge keeps
priority, and the hover hint SHALL say which edge a press takes. A drag of the end SHALL NOT snap to
the marker's own start or its own old end.
Why: the owner, `ktprompts_v26.10` USABILITY 7 and question 9 of R.71: "something is wrong with the
second marker … the end of the range marker". A marker made over the region lies exactly on the
region's end. Its end snapped back to that position and could be taken only on the ruler, without a
hover cue.

#### Scenario: The end of a marker made over the region moves
- **WHEN** a region 2–6 s, "Marker over the region" makes a 2–6 s range; its end is dragged on the ruler from 6 s to 7 s in three steps; separately — hovered at the end
- **THEN** the range is 2–7 s (no snap back to 6 s), the region is unchanged; the hover shows the resize cursor and the hint of the marker's end
- **PATH** select a region → right-click the ruler → "Marker over the region" → hover the right flag of the marker → the hint says "marker end" → drag it right → the marker grows, the region stays
- **TEST** t1632 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Vertical zoom keeps the row under the mouse
A vertical zoom gesture SHALL keep the same row, at the same fraction of its height, under the
pointer. This SHALL hold on rows of different heights (service rows, per-row overrides). The scroll
range SHALL be computed from the real row heights.
Why: the owner, `ktprompts_v26.10` TIMELINE 1: "when you scale vertically the vertical position flies
down to the lowest track". The anchor assumed equal row heights and the clamp pinned the view to the
bottom.

#### Scenario: The row under the pointer stays under it
- **WHEN** a timeline with two morph rows, a camera row and four clip rows (one with a height override), the pointer over the third clip row, vertical zoom in and out by five steps each
- **THEN** after every step the row under the pointer is the same row, its fraction within ±1 px
- **PATH** point at the third track → Ctrl+Shift+wheel up → the tracks grow, the same track stays under the mouse → wheel down → they shrink around it
- **TEST** t1633 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: The scrollbar and both jump zones can be taken
The timeline's vertical scrollbar SHALL be a no-resize rect (the outer 4 px of the window stay the
window's). Its grab SHALL be wider than its drawing, and a click on its track SHALL page. The right jump
zone SHALL end before the scrollbar. The left jump zone SHALL keep its full width on every row, badges
included, and its hot end under the track header SHALL answer: a click on the header's free part is the
hottest left jump, a badge stays a button, and a double click there stays the rename, giving the view
and the cursor back. In a jump zone a click SHALL jump even over an event, a morpher, a camera or a
transition, and SHALL NOT take the selection. A quick second click there SHALL be a second jump, not a
double click that opens the event. With the project's start on screen the left zone has nowhere to jump,
so an event there SHALL take its clicks as usual. Dragging an event that starts in the zone SHALL still
move it, and Ctrl or Shift on a click keep their meaning there.
Why: the owner, `ktprompts_v26.10` TIMELINE 2–4: the scrollbar "is very hard to find, either the window
resize or the jump zone triggers"; "the added track buttons broke half of the jump zone on the left";
"if an event is in the jump zone, it opens for some reason". This is the theme of r.12/r.13 ("resize
steals clicks", t101) returning on a new element. The zone's gradient has run through the gutter to the
panel edge since item 20 of round 6, while clicks there did nothing; R.62 grew the gutter from 34 to 62 px.

#### Scenario: The scrollbar at the window edge, the jump over an event
- **WHEN** the timeline is flush with the window's right edge; the scrollbar is pressed and dragged; separately — the left jump zone is clicked on a row where badges are, then the header's free part, then a badge; separately — an event lying in the right jump zone is clicked twice within 0.2 s
- **THEN** the scrollbar scrolls and no `BeginResize` is sent; the left click jumps the view, the header jumps it further, the badge toggles and does not jump; the two clicks give two jumps and no FX window
- **PATH** maximise the window → grab the timeline's scrollbar at the right edge → the tracks scroll, the window does not resize → click near the left edge on a track with buttons → the view jumps left → click twice near the right edge on an event → the view jumps twice, no window opens
- **TEST** t1634 (`src/apps/kt-app/src/layout_tests.rs`), t1635 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Empty rows carry no captions
An empty service row (morpher, camera) and an empty clip row SHALL draw no text inside the row. The
action of adding a morpher or a camera SHALL stay in the row's menu, and its description in the
status-line hint on hover. A test SHALL fail when any catalog text is painted inside an empty row.
Why: the owner, `ktprompts_v26.10` TIMELINE 4: "meaningless obvious captions over the tracks 'Add
morpher here' and the camera one too, I ask to forbid agents to make dumb captions". The prose rule
(item 17 of R.7, checklist rule 9) was broken again, so the rule becomes a test.

#### Scenario: An empty timeline paints no captions in rows
- **WHEN** a project with one empty morph row, one empty camera row and one empty video row is drawn
- **THEN** no painted text lies inside the rows' rectangles; hovering the morph row shows its hint in the status line; its menu has "Add morpher here"
- **PATH** add a morph track → the empty row is plain, no caption → hover it → the status line explains it → right-click → "Add morpher here"
- **TEST** t1636 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: At rest the work counters stand still
On a pause with nothing moving, on a project that carries heavy effects, the work counters
(`kt_time::work`) SHALL stand still once what the opening started is over: no UI frame, composite,
device submit, decode order, prefetch pass, thumbnail or composition preview. The verdict is the
counters: a machine with no card rasterizes in software, and every frame looks expensive there.
Why: the owner, 2026-11-07 (E1): on a pause, with nothing happening, the program held the whole
processor. Every green test ran an empty or a light project.

#### Scenario: A pause on the heavy project
- **WHEN** the heavy project (`kt-cli showcase --heavy`) has gone quiet after opening, and nothing is touched
- **THEN** every counter stands still
- **PATH** open the project and touch nothing → the picture stands, and nothing runs behind it
- **TEST** t1830, t1833 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A slow hover replays the events on egui's empty frame too
- **WHEN** the pointer moves over a static timeline slower than the frames, so each move frame is followed by the empty frame egui asks after any input
- **THEN** neither the moves nor those empty frames lay the events out again (they replay the meshes the first one kept); a second empty frame in a row still lays them out (found-defects 847, its first part: half the frames of a hover laid every event out)
- **PATH** rest the mouse over the timeline's empty end → move it a pixel at a time, slowly → nothing is laid out again after the first frame
- **TEST** t4390 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A pointer move over a static place paints nothing
- **WHEN** the pointer moves slowly over the timeline's empty middle, the status bar, the preview, the bin's empty space and an effects window's graph
- **THEN** after the first frame the frames those moves start (and the empty frames within 50 ms of them) are not painted — their output equals what is on screen; another input, a texture's new picture, a resize, a changed picture or an empty frame long after a move paints (found-defects 847: llvmpipe painted the whole window per move, ~400 % of a core; the vendored eframe, `src/vendor/eframe/KINETREN.md`)
- **PATH** rest the mouse over the timeline's empty end, then over the status bar → move it slowly → the window is not painted again while nothing under the pointer changes its look
- **TEST** t4391 (`src/apps/kt-app/src/idle_tests.rs`), live scenario `idle`

#### Scenario: A window over the timeline hides it from the pointer
- **WHEN** the render dialog stands over the timeline and the pointer moves to and fro over the dialog across the timeline's top edge
- **THEN** the drawing outside the dialog does not change frame to frame: the timeline's scrollbar does not fade in and out under the dialog (found-defects 847, hover-rest-2: it asked for the pointer by position, 104 of 226 frames painted over the render dialog); a look or a key that answers the pointer asks by layer
- **PATH** File → Render… → the settings window stands over the timeline → move the mouse slowly over the window where the timeline lies under it → the timeline's scrollbar does not show
- **TEST** t4600 (`src/apps/kt-app/src/idle_tests.rs`), live scenario `idle` (the render dialog's step)

#### Scenario: A look the pointer changes paints once
- **WHEN** the pointer moves from the gap between two events onto the second event and along it
- **THEN** each change of look (the trim edge, the outline) is painted by the move's own frame, not also by its follow-up: the frame that keeps the events as meshes shows the meshes too (found-defects 847, hover-rest-2: one picture in two lists painted twice)
- **PATH** rest the mouse in the gap between two events → move it slowly onto the second event and along it → the trim edge and outline light as the mouse crosses them, each change painted once
- **TEST** t4601 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: A refusal's line ends and asks for nothing after
- **WHEN** an action is refused (a locked track, an impossible paste) and its red line and the track's mark outlive their six seconds
- **THEN** both are cleared by the frame that sees them expired, and from then on no frame is asked; a live refusal asks for the one frame of its end (found-defects 932: kept, they gave their expiry, 5 ms, on every frame for good)
- **PATH** drag an event onto a locked track → the red line and the row's mark show, and go after six seconds; the window then stands with nothing drawn
- **TEST** t3281 (`src/apps/kt-app/src/idle_tests.rs`)

### Requirement: A UI frame costs what is visible, not the project
A UI frame SHALL do per-item work only for what it shows: the events whose body meets the view
(and the ones being dragged), the bin's cards its scroll shows, the open windows' own objects. What a
frame needs about the whole project — the events by time, the tails past the material, the ids, the
uses of a reel, the bin's card list — SHALL be computed once per state of the model and asked, not
walked. A drawing path SHALL NOT copy the document: it reads `TimelineModel::doc()` (or `doc_arc()`
when it keeps it across its own drawing), one per state. A curve a frame reads many times (the speed
map of the waveform and the composite) SHALL be laid out once, reading the same bits.
Why: the owner, kkt-26.11.07b item 1: "moving the mouse on a pause standing on an event when moving the mouse
over the preview - htop shows cpu 25%", and earlier "it depends on the timeline scroll position". On his
1974 events the bin copied the project four times a frame plus twice per reel card, the tail hatching
built every event's speed map, the waveform laid the speed curve out per pixel column; the effects
window copied the document three times a frame. A frame cost 6 ms over a still preview and 10 ms with
the whole edit in view; with the effects window open, 280 ms.

#### Scenario: The integral laid out once is the same bits
- **WHEN** a speed profile (sorted or not, with keys hidden left of zero, flat or sampled per 5 ms) is read at any progress
- **THEN** the laid-out integral returns exactly what `source_progress` returns
- **TEST** t1910 (`src/libs/kt-model/src/warp.rs`)

#### Scenario: The borrowed document is one per state
- **WHEN** a drawing path asks the document at the root, inside a reel, after an edit, an undo, a place change, a region or a loop switch
- **THEN** at the root it is the canon itself, inside a reel one copy per state, and it always equals `document()`
- **TEST** t1911 (`src/libs/kt-model/tests/nest.rs`)

#### Scenario: What is outside the view adds no work
- **WHEN** 2000 events lie past the view's right edge, or 270 files below the bin's fold, and the frames lay the events out
- **THEN** the drawing work of a frame is the same as without them, and the per-state facts still hold every event's tail
- **PATH** open a project with thousands of events → move the mouse over the preview and the timeline → only what is on screen is drawn, and Diagnostics → Performance reads the same "UI frame" as on a small project
- **TEST** t1912 (`src/apps/kt-app/src/frame_cost_tests.rs`)

#### Scenario: A frame's processor time does not follow the project
- **WHEN** ten frames run with 200000 events outside the view, or 4000 files in the bin, against a small project
- **THEN** they cost the UI thread less than three times as much with the events and less than five with the files (bounds past a loaded machine's noise: found-defects 176)
- **PATH** open a long edit with hundreds of files in the bin → move the mouse along a track, then over the bin → Diagnostics → Performance reads the same "UI frame" at the start of the edit, at its end and zoomed out
- **TEST** t1913 (`src/apps/kt-app/src/frame_cost_tests.rs`)

#### Scenario: An open window does not follow the project
- **WHEN** the effects and the project settings windows are open over 200000 events outside the view
- **THEN** ten frames cost the UI thread less than three times what they cost over a small project
- **PATH** double click an event → its effects window opens → move the mouse over it and over the preview → the program draws as fast as without the window
- **TEST** t1914 (`src/apps/kt-app/src/frame_cost_tests.rs`)

#### Scenario: The heavy project, measured live
- **WHEN** the heavy showcase is open and the pointer goes over the preview, over the timeline, over an open effects window of a release, and over the timeline zoomed out to the whole edit
- **THEN** each frame's own processor time stays under its limit, a pointer over the window composes nothing, and Diagnostics → Performance shows the UI frame's cost
- **PATH** open the project → move the mouse over the preview, then along a track → right click the composition under the playhead → Effects… → move over the window; Esc → Ctrl+wheel out until the whole edit shows → move along a track → open Diagnostics → "UI frame … ms" and its stages under Compose
- **TEST** live `ui_frame` (`src/scripts/live/ui_frame.py`)

### Requirement: The UI frame's cost is a number the person can see
The program SHALL measure each UI frame's own processor time on the UI thread, by stage — the frame,
the timeline (and its events), the media bin, the centre (and the preview's composite), the floating
windows — without charging a wait. Diagnostics → Performance SHALL show the last half second's
average as "UI frame N ms" and the stages; the journal's LOAD record SHALL carry it per second after
the work (", ui frame N ms"); the bench dump SHALL carry the totals for live scenarios. The measurement
steers nothing (invariant 11).
Why: the owner's report showed a thread at 100 % and the number of frames, never what a frame cost
or where: "THE AGENTS DID NOT THINK" about the tool he has to bring the proof with (kkt-26.11.07b item 5).

#### Scenario: The stages add up per frame
- **WHEN** two readings of the totals are taken around some frames
- **THEN** the per-frame average of every stage is their difference over the frames, and no frame gives no number
- **TEST** live `ui_frame` (`src/scripts/live/ui_frame.py`)

### Requirement: The Diagnostics window shows where the memory went
Under the cache occupancy bar the Diagnostics window SHALL show one line of the memory ledger: the
kept composites, the stream history, the decoded frames and the device buffers in megabytes, and the
room the machine gives (the bases and the growth budget). It SHALL read the ledger's counters only and
SHALL ask no repaint of its own.
Why: found-defects 310 and F-RES-011 — the occupancy bar showed the decoded frames alone, so a loop
that was not kept whole gave no sign of which memory had run out.

#### Scenario: The ledger line is painted
- **WHEN** the Diagnostics window is open while the present memo and the burst cache hold bytes
- **THEN** a line names the kept composites, the history, the frames and the device buffers with their megabytes and the room, under the occupancy bar
- **PATH** open View → Diagnostics… → under the cache occupancy bar a "Memory" line reads kept, history, frames, device and the room in MB; play a loop → the kept number grows lap by lap
- **TEST** t2301 (`src/apps/kt-app/src/diag_tests.rs`)

### Requirement: Keys and clicks a slow frame reads keep their meaning
Every command key a frame reads SHALL run, once per press, in the order pressed; a command that opens a
window or writes the file runs once a frame, and one that opens a text field ends the frame's keys. Esc
and Enter run once per press. egui's double-click and click windows SHALL widen by the busy frame the
program measures (`KeyClock::busy`, the smoothed gap before a frame the previous one asked for at once);
the harness keeps egui's windows, its clock being a fixed step.
Why: under the full live run a slow frame read → → → ← together and the head did not move (a set of the
frame's commands: +1 −1), two Ctrl+Z undid one edit, and a double click whose two clicks were read a
600 ms frame apart was two single clicks (`formula`, `lessons`, `forms`; found-defects 99, 166). egui
stamps an input with the frame that read it: a gesture's length is known to a busy frame.

#### Scenario: Several keys in one frame
- **WHEN** one frame reads → → → ← with the head on a frame boundary; then one frame reads Ctrl+Z twice
  after two edits
- **THEN** the head is two frames on; both edits are undone
- **PATH** the cursor stands on a frame → the person taps → three times and ← once quickly → the cursor
  is two frames on, whatever the machine's frame time; two quick Ctrl+Z → both edits are gone
- **TEST** t2211 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The click windows widen by the busy frame
- **WHEN** the program has measured frames of 450 ms
- **THEN** egui's double-click window is 0.3 s + 0.45 s and its click window 0.8 s + 0.45 s; in the
  harness both stay egui's
- **PATH** on a loaded machine the person double-clicks an event → its effects window opens, as on a
  free machine
- **TEST** t2214 (`src/apps/kt-app/src/layout_tests.rs`); live `formula`, `lessons`, `forms`

#### Scenario: The click windows widen before egui reads the input
- **WHEN** the frame before asked for this one at once and began 450 ms ago while the measured busy
  frame is 20 ms; separately a frame that did not ask for the next began 5 s ago
- **THEN** before egui reads this frame's input (`raw_input_hook`) its double-click window is
  0.3 s + 0.45 s and its click window 0.8 s + 0.45 s — the gap the window set a frame ago did not
  know yet; after a rest the windows stay 0.3 s + the busy frame (found-defects 817)
- **PATH** on a loaded machine the person clicks an event, the frame that reads it is slow, the
  second click lands a frame later → the effects window opens
- **TEST** t3131 (`src/apps/kt-app/src/layout_tests.rs`); live `formula`

### Requirement: The memory numbers say what they count and name the whole process
The status bar SHALL show the decoded frames held against the bound they may grow to now, and the
program's resident memory, with a hint saying what each is; it SHALL NOT show a pair a person reads as
used/limit when it is two different caches. The Diagnostics window SHALL show the decoded frames'
occupancy of their bound now, the caches' line (kept composites, history, frames, the kept mix, device
buffers, the room) on one line whatever its numbers, and the program's memory with the rest no cache
counts, the rest named by its hint as the decoders, the graphics driver and the interface. The process's
memory SHALL be read at most once a second, in frames drawn anyway, and no figure appearing or growing
a digit SHALL change the window's height.
Why: found-defects 397 — "cache: 39/535 MB" was audio/video and read as used/limit, Diagnostics said
"100 % (535/537)" of a bound that never moved, and 4.7 GB of the program were named nowhere
(kkt-26.11.10 J4).

#### Scenario: The status bar says frames against their bound and the program
- **WHEN** the editor is open with a project
- **THEN** the status bar shows "frames: V/cap MB" with the cache's bytes and its bound now, and "memory: P MB" with the process's resident memory
- **PATH** look at the status bar → "frames: 0/512 MB · memory: 600 MB"; hover either → the hint says the frames are decoded frames against the bound that grows with the loop and quality, and the memory is all the program holds; play a loop → the bound grows past 512
- **TEST** t2397 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: Diagnostics names the whole process
- **WHEN** the Diagnostics window is open
- **THEN** the first performance row gives the program's memory and the rest, the rest a part of it; hovering it, the status line names the rest as the decoders, the graphics driver and the interface; the caches' line stands under the rows
- **PATH** open View → Diagnostics… → the first row reads "Program 7254 MB · rest 897"; hover it → the status line: "Program: all the memory it holds. Rest: what no cache counts (decoders, graphics driver, interface)…"; under the occupancy bar "Caches: kept … · mix … · room … MB"
- **TEST** t2398 (`src/apps/kt-app/src/diag_tests.rs`)

### Requirement: V-fps counts complete new pictures of the moment asked
The performance panel's V-fps SHALL count the shown frames that are a complete new picture of the moment
the preview asked for; an incomplete composite (a frame still loading, a stream stage catching up) SHALL
NOT count, whether or not it is drawn.
Why: found-defects 393 — his trace: 114 shows in 6 s (19/s), 111 of them a held stream frame, 45
distinct pictures; the counter said 20 where "at most 5 are new". Since catch-up-shows-loading no held
frame is shown, so there is no held count either.

#### Scenario: Only complete new pictures count
- **WHEN** the app takes a second of incomplete composites of advancing moments, then a second of complete new moments, then the last moment again
- **THEN** the first second's V-fps is 0, the second's counts the composites, and the repeated moment is no new picture
- **PATH** play over a Datamosh event whose history is behind → the toolbar reads 0 vfps and the preview says "Loading — catching up: N"; when the history catches up → the vfps rise and the scrim goes
- **TEST** t2358 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Loading names a stream catch-up where it is written
While the frame on screen is incomplete because a stream stage's history is behind, the Loading scrim
(the owner's rule: an incomplete frame past 180 ms, the last full picture dimmed under it) SHALL write,
in the place and style of "Loading", "Loading — catching up: N", N the positions the history still lacks
for the frame asked, updated as composites land; any other incomplete frame keeps plain "Loading". No
marker SHALL be drawn in the preview's corner. The text SHALL ask for no frame at rest.
Why: kkt-26.11.10b K2 — "the catchung up caption, well obviously it can be written in the same place where loading is written".

#### Scenario: The scrim names the catch-up
- **WHEN** the app takes an incomplete composite whose stream stage lacks 37 positions and 180 ms pass, then an incomplete composite with nothing short, then a complete one, then sits at rest
- **THEN** the scrim's text is "Loading — catching up: 37" at the picture's centre, then "Loading", then no scrim; nothing is written in the preview's corner (the rest's cost: live `idle`)
- **PATH** play over a Datamosh event whose history is behind → the picture dims and "Loading — catching up: N" stands in the preview's centre, N falling as the history walks → the scrim goes when the moment's own picture lands
- **TEST** t2415 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A person plays into a Datamosh region that is catching up
- **PATH** open the showcase with its mosh cut → the preview stands before the cut → press Space → the cut's frames are not ready: the preview dims with "Loading — catching up: N" in its centre and no corner note → the history catches up and the mosh plays → pause on an uncomputed moment further on → the same Loading text, then the picture
- **WHEN** the live scenario runs on our fixtures
- **THEN** the screenshots of each step are saved, the dump's Loading text names the catch-up while the stream is behind, and no corner marker is drawn
- **TEST** t2416 live `datamosh.py` (`src/scripts/live/datamosh.py`, via `src/scripts/live-check.sh`)

### Requirement: Every press of a slow frame counts outside the key table too
A gesture that reads keys outside `handle_keys` SHALL count every press a frame read (the mask pen's
Backspace/Delete, the search window's arrows), and the preview's deferred single click SHALL wait
egui's widened double-click window measured from frame starts.
Why: class-walk-revision — test-hygiene made `handle_keys` and egui's windows count the busy frame;
these three gestures kept one press a frame and a fixed 300 ms from when the frame ran.

#### Scenario: Two Backspaces in one frame take two pen points
- **WHEN** the pen has three points and one frame reads two Backspaces
- **THEN** one point is left
- **PATH** the picture's menu → Mask → Pen → three clicks on the picture → Backspace twice quickly on a busy machine → one point is left
- **TEST** t2456 (`src/apps/kt-app/src/mask_tests.rs`)

#### Scenario: The preview click and the search arrows count the busy frame
- **WHEN** egui's double-click window is widened by a 400 ms busy frame, or three ↓ are read in one frame of the search window
- **THEN** the single click has not played 350 ms after it, and the selection moves three rows
- **PATH** a busy machine → a double click on the preview → the preview detaches, playback does not toggle; Ctrl+F → ↓↓↓ quickly → the third find is selected
- **TEST** t2457 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A preview with no complete picture is an empty place under Loading
The preview SHALL draw only complete composites. Until the first complete one lands (a fresh project, a
preview that has shown nothing), the preview's place SHALL stay empty, and after 180 ms of incompleteness
the Loading scrim and its text ("Loading", or "Loading — catching up: N") SHALL stand in the frame's
place over the empty area exactly as they stand over a held picture. No option or path SHALL present an
incomplete composite on the display target or upload one as the preview's texture; the preview asks no
work for one beyond learning that it is incomplete (the executor stops where it knows).
Loading SHALL name a frame that is waited for and can come. While a video device is on its way the
place stays under Loading (a compose asks the frames' decodes before it looks for an executor). With
no video device at all, or a lost one, nothing is asked and nothing is loading: no scrim, no Loading
clock, no retries — the program rests (found-defects 1188). The place is empty — the picture shown before
the loss does not stay — and says why in words ("The preview's place says in words when no picture can
come", lost-device-words); the Performance line and the notice say it too.
Why: kkt-26.11.14 M1 — "empty, nowhere is a partial show and a misleading one allowed, a partial
show is again extra drawing work!!" (found-defects 461: the first picture of a fresh preview
was presented incomplete, `show_incomplete: !shown_any`, because the scrim was drawn only over a picture).

#### Scenario: No picture yet is an empty place under Loading
- **WHEN** the preview has no picture, the frame asked is incomplete and 180 ms have passed
- **THEN** "Loading" is written at the centre of the preview's place and no image is painted there
- **PATH** open a heavy project → the preview's place is dark with "Loading" in its centre, no picture under it → the first complete frame lands → the picture, no scrim
- **TEST** t2533 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: No video device, or a lost one, is no load
- **WHEN** no video device stands and none is on its way, or the device that stood is lost
- **THEN** the preview asks no frame and nothing is loading: the place is empty with no scrim and says why in words (the next requirement; before lost-device-words only the Performance line and the notice did), no clock asks for a frame (a rest past an hour; after an edit only the autosave's clock). Before found-defects 1188 every ask was answered with no picture and read as a frame still loading: "Loading" for ever, and its clock and the retries woke the program after every change
- **PATH** a machine with no video device: the program starts → the preview's place is empty and says that there is no video device → an edit → the same words, nothing loads, the program rests → the device is lost on another machine → the picture goes, the place says the video device is lost, one notice says the picture is off until a restart, no Loading stands
- **TEST** t4615 (`src/apps/kt-app/src/idle_tests.rs`; its scene removes the executor itself, so it is red on the old code on any machine), t4649 (`src/apps/kt-app/src/idle_tests.rs`: the words of the place with no device), t1833, t3003, t3006, t3221, t3236, t3281 (`src/apps/kt-app/src/idle_tests.rs`: green where no device stands)

#### Scenario: A person opens the heavy showcase
- **PATH** a small project is open → File › Open… → the heavy showcase → the timeline shows its events, the preview's place is empty under Loading → the picture lands, whole
- **WHEN** the live scenario polls the preview while the fresh project loads
- **THEN** no picture is ever on screen before a complete composite was taken, both read from the geometry dump's `compose.picture` and `compose.complete_taken` at the one instant it was written (the dump's `fields` gather every frame since the last dump and cannot say it); the old build drew 29 looks of a partial picture on one run; the open's work and the pause after it are printed
- **TEST** t2534 live `open_heavy.py` (`src/scripts/live/open_heavy.py`, via `src/scripts/live-check.sh`)

### Requirement: The meter under the cursor shows no level of a partial mix
On a pause, the level measured under a moving cursor (`Player::sample_levels_at`) SHALL be `None` when a
burst of the mix it renders is not in the cache; the meter SHALL then fall as on a still pause instead of
showing the level of the part cached (the rest read as silence) or holding another position's. Once the
bursts are cached, the level is the mix's.
Why: the class walk of no-partial-picture — the scrub meter showed a partial mix as the moment's level,
the audio twin of a partial picture.

#### Scenario: A partial mix gives no level
- **WHEN** the meter's probe asks a moment whose bursts the source has not delivered, then the same moment once they are cached
- **THEN** the first answer is `None`; the second is the tone's level
- **TEST** t2532 (`src/libs/kt-engine/tests/no_partial.rs`)

### Requirement: Marker over the region is always new; stretching is its own item
The region-edge menu's "Marker over the region" SHALL add a new range marker over the region and
SHALL NOT change a marker that stands at the region's start: an equal range SHALL be removed (the
toggle of the M gesture), a different marker SHALL stay and the refusal SHALL name "Stretch the marker
over the region". That item SHALL be offered only when a marker at the region's start has another
length, and SHALL give it the region's length, keeping its name.
Why: the owner, `v26.10` line 33 — "this is useful, it should be moved into a separate item … and this item should
always … create a new one, not change the current one"; his answer of 2026-11-07 (v.4 "a").

#### Scenario: New, refused, stretched, toggled
- **WHEN** a region 30 000–90 000 ticks; right click on its start edge → "Marker over the region"; then a point marker stands at 30 000 → the same item; then → "Stretch the marker over the region"; then the menu is opened again and "Marker over the region" is clicked
- **THEN** the first click adds a 60 000-tick range and no stretch item is offered; over the point marker the stretch item is offered, the new item leaves the point marker and the notice names the stretch item; the stretch item gives the marker the region's length and is then not offered; the last click removes the equal range
- **PATH** draw a region → right-click its edge on the ruler → "Marker over the region" → a range marker spans the region → put a point marker at the region's start → right-click the edge → two items now → "Marker over the region" → the status line says a marker is already there and which item changes it → right-click → "Stretch the marker over the region" → the point marker spans the region
- **TEST** t3104 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A marker's note is typed at its flag and read on hover
The marker's right-click menu SHALL offer "Note…", which opens a multi-line field at the marker's
flag: Enter or a click elsewhere SHALL keep the text as one undo step, Ctrl+Enter SHALL start a new line, Esc SHALL
leave the note as it was. A marker with a note SHALL show the note glyph after its name on the time-label row, and
hovering its flag SHALL read the note in the status line and show the whole note, wrapped, under the flag.
Why: `v26.10` line 34, the owner: "a notes mechanism is needed (one where you can really write
text, multiline…)"; kkt-26.12.05 lines 22 and 42 (H18, H33): "comments in markers are very inconvenient to read", "pressing
enter applied the note. well yes and ctrl+enter is a new line" — the decision that inverts t3113's Enter.

#### Scenario: A note is typed at the flag and read on hover
- **WHEN** a marker's menu gives Note…, two lines are typed with Ctrl+Enter between them and Enter pressed; the flag is
  hovered; Note… is opened again, more is typed and Esc pressed
- **THEN** the field is multi-line, nothing is written while typing, Ctrl+Enter keeps the field open with a new line,
  Enter keeps both lines as one undo step, the note glyph is drawn, the status line reads "take 3 · warmer" and the
  whole note stands under the flag, and Esc changes nothing
- **PATH** right-click a marker's flag → Note… → a multi-line field under the flag; type two lines (Ctrl+Enter between
  them) and press Enter → the note glyph stands after the flag; hover the flag → the status line reads both lines and
  the note stands under the flag; Note… again, type more, Esc → the note as it was
- **TEST** t3113 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A bin card lands with the scrubbed moment under the mouse
A bin card dragged onto a track SHALL place the whole file with the file moment its press was on (on
the scrub strip) under the mouse. Holding Alt over the track SHALL put the event's start AT THE PLAYHEAD,
Alt+Shift its end at the playhead, on the track under the mouse; the same SHALL hold for a file dragged from the
system; the modifiers SHALL be read every frame, so pressing or releasing them
mid-drag moves the landing before the drop. Before the release the drop ghost SHALL be the event —
its length at the start the drop will use, with a tick at the mouse — and the status line SHALL name
which point lands under the mouse and the keys for the others, in all five catalogs. While carried, the card's strip
SHALL show the pressed moment, and the card SHALL NOT write its own hover text.
Why: `v26.10` MW1 and his answer U9 of kkt-26.11.18b: "the whole thing, the moment under the mouse. and if alt was pressed
then the event's start will be under the cursor … so that visually already before the insert there is a hologram of the event"; "the cursor" there is the
timeline's cursor, the playhead (kkt-26.12.06 I1: "one can hold some button and place it by the start to the cursor …
THERE SHOULD BE A BUTTON FOR THE START AND A BUTTON FOR THE END!!!!"); it was built as "under the mouse".

#### Scenario: The scrubbed moment lands under the mouse
- **WHEN** a 12 s file's card is pressed at the middle of its strip and dropped on V1 at 20 s
- **THEN** the event is the whole file and starts so that its 6 s moment is at 20 s (within the magnet); the status line said the moment lands under the mouse
- **PATH** hover the card, the timecode reads the middle → press there and carry to V1 → the ghost is 12 s long with its middle at the mouse, the status line names the moment, Alt and Alt+Shift → release → the event stands where the ghost was
- **TEST** t3117 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/bin_drag_moment.py` (`./scripts/live-check.sh`)

#### Scenario: Alt and Alt+Shift pressed mid-drag move the landing
- **WHEN** the playhead stands at 40 s and the drag over V1 at 20 s has Alt pressed once the card is over the track; then again with Alt+Shift
- **THEN** with Alt the event starts at 40 s on V1, with Alt+Shift it ends there; the ghost stood there before the release; the status line names the start, then the end
- **PATH** the playhead at 0:40 → carry the card over V1 at 0:20 → press Alt → the ghost jumps to start at the playhead on V1 → release → the event starts there; again with Alt+Shift → the ghost ends at the playhead → release
- **TEST** t3118 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/bin_drag_moment.py`

#### Scenario: The ghost is the real event
- **WHEN** the card is over the track before the release; the catalogs are read
- **THEN** the ghost's width is the file's length on the view's scale; the carried card's strip shows the pressed moment's timecode; the three landing texts exist in all five catalogs and name Alt
- **PATH** carry the card over V1 → the green ghost is as long as the file, a white tick at the mouse
- **TEST** t3119 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Nothing of the main window is painted over a tool window
The glow of the preview and the meters, the resting status line and the project's title with its crumbs SHALL be painted
in one layer above the panels and below every window; a layer of the `Foreground` or `Tooltip` order SHALL exist only
for a use listed with its reason (a live status line among them: it may answer a control of the covering window).
Why: the owner, v26.10 W1 and T9 — the glow and the title showed through an opaque window, the glow only partly.

#### Scenario: A window over the meters and the title shows neither
- **WHEN** the effects window is moved over the meters column and to the top edge over the title, with the glow on
- **THEN** inside the window's rectangle no pixel of the glow or the title differs from the window's own background; outside it the glow is unchanged
- **PATH** open the effects window → drag its title over the meters → the window is opaque, the meters' glow ends at its edge → drag it to the top over the project title → the title does not show through
- **TEST** t3936 (`src/apps/kt-app/src/layout_tests.rs`), t988 `no_teaching_layer_over_the_ui` (`src/apps/kt-app/src/reach_tests.rs`), live `window_chrome`

### Requirement: A window started maximized drags at a normal size
A drag of a maximized window by any of its strips (the header, the top, the window buttons' row, the bottom toolbar)
SHALL first restore it and then move it, under the pointer; a window that has not been normal in this run SHALL be
given its remembered normal size (kept between runs) or, when it had none, 80 % of the monitor; the restore button and
the double click SHALL do the same; a window that comes up over the whole monitor without being maximized SHALL be
given its normal size and maximized in truth.
Why: the owner, v26.10 T5 — "it will start moving in the same size".

#### Scenario: Started maximized, dragged
- **WHEN** the program starts maximized with no remembered size and its title strip is dragged; then it is maximized again and dragged
- **THEN** both drags move a window of 80 % of the monitor under the pointer
- **PATH** start the program maximized → drag the toolbar's empty space → the window becomes smaller and follows the pointer → double-click to maximize → drag again → the same normal size
- **TEST** t3937 (`src/apps/kt-app/src/layout_tests.rs`), live `window_chrome`

### Requirement: A narrow toolbar scrolls with the wheel
Over the toolbar row the wheel SHALL move the row sideways when it does not fit, the transport and the timecode standing,
with the "more" menu holding what is not wholly in view; a window wide enough SHALL show the row unmoved.
Why: the owner, v26.10 U10.

#### Scenario: Wheel over a narrow toolbar
- **WHEN** the window is 900 points wide and the wheel turns over the toolbar
- **THEN** the hidden groups slide into view; the "more" menu lists only what is still outside
- **PATH** narrow the window → hover the toolbar → turn the wheel → the row slides left, Render and Search come into view
- **TEST** t3938 (`src/apps/kt-app/src/window_fill_tests.rs`), live `window_chrome`

### Requirement: A window the window manager never took is asked for again
On X11 the program SHALL look for its own window until a window manager has taken it, and SHALL ask to map
it again while it is unmapped and no `WM_STATE` stands on it, at most once a second for two minutes; the
journal SHALL say how many times it asked. A window on screen, minimized or managed is never asked for.
Why: found-defects 830, 954 — openbox drops a map request that comes while it starts, and the program then
ran for ten minutes with no window on screen.

#### Scenario: What counts as lost
- **WHEN** the window is missing, mapped, unmapped but managed, or unmapped and unmanaged on the root
- **THEN** only the last is lost
- **PATH** minimize Kinetren's window from the panel → it stays minimized: the program asks for it no more
- **TEST** t3726 (`src/apps/kt-app/src/map_watch.rs`)

#### Scenario: A window manager that drops the first request
- **WHEN** the window manager ignores the program's first map request
- **PATH** start Kinetren while the desktop's window manager is still starting → within a second or two the window is on screen
- **THEN** the window comes on screen and the journal names the asks
- **TEST** live `map_lost` (`src/scripts/live/map_lost.py`)

### Requirement: The preview zooms and pans past the frame, and its handles live on a pasteboard
The preview SHALL show the canvas at Fit or at a step from 25 % to 400 % of the project's pixels and pan it, without
composing: the presented picture is drawn scaled. Around the canvas a neutral pasteboard SHALL hold the transform frame
with its rotation handle, masks, effect handles and the title's frame wherever they fall, drawn and grabbed there, outlines
and handles only. The canvas's rectangle SHALL come from one function for the picture and every control. The zoom SHALL NOT
be stored: a project opens at Fit. At Fit the preview SHALL be drawn as before. Zooming and panning on a pause SHALL cost no
composite and no decode.
Why: the owner's B9 — "there is no way to zoom out in the preview to fix a large zoom, or set a rotation"; A26 —
"Outlines; do not remember".

#### Scenario: A 3× pan is edited at 33 %
- **WHEN** an event's Geometry zoom runs its frame off the preview (2 in the live scenario), the preview is zoomed out with Ctrl+wheel until the frame is in view, a corner handle and the rotation handle are dragged on the pasteboard, then Fit is pressed
- **THEN** the whole frame and its handles stand around the small canvas; the drags change the zoom and the angle to the numbers the form shows, one undo step each; Fit returns the preview
- **PATH** select the zoomed event → its frame runs off the preview → Ctrl+wheel down over the preview → the canvas shrinks to 33 %, grey around it, the frame and the handles visible → drag a corner → the zoom field follows → drag the rotation handle → the picture turns → Shift+0 → Fit
- **TEST** t3597 (`src/apps/kt-app/src/layout_tests.rs`), live scenario `viewer_zoom`

#### Scenario: Nothing is composed for a look
- **WHEN** a paused heavy moment is zoomed through every step, panned by the wheel and a middle drag, and left alone
- **THEN** no composite, no decode request and no compose request is counted, and after the last gesture no frame is drawn
- **PATH** pause on a heavy moment → Ctrl+wheel through the steps → the same picture smaller and larger, no Loading → drag with the middle button → it moves → hands off → nothing is drawn
- **TEST** t3599 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: The point under the pointer stays, and the canvas does not get lost
- **WHEN** Ctrl+wheel zooms in over a corner of the picture, the canvas is panned as far as it goes, the preview is resized and detached, the project is reopened
- **THEN** the project pixel under the pointer is the same at each step within a screen pixel; a tenth of the canvas stays visible in every case; the reopened project is at Fit
- **PATH** Ctrl+wheel up over the picture's corner → that corner grows in place → wheel down → the picture scrolls up, as a page does → a middle drag to the right → it stops with a tenth in view → File → Open → the preview is whole
- **TEST** t4229 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A mask and a title are edited outside the canvas
- **WHEN** at 25 % a rectangle mask is drawn from the pasteboard across the picture's edge and a vertex of a path outside the canvas is dragged; a title's block half outside is dragged; at 400 % a title is dragged
- **THEN** the mask's numbers go past the frame as drawn, the vertex moves, the title's position follows the same numbers as at Fit; the title is laid out once a frame at the Fit size
- **PATH** Ctrl+wheel down → right click → Mask → Rectangle → press on the grey, release inside → the mask's outline crosses the edge → open the title's window → drag its frame on the grey → "Position" follows
- **TEST** t4230 (`src/apps/kt-app/src/mask_tests.rs`)

### Requirement: Markers have kinds and the program's never mix with the person's
A marker SHALL have a kind — Mine, Chapter, Check, Speech or Section; every marker a person makes and every marker of a file
written before SHALL be Mine; the program SHALL make only its own kinds, a new run of a check SHALL replace that check's markers
and none other, and no program action SHALL change or remove a Mine marker; each kind SHALL be drawn as itself and be shown or
hidden by the ruler's Show menu, and navigation and snapping SHALL use the shown kinds.
Why: the owner, `kkt-26.11.30.txt` line 8: "we probably need to introduce marker typing, so as not to get tangled in one's own markers and make a mess"; line 23: "Marker kind «Chapter» (rec.)".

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

### Requirement: One shift rule moves everything after an edit point
A ripple SHALL be computed by one rule from an edit point, a signed length and a scope (the affected
tracks or all tracks, with or without markers and named areas), and SHALL move, in one undo step,
every event of a track in scope that starts at or after the point (each link group once), the morpher
blocks, camera events, foreign placeholders and the editing end that start at or after it, and, with
markers in scope, the markers and named areas — moved whole when they start after the point and
stretched at their end when they span it. The boundary SHALL be the same tick on every track. A
ripple SHALL act within the reel the edit was made in; a locked track SHALL stay and be named, and a link group
with a member on a locked track SHALL refuse it. A
ripple that would overlap an event spanning the point on a track in scope, land a link partner on a track out of
scope over an event standing there, put a marker on the tick of an unmoved marker, overlap a foreign placeholder, or
remove time in which a morph block, a camera event, a marker or an area starts or ends SHALL be refused as a whole,
naming the obstacle; the project SHALL then be unchanged. Events SHALL keep their identities: no event is removed and
re-created by a ripple.
Why: F-TL-001 — Vegas's per-track boundary desyncs a pair that is a frame off; invariant 3 — the
effects' state is diffed by event id.

#### Scenario: A rippled delete moves the tail and keeps the transitions
- **WHEN** an event with a transition between its two right neighbours, a range marker after it, a named area over the tail, a morpher block, a camera event and a foreign placeholder later on, is deleted with ripple over all tracks and markers
- **THEN** every later object moved left by the event's length in one undo step; the transition survived with its offsets; the morpher's windows (`ref_windows`) cover the same material as before; Undo restores the project byte for byte
- **TEST** t3415 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: A link pair moves once and in sync
- **WHEN** a video/audio pair whose audio starts one frame earlier than its video lies after the edit point and the ripple closes 2 s
- **THEN** both move by exactly 2 s once (not twice through `MoveClip`'s group rule), the one-frame offset is kept
- **TEST** t3416 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: A spanning event refuses the ripple with its name
- **WHEN** a ripple over all tracks would close a gap while a music event on another track spans the edit point
- **THEN** the batch is refused with the spanning event named, the project is unchanged, no undo step is written
- **TEST** t3417 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: Markers move in a safe order and never merge
- **WHEN** ten adjacent point markers after the edit point are rippled left by less than their spacing, then a ripple would put one on the tick of a marker before the point
- **THEN** the first ripple moves all ten without a `MarkerExists` refusal; the second is refused naming both markers
- **TEST** t3418 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: A locked track and an expanded composition
- **WHEN** a ripple over all tracks is made at the root with a locked music track and a composition expanded in place after the point, then inside that band, then with a pair whose audio is on the locked track
- **THEN** the first moves every unlocked root row, the instance as one event and nothing inside it, and names the locked track; the second moves the composition's own later events only; the third is refused naming the pair
- **TEST** t4239, t4240 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: The handles come back before the tail moves
- **WHEN** an event joined to its left neighbour by a crossfade is deleted with ripple
- **THEN** the left neighbour gets its handle back and the tail lands exactly at the left neighbour's restored end, with no gap and no overlap
- **TEST** t3419 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: A right neighbour with its handle back follows
- **WHEN** the left event of a crossfaded pair is deleted with ripple, then the middle of three crossfaded events
- **THEN** the right neighbour comes to the freed start with its handle back; the third starts at the first's restored end
- **TEST** t3419b (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: A partner out of scope and what lies in the removed time refuse
- **WHEN** a video-only ripple would land a linked audio partner over an audio event, and a ripple to the left would remove time holding a camera event, a marker or an area
- **THEN** each is refused naming the obstacle; a camera event over the whole removed time shrinks; a marker where the tail lands stays
- **TEST** t3416b, t3418b (`src/libs/kt-model/tests/ripple.rs`)

### Requirement: A rippled region cut keeps the remainders' identities
The region cut with ripple SHALL cut a spanning event by splitting it at the region's end and trimming
the left part to the region's start (the left part keeps its id, the right is the split half) and then
ripple by the region's length; events wholly inside are removed. The gap-keeping region cut SHALL stay
as it is.
Why: invariant 3 — a re-created remainder loses its reverb tail and stream history.

#### Scenario: The remainders keep their effect state
- **WHEN** a region over the middle of a slowed-reverb audio event is cut with ripple and the audio is rendered across the join and after it
- **THEN** the left remainder keeps its `ClipId`, the right is a `Split` half with the link group, the effects' state objects of the left part are the same objects (no reset), the result equals a manual split–trim–move
- **TEST** t3420 (`src/libs/kt-model/tests/ripple.rs`), t3421 (`src/libs/kt-engine/tests/ripple_render.rs`)

### Requirement: Post-edit ripple and the auto-ripple mode
After a delete, cut, region cut, trim or paste, one command SHALL ripple by the time that edit freed or
took, in the chosen scope, inside the same undo step; with no such last edit it SHALL be disabled with
its reason. The auto-ripple mode SHALL be off by default, cycle off → affected tracks → affected tracks with markers and areas → all tracks,
draw the selection outline and the playhead red while on, and make delete, cut, region cut, paste and
edge trims ripple in the same batch; a move of an event SHALL NOT ripple. The mode SHALL live in the
person's workspace, not in the project, and start off with the program.
Why: the owner's ★1 ("auto-ripple by a button … with a red indicator"); rule 20 — the shift happens only on
an explicit command or a visibly armed mode.

#### Scenario: Ripple after the fact joins the edit's undo step
- **WHEN** an event is deleted (a gap remains), then the post-edit ripple over affected tracks is given, then Undo once
- **THEN** the tail closes the gap; one Undo restores both the event and the tail positions; after any other command, or after the Undo, the item is disabled with its reason
- **PATH** click an event → Delete → a gap → Edit → "Ripple after the edit" → "Affected tracks" → the tail closes → Ctrl+Z → the event and the gap are back as before the delete
- **TEST** t3422 (`src/apps/kt-app/src/ripple_ui_tests.rs`), t4241 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: The armed mode is visible and ripples a region cut
- **WHEN** the auto-ripple button is pressed once, a region is drawn over the middle of an interview event and `C` is pressed, then the button is pressed three times more
- **THEN** after the first press the selection outline and the playhead are red and the status line says how to turn it off; `C` removes the region and closes the hole, the left remainder keeping its id; after the fourth press the mode is off and the outline is the normal colour; the button keeps its width in every mode; the project file never holds the mode
- **PATH** click the auto-ripple button → outline and playhead turn red, the status line says how to turn it off → drag a region over the event → press C → the hole closes, the tail moved left → click the button three times → normal colours
- **TEST** t3423, t3424 (`src/apps/kt-app/src/ripple_ui_tests.rs`), live scenario `ripple` (t3425, `src/scripts/live/ripple.py`)

### Requirement: Roll, slip and slide are drags with their own stops
A Shift- or Alt-drag at the joint of two butt-joined events SHALL trim both by the same amount; a Shift- or
Alt-drag of the body SHALL move the material under a fixed event (and its link group) and SHALL stop at the
material's start and known end with the stop drawn as an error; a Ctrl+Shift- or Ctrl+Alt-drag of the body
SHALL move the event and trim only its butt-joined neighbours. The modifiers SHALL be those held at the press. Keys glued to the
material SHALL move with the frames on a slip. Each SHALL be one undo step.
Why: F-TL-002 — slip first, slide only explicit (it changes what was not dragged).

#### Scenario: Slip keeps place and length and stops visibly
- **WHEN** an event with a key at a material frame is slipped by +1 s, then past the end of its 10 s material
- **THEN** start and duration are unchanged, `source_in` grew by 1 s, the key stays on its material frame (it moved left on screen with the frames); the second drag stops at the material's end with the edge drawn red and the hint in the error style
- **PATH** hold Shift and drag the event's body right by 1 s → the event stays in place, the picture inside moves, the key mark moves with the frames → drag on past the material's end → the drag stops, the event's edge turns red, the status line says the material ended
- **TEST** t3426 (`src/libs/kt-model/tests/ripple.rs`), t3427 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Slide trims only butt-joined neighbours
- **WHEN** the middle of three butt-joined events is slid right by 0.5 s, then an event with a gap before it is slid
- **THEN** the left neighbour grew and the right shrank by 0.5 s, the total length is unchanged; in the second case the event moves and the non-touching neighbour is unchanged
- **TEST** t3428 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: Roll at a plain cut
- **WHEN** the joint of two butt-joined events without a transition is rolled by 10 frames, then past the right event's material start
- **THEN** both trimmed by 10 frames, the joint moved; the second roll is clamped at the material with the stop shown
- **TEST** t3429 (`src/libs/kt-model/tests/ripple.rs`)

#### Scenario: The three drags by mouse
- **WHEN** the middle of three butt-joined events is slid by Ctrl+Shift-drag, the joint after it rolled by Shift-drag, and a Shift+click, a Ctrl+click and a Shift+double click are given after
- **THEN** each drag is one undo step with its own result; the clicks select, toggle and make a region as before
- **PATH** hold Ctrl+Shift and drag the middle event right: it moves, its neighbours give way, the ends stand → Ctrl+Z → hold Shift and drag the edge between the second and the third: the cut moves, nothing else → Ctrl+Z → Shift+double click on the event: a region over it
- **TEST** t4242 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Close the gaps of the selected events
The close-gaps command SHALL move each selected event left to the end of the previous event on its
track, in one undo step; with an empty selection it SHALL apply to the track under the playhead; there
SHALL be no command that closes every gap of the project at once.
Why: F-TL-008 — the Vegas form by selection; a project-wide tidy is ripple over all tracks without a sign.

#### Scenario: Gaps of a selection close
- **WHEN** three events with gaps between them on one track are selected and gaps are closed
- **THEN** they stand butt-joined from the first one's start; unselected events of other tracks did not move; one Undo restores them
- **TEST** t3430 (`src/libs/kt-model/tests/ripple.rs`)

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
Why: the owner, kkt-26.12.07 line 4 (J2), an edit of many events at once; his example (incidental: a phrase cut into words, some copied): "you want to extend them to
the original length from the left edge and from the right - shorten … so you have to fiddle by hand"; the trim took one event, and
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

### Requirement: Ctrl+drag of an event's edge stretches its time
A press on an event's edge with Ctrl held (and neither Shift nor Alt) SHALL start a stretch, decided at the press: the
event SHALL keep showing the same material, its speed SHALL follow the new length (the right edge keeps the start, the
left edge keeps the end), and its curves, holds and generator animation SHALL stay over the same moments of its
picture; holds SHALL keep their length. The linked partner SHALL stretch the same way, so the pair keeps one length and
one speed. With several events selected, each selected event's same edge SHALL move by the same delta, each with its
own speed. An event without a speed slot SHALL get a Slowed slot at its chain's head in the same undo step; one with a
speed slot SHALL have that slot's speed rewritten. The magnet SHALL stay on during a stretch. The stretch SHALL stop at
32× and 0.01× with the edge drawn red and the reason in the error style; a frozen frame SHALL be trimmed instead,
and the status line SHALL say why. While dragging the status line SHALL show the speed it will set; an event whose own
speed is not 1× SHALL wear a speed chip after its name. Every kind of event with material (a file, a composition, a
generator, a title) SHALL stretch; morpher blocks and camera events SHALL keep their plain resize.
Why: the owner, kkt-26.12.07 line 6 (J4): "as in sony vegas - ctrl+dragging an event's edge gives either a slowdown
or a speedup of the event"; F-SPD-001's missing half — the speed set the length nowhere, and a person did `length ÷ rate`
by hand.

#### Scenario: Ctrl+drag of the end slows the event and keeps its picture
- **WHEN** a 4 s event of a 10 s file (source_in 2 s), with a blur key at its middle and no speed slot, gets its right edge Ctrl-dragged to 8 s
- **THEN** one undo step: the event is 8 s long, starts where it did, has a Slowed slot at its head with rate 0.5, still shows the file's 2–6 s, and the blur key stands at its new middle (4 s into it); the chip reads ×0.50; Ctrl+Z gives back the 4 s event with no slot
- **PATH** hold Ctrl, press the event's right edge → drag right → the status line reads "Speed 0.50×" → release → the event is twice as long, the chip ×0.50 after its name, the filmstrip shows the same frames spread out
- **TEST** t4458 (`src/apps/kt-app/src/stretch_ui_tests.rs`), t4459 (`src/libs/kt-model/tests/stretch.rs`)

#### Scenario: The left edge keeps the end; the pair stretches together
- **WHEN** a linked video+audio pair at 10–14 s with Slowed+Reverb at rate 1 gets its LEFT edge Ctrl-dragged to 12 s
- **THEN** both events are 12–14 s, both slots read rate 2 (the reverb rows untouched), the audio partner kept one length with the video; a hold at the event's middle kept its length and stands at the new middle
- **PATH** hold Ctrl, press the left edge of the video → drag right to 0:12 → release → both rows are half as long, ending where they did, chips ×2.00
- **TEST** t4460 (`src/libs/kt-model/tests/stretch.rs`), t4461 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

#### Scenario: The limits are said, a freeze is trimmed, Ctrl later is the magnet
- **WHEN** an event at rate 8 is Ctrl-stretched to a fifth of its length; separately a freeze-frame event (rate 0) is Ctrl-dragged; separately a plain edge drag has Ctrl pressed after it began
- **THEN** the first stops at rate 32 with its edge drawn red and an error-style hint naming 32×; the second is a plain trim and the status line says a frozen frame has no speed to change; the third is a trim with the magnet off, as before
- **PATH** hold Ctrl, press an edge → drag far in → the edge stops, red, "the speed limit is 32×" → release; a frozen event → hold Ctrl, drag its edge → it trims, the status line says why
- **TEST** t4462 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

#### Scenario: A stretch with auto-ripple armed
- **WHEN** auto-ripple is armed; an event's end is stretched inward, then outward; then two selected events' ends are stretched outward; then an event's start is stretched
- **THEN** the inward end closes up what follows by what it gave; the one outward end pushes the next event by what it took; the two outward ends are refused with the reason in the error style and the project and its undo depth do not change; the start's stretch keeps the end, and nothing after it moves
- **PATH** arm auto-ripple → Ctrl+drag an event's end in: the next event follows → Ctrl+drag it out: the next is pushed → Ctrl+click two events, Ctrl+drag one end out: the status line in red says why, nothing moves → Ctrl+drag an event's start: what follows stays
- **TEST** t4466 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

#### Scenario: A selection stretches together, each by the same edge delta
- **WHEN** three selected events of 2 s, 3 s and 4 s (rate 1) get the right edge of the first Ctrl-dragged by +1 s
- **THEN** one undo step: they are 3 s, 4 s and 5 s, with rates 2/3, 3/4 and 4/5; their starts unchanged
- **PATH** Ctrl+click three events → hold Ctrl, press the first one's right edge → drag right a second → all three right edges move together → release
- **TEST** t4463 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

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

### Requirement: A click is judged where it happened
A press or a release of a pointer button SHALL be judged at the place where it happened, even when the frame
that reads it also reads the pointer moving on: the moves after a button's event SHALL wait for the next frame.

Why: found-defects 924 — a slow frame gave a ruler click to the media bin the pointer went to next.

#### Scenario: A click and a move in one slow frame
- **PATH** While the program is busy, click the ruler at 2 s and move the mouse straight on to the media bin → the cursor stands at 2 s
- **WHEN** one frame reads a move to the ruler, a click and a move to the bin
- **THEN** the cursor stands where the ruler was clicked, and the move is read by the next frame
- **TEST** t3277 (`src/apps/kt-app/src/layout_tests.rs`), live `click_slow_frame`

### Requirement: Every scroll bar has the one look
A scroll bar the program draws itself (the timeline's rows) SHALL be painted as egui paints a scroll area's, from
the same style: the width at rest and under the pointer, the colours, the opacities and the rounding.

Why: the owner, kkt-26.11.29 F12 — the timeline's bar did not look like the media bin's.

#### Scenario: The timeline's bar at rest and under the pointer
- **PATH** Make the rows taller than the timeline (Ctrl+Shift+wheel over them) → a thin bar at the right edge, as the bin's → move the pointer onto it → it widens as the bin's does, the status line says what it is
- **WHEN** the timeline's rows overflow and the pointer is away, then on the bar
- **THEN** the bar is the style's dormant width and colour, then its full width
- **TEST** t3280 (`src/apps/kt-app/src/layout_tests.rs`), live `scrollbar_look`

### Requirement: The folded toolbar's menu opens over the row and fits the window
When the bottom row does not fit, its "⋯" button SHALL be frameless, and its menu SHALL open above the row with
square corners, inside the window at any width, wrapping its groups into rows. No hint of the status line SHALL be
painted over a popup opened after it.

Why: the owner, kkt-26.11.29 F11 — the hints lay over the unfolded part, the corners were round, a narrow window
cut it, and the dots were framed.

#### Scenario: The "⋯" menu in a narrow window
- **PATH** Make the window narrow (640 points) → the row ends with "⋯" → click it → the menu opens above the row, its buttons in two rows, inside the window; hover one → its hint in the status line stays under the menu
- **WHEN** the window is 560 or 640 points wide and the "⋯" menu is open
- **THEN** the menu lies inside the window, its bottom above the row, and the status line's layer is under the menu's
- **TEST** t3279 (`src/apps/kt-app/src/layout_tests.rs`), live `window_fill`

### Requirement: One gesture is one undo step, in a window too
Every edit SHALL close its undo step at the end of the person's gesture: a released pointer button, Enter or
Tab, or the focus moving to another field. A window that edits live SHALL NOT merge its whole session into one
step; its Cancel SHALL still restore the state it opened on. This replaces every clause that made "a window's
session one history step" (effects, morpher, transition, camera, track and composition-parameter windows).

Why: the owner, kkt-26.11.29 F6 — "I press ctrl+z in the curve automations - and it fucking undoes all my
steps there".

#### Scenario: Two drags in an open effects window, one Ctrl+Z
- **PATH** Double click an event → its effects window → click the Geometry node → drag Zoom to the right, release → drag it again, release → Ctrl+Z → Zoom is the first drag's value and the window stays open → Ctrl+Z → Zoom is back at its start
- **WHEN** a field of an open effects window is dragged twice and Ctrl+Z is pressed
- **THEN** only the second drag is taken back, the window stays open, and a second Ctrl+Z takes back the first
- **TEST** t3278 (`src/apps/kt-app/src/layout_tests.rs`), live `undo_gesture`

### Requirement: The preview's place says in words when no picture can come
When no picture can come to the preview — the video device is lost, it refuses a frame, or there is none
and none is on its way — the place SHALL NOT keep the picture shown before: the picture is not drawn, and
its texture, its glow, the display's registration of it and the bytes of the last frame are forgotten. The
place SHALL say why in words, where Loading is written and in its style, in one line inside the project's
canvas (cut with an ellipsis when wider, never wrapped), and SHALL offer the button "Restart the video
device" (`preview.restart_device`) under the words: with no device "No video device — the picture and the
render are off" (`preview.no_device`); after a loss the program has given up on "Video device lost — the
picture is off" (`preview.device_lost`); when the device refuses a frame "The video device refused a frame —
the picture is off" (`preview.device_refused`); while the program restarts the device by itself "Restarting
the video device: attempt {0} of {1}" (`preview.restarting`) — in the five catalogues. "Until a restart"
SHALL NOT be said of the program: the device is restarted, the program is not. The detached preview is the
same place, says the same words and offers the same button. The words SHALL be the last choice of the place's
one text of the centre: a Play's wait for its sound device is said first, and the words stand again when the
wait ends. The words SHALL NOT stand while a video device is on its way — Loading is the truth then — and
when an executor stands again they SHALL go and the frame SHALL be asked anew. The words SHALL ask for no
frame; the restart of the device is the one clock the place has — its attempts, then nothing ("The video
device is restarted without the program"). Nothing of this touches the export or the compose thread.
Why: the owner's C29 (kkt-26.12.20 M4: "c29: to write") — found-defects 1188 left the last frame on screen
after a loss, and an empty place that says why is the honest one. The words with no device at all are an
extension of his letter, by his rules 33 and 34 (a text says what the person cannot see; what stands still
says why). The button and the end of "until a restart" are his kkt-26.12.20 M8 ("why not let
the device be restarted?").

#### Scenario: A device lost in the middle of a session
- **WHEN** the executor that stood is lost (a compose answers DeviceLost) and a picture was shown before
- **THEN** the picture shown before is not drawn and its handles are forgotten; the place says "Restarting the video device: attempt 1 of 5" where Loading is written, with the button under it; no Loading and no scrim stand; no frame is asked; the notice is said once and the Performance line says "FX: GPU restarting: attempt 1 of 5"
- **PATH** a project plays → the device is lost: the picture goes, the preview's place says that the video device is being restarted, one notice says so → a device stands: the picture is back where the playhead stands → the device is lost again and stays lost: after the fifth attempt the place says "Video device lost — the picture is off" and the button stands
- **TEST** t4648 (`src/apps/kt-app/src/layout_tests.rs`), t185 and t3819 (`src/apps/kt-app/src/layout_tests.rs`: the notice once), t4666, t4667 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: No video device at all
- **WHEN** no executor stands and none is on its way
- **THEN** the place says "No video device — the picture and the render are off" where Loading is written, with no picture, no scrim, no ask and no clock, and the button under the words — it asks for nothing until it is pressed
- **PATH** a machine with no video device: the program starts → the preview's place says that there is no video device, with the button under the words → an edit → the same words, the program rests → the button: the program looks for a device again
- **TEST** t4649 (`src/apps/kt-app/src/idle_tests.rs`; its scene removes the executor itself, so it is red on the old code on any machine)

#### Scenario: No device, and a Play waiting for the sound device
- **WHEN** no video device stands and a Play waits for its sound device past its two seconds
- **THEN** one text stands in the centre: the sound device's wait; the words of the missing device do not stand on it, and when the wait ends they stand again
- **PATH** the place says there is no video device → Play while the sound device is slow to open: "Waiting for the sound device…" there, one text → the device opened: the words are back
- **TEST** t4649 (`src/apps/kt-app/src/idle_tests.rs`, its second scene)

#### Scenario: A device on its way
- **WHEN** the device is on its way (`gpu_building`: the engine is being built), at the start or during an attempt of a restart
- **THEN** the words do not stand: the frames are asked and Loading is the truth until the device stands (found-defects 990)
- **PATH** the program starts on a slow machine → "Loading" in the preview's place, no words of a lost device → the device stands → the picture
- **TEST** none of the harness: it has no window device (`egui_kittest` without its `wgpu` feature), so `gpu_building` cannot be set in a test; the words are drawn under the same `!compose` that keeps Loading in that state; t3634 (`src/apps/kt-app/src/ui_wait_tests.rs`) holds the ask before the device stands and after it

#### Scenario: A device that stands again
- **WHEN** an executor stands after the words stood
- **THEN** the words go, the frame is asked anew, and the picture is shown when it lands; the words do not come back
- **PATH** the words stand in the preview's place → a device stands → the words go; the place is empty, Loading if the frame is long, then the picture
- **TEST** t4650 (`src/apps/kt-app/src/idle_tests.rs`; the half with a picture does not run where no device stands and says so, failing there under `KT_REQUIRE_GPU=1`), t4615 (`src/apps/kt-app/src/idle_tests.rs`: its third scene)

#### Scenario: Rest after the words
- **WHEN** the words stand — with no device, and after a loss the program has given up on
- **THEN** nothing wakes the program: no clock and no retry — a rest past an hour with no edit, after an edit only the autosave's clock
- **PATH** the words stand in the preview's place → a minute passes: nothing changes, the program rests → an edit → the same words
- **TEST** t4651 (`src/apps/kt-app/src/idle_tests.rs`), t4667 (`src/apps/kt-app/src/idle_tests.rs`: after the fifth attempt)
- **NOTE** while the program restarts the device the place has one clock — the pause to the next attempt ("The video device is restarted without the program")

#### Scenario: The words at any size, in every language
- **WHEN** the words stand in each of the five languages, at the default size of the window, at its smallest (640 px), and with a portrait project
- **THEN** they are written in one line inside the project's canvas, centred; whole when they fit, cut with an ellipsis when the whole text is wider than the canvas; the button is under the words, inside the canvas too
- **PATH** the words stand → the window is made as small as it goes: the words are inside the preview's frame, cut with an ellipsis if long, the button under them → a double click on the preview: its own window says the same and offers the same button
- **TEST** t4652 (`src/apps/kt-app/src/layout_tests.rs`), t4671 (`src/apps/kt-app/src/layout_tests.rs`: the words of every state and the button), live `no_device_words.py` and `device_recovery.py` (`src/scripts/live/`, via `src/scripts/live-check.sh`)

### Requirement: The video device is restarted without the program
When the preview's executor is poisoned — the device is lost, it refuses a frame, a frame broke a rule
of the API — the program SHALL restart the video device by itself: the first attempt at once, then after
1 s, 2 s, 4 s and 8 s — five attempts. Each attempt SHALL build the preview's executor again (on the
display's device with the pipelines kept; on GL, on the preview's own device) and give it to the player,
which forgets the poison and asks the frame anew. An attempt that ends in a device that composes SHALL
bring the picture back where the playhead stands; nothing of the project, of the edit or of the caches
on disk SHALL be lost or rebuilt for it. After the fifth failed attempt the program SHALL give up: the
place and the notice say that the picture is off and the button "Restart the video device" stands; from
there the program rests until the button is pressed. Each attempt SHALL be a line in the journal, and
the first loss a block (telemetry, "A loss of a video device is one block in the journal and one event
of the trace"). The button SHALL stand in the notice of the loss and under the words of the place, with
no device at all as well as after a loss, and both SHALL be one body: a press starts the attempts anew,
at once. While an attempt runs the button SHALL be disabled and its hint SHALL say that the device is
being restarted. The button SHALL be reached by the keyboard and pressed by Enter. A device lost while
the program rests SHALL be noticed without a frame being asked (found-defects 1207): what the device
says reaches the player, the picture goes, and the restart begins.
Why: the owner's kkt-26.12.20 M8 — "why after C32 are we forced to restart the whole program? what kind of
nonsense.. why not let the device be restarted? do we have a bad architecture?". It is not: the player takes
a new executor at any time (`Player::set_video_gpu` forgets the poison and moves the epoch — t4650) and
`KtApp::init_video_gpu` can run at any frame; nobody ran it a second time. The numbers are the design's:
five attempts in about fifteen seconds cover a driver that needs a moment; longer pauses would keep a
device that does not work in front of the person for as long as she waits, and the button is there for
the rest.

#### Scenario: The device is lost and returns by itself
- **PATH** a project plays → the device is lost: the picture goes, the place says the device is being restarted, one notice says so → a device stands: the picture is back where the playhead stands, the words and the notice's line are gone, the project is as it was
- **TEST** t4666 (`src/apps/kt-app/src/idle_tests.rs`: the harness's builder answers a lost executor twice, then a whole one), live `device_recovery.py`, its first scene (`KT_VIDEO_DEVICE=lost-after=N`; the scenario is written by this change's apply, and its path is named there — design, D8)

#### Scenario: Five attempts, then the button
- **WHEN** every attempt ends in an executor that is lost again
- **THEN** the attempts come at once and after 1 s, 2 s, 4 s and 8 s; after the fifth the program gives up — the words of the place and the notice say the picture is off, the button stands, and the program rests (no clock) until the button is pressed; a press starts the attempts anew, at once
- **PATH** the device is lost and stays lost: the place counts the attempts → "Video device lost — the picture is off" and the button → a minute passes: nothing changes → the button is pressed: "Restarting the video device: attempt 1 of 5"
- **TEST** t4667 (`src/apps/kt-app/src/idle_tests.rs`: the clock and the rest — t4615's clocks read with the words on screen), t4668 (`src/apps/kt-app/src/idle_tests.rs`: the button — the place and the notice are one body; Tab reaches it and Enter presses it), live `device_recovery.py`, its second scene (`KT_VIDEO_DEVICE=lost-for=K`)

#### Scenario: The device is lost while the program rests
- **WHEN** the device is declared lost while no frame is asked
- **THEN** the picture goes and the place says the device is being restarted without any click, edit or play, and the first attempt begins by itself
- **PATH** the program rests on a picture → the device is lost: the picture goes, the words stand, the journal has the block → a device stands: the picture
- **TEST** t4669 (`src/apps/kt-app/src/idle_tests.rs`; the loss is declared by kt-gpu's test seam — a real loss cannot be made in a test)

#### Scenario: The source is said
- **WHEN** the loss is of each of the three kinds — the device lost, a readback that did not stand, a rule broken by a frame
- **THEN** the notice and the Performance line say which it was, in words, and the notice is said once for that loss
- **PATH** the device is reset by its driver → the notice and the Performance line say that the video device was lost → a frame cannot be read back → they say that a frame could not be read → a frame breaks a rule of the API → they say that it is the program's own error; in each the notice is said once, and the place counts the attempts under the same words
- **TEST** t4670 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: No video device, and the button
- **WHEN** there is no video device and the button is pressed
- **THEN** the program looks for a device again as at its start: a device that stands brings the picture; none — the bell says why again and the words stay
- **PATH** a machine with no video device: the preview's place says so and the button stands under the words → the button, or Tab to it and Enter: "Restarting the video device: attempt 1 of 5", the button is grey while it runs → a device stands: the picture comes and the words go; none: the bell says why again and the words stay
- **TEST** t4671 (`src/apps/kt-app/src/layout_tests.rs`, its button's scene)
