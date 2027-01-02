## ADDED Requirements

### Requirement: The loudness readout says what it is and opens the Loudness panel
The meters column SHALL show, under the peak meters, the integrated loudness and true peak of the program output
coloured against the project's target, then the monitor's own row (mute, the listening fader) drawn apart from it. A click
on the readout SHALL open the Loudness panel (a dockable panel) holding the live meter with Reset and its span, the
target, the scope, the "Auto-level loudness" switch and "Level again" with the count of what is new or changed since, the program stage (on/off,
its computed gain and the person's trim, what it measured over what, "Use this play"), the tracks with their aim and their
stage's computed part, and the selected events with "Level again", "Remove my correction" and "Leveled by the program".
The event and track menus SHALL carry the same items (the revision of 2026-12-09 replaced "Match loudness…" and "Clear
match").
Why: the owner, z10 (H26) and H29: the "Program" row said nothing until pressed, and the mute above it read as one control
with it. program-loudness-levels D6.

#### Scenario: Measure, match a track, use a play, render normalized
- **WHEN** the person opens the Loudness panel from the readout, sets the music track's aim to Music and levels the project, plays the project through, uses that play for the program stage, and renders with normalization to the project target
- **THEN** the music events are leveled in one step and the track row shows its aim; the program stage shows the play's measurement over the project; the render report names the normalization's gain
- **PATH** play the project → the readout under the meters shows "−19.4 LUFS · −0.6 dBTP" in amber → click it → the Loudness panel docks beside the meters with the live meter → in Tracks, the Music row's aim → "Music (−8)" → check "Auto-level loudness" → the row shows "aim −8", the music events' chips "≈−22" → press Play at 0:00 and let it play to the end → "Use the measurement of this play" lights → click it → Program stage shows "+5.4 dB, measured over the project just now" → Render… → Sound → Normalize: "Project target (−14 LUFS)" → Render → the report reads "render normalization: +0.1 dB to −14.0 LUFS"
- **TEST** t4508 (`src/apps/kt-app/src/program_tests.rs`); a live scenario with screenshots is written with the panel

### Requirement: A measuring job says why it waits
The material-analysis window SHALL show each job's bar, and while the scheduler holds a job it SHALL say why: the play's
pressure ("Waiting while the play needs the machine: it goes on after") or a render ("Paused while the render runs: it
goes on when the render ends"); a play that keeps up holds nothing and SHALL say nothing (background-during-play D3).
While a play of the job's scope runs it SHALL say that playing it through measures it too.
Why: the owner, z10 (H27, H28): no bar, and the analysis waited for the play to stop with nothing saying so.
program-loudness-levels D5.

#### Scenario: Play during "Match the program"
- **WHEN** "Match the program" runs, Play is pressed and the play falls short of time, then keeps up again, then a render starts after the play stops
- **THEN** the window shows its bar and the play-measures-it line; under the play's pressure "Waiting while the play needs the machine: it goes on after"; the pressure gone, the waiting words go while the play goes on (said exactly while the pressure is up); then "Paused while the render runs"
- **PATH** click the readout → Loudness panel → Program stage → "Match the program" → the analysis window shows a bar → press Space → "Playing it through to the end measures it too" under the bar → the play falls short of time: "Waiting while the play needs the machine: it goes on after" → it keeps up: the words go, the bar moves on → press Space → a render runs: "Paused while the render runs"
- **TEST** t4506 (`src/apps/kt-app/src/program_tests.rs`)

#### Scenario: The waiting analysis window shows its bar and line
- **WHEN** "Match the program" waits for a play, the analysis window having stood shorter in an earlier opening
- **THEN** the window's bar and the line saying the play measures it too are both in view, not a title and Cancel over a body fitted to nothing
- **PATH** press Space → click the readout → "Match the program" while the play is short of time → the analysis window at the bottom right shows the bar "Waiting while the play needs the machine: it goes on after" and under it "Playing it through to the end measures it too", then Cancel
- **TEST** t4510 (`src/apps/kt-app/src/program_tests.rs`); live `loudness_meter` reads the bar's seen height

### Requirement: A window first stands clear of the menu bar
Every window of the registry SHALL first appear clear of the menu bar: a site's anchor is its first place, and a window
with no place of its own first stands under the menu bar. The Loudness panel first stands left of the meters column it opens
from, over the preview's right side, leaving the timeline free.
Why: spec-features' B1 of program-loudness-levels: the panel opened with its title over File/Edit/View/Help and the whole
bin hidden (UI checklist 15 and 30); the walk found 13 more windows standing there.

#### Scenario: Every window clears the menu bar
- **WHEN** each window of the registry is opened in a fresh program
- **THEN** its first rectangle does not meet the rectangle of File/Edit/View/Help
- **PATH** click the readout under the meters → the Loudness panel opens beside the meters column → File in the menu bar above still opens its menu; the same for every other window
- **TEST** t4509 (`src/apps/kt-app/src/window_fill_tests.rs`)

#### Scenario: A bar's text fits its bar
- **WHEN** an analysis waits in the 260-point analysis window, or the FFmpeg download or the render's measuring shows its bar, in each of the five languages
- **THEN** what holds the analysis stands under its bar, wrapped and whole; a bar's own text is one row within the bar, cut with an ellipsis, never mid-word by the bar's edge
- **PATH** Space → click the readout → "Match the program" while the play is short of time → the analysis window: "0%" on the bar, "Waiting while the play needs the machine: it goes on after" wrapped under it, whole
- **TEST** t4511 (`src/apps/kt-app/src/program_tests.rs`)

### Requirement: A leveled event shows both parts of its level and edits only the person's
On a leveled audio event the level line SHALL stand at the heard level with a tick at the computed level; dragging it
SHALL edit only the person's part. The event's chip SHALL say the aim ("≈−14") and the person's correction when not zero
("≈−14 +2"), amber with a dot when stale; its hover SHALL name both parts and their sum. The menu SHALL offer "Level
loudness", "Remove my correction" and the check item "Leveled by the program". The Loudness panel SHALL count what is not
leveled or changed since beside the "Auto-level loudness" switch and its "Level again"; while the switch is off, "Level
again" and the menu items SHALL be greyed with a hover naming the switch. None of this SHALL draw or work at rest: the chips, the
ticks and the count are laid out once per model revision.
Why: the owner, kkt-26.12.09 K4: the program sets the levels and he corrects them; a correction must be seen as his and
kept apart. program-loudness-levels D14; the rest cost, the owner's rule of 2026-11-07.

#### Scenario: Correct a leveled event and see both parts
- **WHEN** the project is leveled, the person drags one event's level line up 2 dB, hovers it, then picks "Remove my correction"
- **THEN** the chip reads "≈−14 +2", the hover "Leveled −6.2 dB by the program, +2.0 dB yours: −4.2 dB heard"; after the removal the chip reads "≈−14" and the line stands on its tick; the person's field went +2.0 then 0, the computed part never moved
- **PATH** click the readout under the meters → the Loudness panel shows "Auto-level loudness" unchecked and "Level again" greyed → check "Auto-level loudness" → the analysis window's bar runs → the count reads "everything is leveled" and the events show "≈−14" → drag one event's level line up → its chip reads "≈−14 +2" → hover it → the hover names both parts → right-click it → "Remove my correction" → the line goes back to its tick and the chip to "≈−14"
- **TEST** t4548 (`src/apps/kt-app/src/program_tests.rs`); live `loudness_levels` (to be written with it)

#### Scenario: The panel's count costs nothing at rest
- **WHEN** the heavy showcase is leveled, paused, the Loudness panel open, and the mouse moves over it and over the timeline
- **THEN** no analysis work runs and the count and chips request no repaint of their own
- **PATH** level the showcase → pause → the Loudness panel open beside the meters reads "everything is leveled" → move the mouse over the panel and the timeline → nothing on screen changes but the hover
- **TEST** t4549 (`src/apps/kt-app/src/program_tests.rs`); live `idle` on the heavy showcase

## MODIFIED Requirements

### Requirement: The loudness target is the project's, and matching is reached where the person stands
Project settings SHALL hold the loudness target (a standard or a number) and the ceiling; "Match the program" SHALL be
on the program stage in the meters column, which shows its gain, the limiter's light and the measured value or "changed
since measured"; the render report SHALL judge against the project's target. The events' and tracks' levels are reached
by the "Auto-level loudness" switch (the revision of 2026-12-09); the "Match loudness…" window on selected events and a
track header, the track row's "Match…" and "Clear match" are REMOVED by the owner's K5 (kkt-26.12.09 line 18, "Remove
the old"), with t4502, t4503, t4503b and t4503c.
Why: the owner, B6 and T14; K4 and K5 of 2026-12-09.

#### Scenario: Set the target, match the dialogue, match the program
<!-- the name is kept for the archive; since the owner's K5 no dialogue is matched by a window: the switch levels it -->
- **WHEN** the person sets Streaming in Project settings, presses "Match the program" and renders
- **THEN** the program stage shows its gain and what was measured, and one Undo takes it away; the render report reads "Sound — 0 outside the norm" against −14 LUFS; no "Match loudness…" is offered in the event or track menus
- **PATH** File → Project settings → Audio → Loudness → pick "Streaming (−14 LUFS)" → Apply → click the program row under the meters → "Match the program" → after the bar fills the row shows the gain → Render → the result reads "Sound — 0 outside the norm"
- **TEST** t3922 (`src/apps/kt-app/src/program_tests.rs`), live `render_norms` (`src/scripts/live/render_norms.py`)

#### Scenario: An edit marks the program as changed
- **WHEN** after matching the program an event's level is raised
- **THEN** the program stage shows "changed since measured" until "Match the program" is pressed again
- **PATH** raise a music event's level line → the program stage under the meters shows "changed since measured" → click it → "Match the program" → the mark goes
- **TEST** t3923 (`src/apps/kt-app/src/program_tests.rs`), live `render_norms`
