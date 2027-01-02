## ADDED Requirements

### Requirement: Every window moves by its title
Every window of the registry SHALL move when its title is dragged; a place the program gives a window SHALL be where it
first appears, never a pin.
Why: the owner, kkt-26.12.05 line 19 (H15): "the rendersettings window is immovable.. I cannot look at the compliance markers".

#### Scenario: The render settings window moves off the markers
- **WHEN** each registry window is opened and dragged by its title toward the screen's middle
- **THEN** each moved at least half the way (egui keeps a window inside the screen); none stayed in place
- **PATH** File › Render… → drag the settings window by its title to the side → it moves, the compliance markers on the timeline show beside it
- **TEST** t3754 (`src/apps/kt-app/src/window_fill_tests.rs`)

### Requirement: A control stays as narrow as its column and lists every step
The persistent cache switch SHALL stay at the width of its neighbouring combos at every choice in every catalog, and its
list SHALL offer every step the preview offers (Auto, 1/2, 1/4, 1/8, 1/16, Off).
Why: the owner, kkt-26.12.05 line 18 (H14): "As in the preview - TOO long … why are there so few items there? like why is there no 1/16
for what reason?".

#### Scenario: The cache switch at every choice
- **WHEN** each choice is set in each of the five catalogs; the list is opened and 1/16 picked
- **THEN** the switch is never wider than egui's combo width; the list has the six choices; 1/16 is taken
- **PATH** the switch beside the preview quality → it reads Auto → its list: Auto, 1/2, 1/4, 1/8, 1/16, Off → 1/16 → it reads 1/16
- **TEST** t3755 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `persistent_cache`

### Requirement: A background analysis says its progress and what holds it
The analysis window and the program loudness window SHALL show the running analysis's percentage on its bar and, while the
analysis lane is paused (the project plays, a render runs), say on the bar what holds it and that it goes on after.
Why: the owner, kkt-26.12.05 lines 36–37 (H27): "in the material analysis window - no progress bar at all… the analysis will not finish
until I stop the playback... and I am not even told about it".

#### Scenario: Playing holds the analysis, and the window says so
<!-- the name is kept; since background-during-play (archived 2026-12-09) a play no longer holds an analysis, its pressure does -->
- **WHEN** an analysis reports 40 %, then the project plays; then the play's pressure is up; then it drops
- **THEN** the bar reads 40 % and keeps moving while the project plays, with no waiting words; under the pressure it adds that the analysis waits while the play needs the machine; when the pressure drops the words go
- **PATH** Program loudness › Measure → the analysis window: a bar with its percentage → Space → the bar moves on → the play falls short of time → the bar says it waits while the play needs the machine → the play keeps up again → the words go and the bar moves
- **TEST** t3756 (`src/apps/kt-app/src/reach_tests.rs`, rewritten by background-during-play), t4536 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: The render's findings are its range's, and none is a dead end
The render window SHALL list the edit's findings within the range the render covers and say that they are the edit's
before a render; each finding SHALL offer Ignore (not shown again in this project, its marker removed); the list and a
compliance marker's menu SHALL offer Clear markers, and the marker's menu Resolve.
Why: the owner, kkt-26.12.05 lines 20–21 (H16, H17): "I did no render of the project yet compliance already shows… outside the
render region", "the compliance markers can all be marked.. but they cannot all be removed.. they cannot be resolved or put into ignore".

#### Scenario: A gap outside the region, ignored and cleared
- **WHEN** a gap stands at 4–18 s and the region is 0–3 s; then the whole project is chosen; Mark all, Clear markers, Mark
  all, Ignore, Resolve
- **THEN** nothing is listed for the region; the whole project lists the gap; Clear markers leaves no compliance marker;
  an ignored finding and its marker go; a resolved one goes and is remembered for the project
- **PATH** File › Render… → Compliance: nothing found, the line says the edit within the render's range → Whole project →
  the gap → Mark all → Clear markers → Mark → right click the marker → Resolve
- **TEST** t3757 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `compliance`

### Requirement: Esc undoes the newest state first
Esc SHALL clear a region or a selection made after the window on top opened before it closes that window; one made
before stays until the window is closed.
Why: the owner, kkt-26.12.05 line 41 (H32): "I open the fx window, select a region, and esc does not close the window but after all
clears the region".

#### Scenario: The region made after the window goes first
- **WHEN** the effects window opens, then a region is set, then Esc twice; again with the region first
- **THEN** the first Esc clears the region and keeps the window, the second closes it; with the region first the window
  closes first
- **PATH** double-click an event → the effects window → drag a region on the ruler → Esc: the region goes → Esc: the window closes
- **TEST** t3758 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: A text says what the person cannot see, a button what it does
No always-shown text SHALL state what the person sees anyway or a plan of the program's; the empty media bin SHALL say
what to do inside a place of its own; the program stage's button SHALL name its quantity before it is pressed; a bin
group SHALL move by its frame alone.
Why: the owner, kkt-26.12.05 line 38 (H29): "the text that the guide is in English… empty - drop media files on the window
make it normal… grouped media moved only by the frame… the Program button… unclear what it does".

#### Scenario: The empty bin, the LUFS button and the group's frame
- **WHEN** a new project opens; then a file's card is grouped, the card is dragged, then the frame
- **THEN** no catalog text carries a self-evident or plan phrase; the bin's words stand centred inside its dashed place;
  the button under the meters reads "LUFS…"; the card's drag leaves the group, the frame's drag moves it with its card
- **PATH** a new project, the welcome window closed: the bin is a dashed place with a video icon and "empty — drop media
  files on the window" centred in it → a file's card › right click › Group, Enter: a frame around the card → drag the
  card down: it stays, and the status line says in red that a group moves by its frame → drag the frame down: the frame
  and the card move together; dragged past the top-left, the group stops there whole
  → under the meters "LUFS…" → its window turns the stage on: the button reads "LUFS" over "+x.x dB"
- **TEST** t3759 (`src/apps/kt-app/src/reach_tests.rs`), t99 (`src/apps/kt-app/src/layout_tests.rs`), live `bin_group_frame`

### Requirement: The Guide's search ranks by words, marks them, and finds inside a page
The Guide's search SHALL find sections holding every word of the query (two characters at least), ranked by weight (a
word in the heading, the whole phrase, the section a found index entry opens; the version history at half), each with
a line of its text; the words SHALL be marked in the list and on the page a result opens, and the page's own find
field SHALL count them and go to the next and previous match.
Why: the owner, kkt-26.12.05 line 4 (H1): "search in the guide gives garbage, no word highlighting, no search inside documents".

#### Scenario: "loop" in the Guide
- **WHEN** "loop" is typed in the Guide's search, its first result clicked, "region" typed in the page's find field and
  Enter pressed; then "zzqx" searched
- **THEN** "Markers and the region" comes first with a line of its text, "loop" marked; the Timeline page opens with it
  marked and the find field counting it; Enter goes to the second match of "region" and the count follows; "zzqx" says
  nothing was found; one letter lists no section
- **PATH** Help › Guide → type "loop": "Markers and the region" first, a line of its text under it, "loop" marked → click
  it: the Timeline page at that section, "loop" marked, the find field above the page reads "loop" and "1 of 1" → type
  "region" there, Enter: "2 of 5", the page at the second match → search "zzqx": "Nothing found: try another word"
- **TEST** t3760 (`src/apps/kt-app/src/reach_tests.rs`), live `welcome`
