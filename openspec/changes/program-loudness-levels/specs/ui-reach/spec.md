## ADDED Requirements

### Requirement: The loudness readout says what it is and opens the Loudness panel
The meters column SHALL show, under the peak meters, the integrated loudness and true peak of the program output
coloured against the project's target, then the monitor's own row (mute, the listening fader) drawn apart from it. A click
on the readout SHALL open the Loudness panel (a dockable panel) holding the live meter with Reset and its span, the
target, the scope, the program stage (on/off, gain, what it measured over what, "Match the program", "Use this
play"), the tracks with their match, and the selected events with "Match loudness…" and "Clear match". The event and
track menus SHALL keep "Match loudness…" and gain "Clear match".
Why: the owner, з10 (H26) and H29: the "Program" row said nothing until pressed, and the mute above it read as one control
with it. program-loudness-levels D6.

#### Scenario: Measure, match a track, use a play, render normalized
- **WHEN** the person opens the Loudness panel from the readout, matches the music track to Music, plays the project through, uses that play for the program stage, and renders with normalization to the project target
- **THEN** the track's gain moves in one step and its row shows its mark; the program stage shows the play's measurement over the project; the render report names the normalization's gain
- **PATH** play the project → the readout under the meters shows "−19.4 LUFS · −0.6 dBTP" in amber → click it → the Loudness panel docks beside the meters with the live meter → in Tracks, the Music row → Match → pick "Music" → Match → the row shows "≈−22" → press Play at 0:00 and let it play to the end → "Use the measurement of this play" lights → click it → Program stage shows "+5.4 dB, measured over the project just now" → Render… → Sound → Normalize: "Project target (−14 LUFS)" → Render → the report reads "render normalization: +0.1 dB to −14.0 LUFS"
- **TEST** t4508 (`src/apps/kt-app/src/program_tests.rs`); a live scenario with screenshots is written with the panel

### Requirement: A measuring job says why it waits
The material-analysis window SHALL show each job's bar, and while the scheduler holds a job it SHALL say why from the
pause reason ("Waiting: playback is running", "Waiting: a render is running"); while a play of the job's scope runs it
SHALL say that playing it through measures it too.
Why: the owner, з10 (H27, H28): no bar, and the analysis waited for the play to stop with nothing saying so.
program-loudness-levels D5.

#### Scenario: Play during "Match the program"
- **WHEN** "Match the program" runs, Play is pressed, then a render starts after the play stops
- **THEN** the window shows its bar, then "Waiting: playback is running" and the play-measures-it line, then "Waiting: a render is running"
- **PATH** click the readout → Loudness panel → Program stage → "Match the program" → the analysis window shows a bar → press Space → the window reads "Waiting: playback is running — playing it through to the end measures it too" → press Space → the bar moves again
- **TEST** t4506 (`src/apps/kt-app/src/program_tests.rs`)

#### Scenario: The waiting analysis window shows its bar and line
- **WHEN** "Match the program" waits for a play, the analysis window having stood shorter in an earlier opening
- **THEN** the window's bar and the line saying the play measures it too are both in view, not a title and Cancel over a body fitted to nothing
- **PATH** press Space → click the readout → "Match the program" → the analysis window at the bottom right shows the bar "Paused while the project plays" and under it "Playing it through to the end measures it too", then Cancel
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
- **PATH** Space → click the readout → "Match the program" → the analysis window: "0%" on the bar, "Paused while the project plays: it goes on when you stop" wrapped under it, whole
- **TEST** t4511 (`src/apps/kt-app/src/program_tests.rs`)
