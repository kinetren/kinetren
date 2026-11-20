## Purpose

Several cuts of one video in one project — the main version and, for example, a Short — sharing
material, compositions and voice scripts; what follows between them is decided per piece; one history.

## ADDED Requirements

### Requirement: A version is a full edit swapped in at the root
A project SHALL hold a main version at the root and any number of further versions, each with its own
events, transitions, morpher layers, cameras, tracks, markers, areas, length, raster, frame formats,
length limit, region and viewport; media, compositions, generators and voice scripts SHALL belong to the
document. Standing in a version SHALL be made by exchanging the root's edit with the version's, so every
command edits the version stood in; the document handed to the file SHALL always hold the main version at
the root; switching to a version and back SHALL leave the document byte for byte as it was.
Why: the swap technique of compositions (R.50) — commands never learn about versions; the owner's
pair of a short reel and an extended version from one project.

#### Scenario: Switching is an identity
- **WHEN** a project with a main version and a version "Short" (its own raster 1080×1920, markers and region) is switched to Short, edited, switched back, and then switched to Short and back with no edit
- **THEN** the edit landed in Short only; the document's text holds the main version at the root and Short in `versions`; the second round trip leaves the document's bytes unchanged; inside Short the raster read by the plan is 1080×1920
- **TEST** t4160 (`src/libs/kt-model/tests/versions.rs`)

### Requirement: Every whole-document question walks every container
Fresh ids, the count of a composition's placements, the media-in-use guard, "Remove unused reels" and
id uniqueness SHALL be answered over the root, every version and every reel through one walker; no
reference (transition ends, morpher targets, link groups, parameter links) SHALL cross a version's
boundary; a structure test SHALL refuse to compile until a new root field is decided for reels and
versions.
Why: R.50 — a count "by the root" issued an id that collided inside a reel and the gesture silently
did not happen; a reel placed only in the Short must not be removed as unused.

#### Scenario: A reel used only by the Short survives, ids stay unique
- **WHEN** a composition is placed only in Short, "Remove unused reels" is run from the main version, a new event is added in the main version, and a file used only in Short is removed from the bin
- **THEN** the composition stays; the new event's id is above every id in every version; the media removal is refused naming the version that uses it; a scanning guard finds no walk over reels outside the walker
- **TEST** t4161 (`src/libs/kt-model/tests/versions.rs`)

#### Scenario: A new root field is decided for reels and versions
- **WHEN** the structure test destructures the project, a reel and a version exhaustively
- **THEN** it compiles only when every root field is either swapped with a version, swapped with a reel, or declared the document's
- **TEST** t4162 (`src/libs/kt-model/tests/nest.rs`)

### Requirement: One history remembers the version
Every undo step SHALL remember the version (and the composition and bands) it was made in; undo and redo
SHALL return to that place; switching versions SHALL NOT be a step; an operation that touches two
versions SHALL be one step.
Why: the reel rule one level up — without the context Ctrl+Z would undo an edit nobody sees.

#### Scenario: Undo goes back to the Short
- **WHEN** an event is trimmed in Short, the person switches to the main version, and presses Ctrl+Z
- **THEN** the program stands in Short again and the trim is undone; the main version is untouched; the switch itself added no step
- **TEST** t4163 (`src/libs/kt-model/tests/versions.rs`)

### Requirement: The link between versions is per piece
An event placed on a version's timeline SHALL belong to that version; a composition placed in two
versions SHALL be one composition whose inner edits show in both; a voice sentence named by two versions
SHALL be one sentence, re-spoken once for both. Breaking a link SHALL use the existing "Unlink this copy"
of compositions or "Make this sentence its own" of the voice.
Why: Q1 (a); every editor makes a Short as a copy, and the only link the market keeps is the nested
piece (FCP's snapshot exists because of it, F-PRJ-001 trick 2).

#### Scenario: A shared piece follows, a copy does not
- **WHEN** a title event is copied into Short and another title lives in a composition placed in both versions; both titles' texts are changed in the main version; both versions are rendered at the title's moment
- **THEN** the shared title shows the new text in both renders; the copied title is new in the main version and old in Short
- **TEST** t4164 (`src/libs/kt-engine/tests/versions_render.rs`)

### Requirement: Send to version is one step by the one selection rule
"Send to version" SHALL copy a selection into another version by the one rule of what travels with a
selection, at the target's playhead on the same rows by rank, creating needed tracks explicitly; "as
shared piece" SHALL collapse the selection into a composition placed in both, the source version
rendering byte for byte as before; either SHALL be one undo step whose context is the target.
Why: one rule for copy, paste and collapse (R.35/R.55); the CapCut/Descript "clips from a long video"
gesture, without losing the link the person asks for.

#### Scenario: Send as copy and as shared piece
- **WHEN** a selection of a video event, its linked audio, a transition and a range marker is sent to Short as a copy, then another selection is sent as shared piece, then undo twice
- **THEN** Short holds the copies with fresh ids and the marker; the second send left the main version's render identical and placed one instance in Short; each undo returned to Short and removed one send
- **TEST** t4165 (`src/libs/kt-model/tests/versions.rs`)

### Requirement: A version may carry a length limit
A version SHALL carry an optional length limit set by the person; the ruler SHALL mark it, the render
list SHALL show a longer version in the error style with the excess; nothing SHALL be cut or refused by
the limit.
Why: a Short over the platform's limit silently becomes an ordinary video; rule 20 — nothing is cut by
itself.

#### Scenario: The limit is marked, not enforced
- **WHEN** Short has a 60 s limit and is 63 s long; the render list is opened
- **THEN** a mark at 60 s on the ruler; Short's row shows "3 s over the limit" in the error style; the render of Short is 63 s
- **PATH** click the crumb "Short" on the title row → Length limit ▸ 60 s → a red tick at 1:00 on the ruler → File → Render… → the row "Short" reads "3 s over the limit" in red → Render → a 63 s file
- **TEST** t4173 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A version has its own frame size; the project's time is one
Standing in a version, the project settings' frame size SHALL edit the version's raster and say so; the
frame rate and sound SHALL stay the project's; events SHALL conform to the version's raster by the
project's conform rule.
Why: a Short is 9:16 while the extended version is 16:9; one time grid keeps shared pieces identical.

#### Scenario: The Short's frame size
- **WHEN** in Short the frame size is set to 1080×1920 in the project settings, the person switches to the main version
- **THEN** the main version keeps 1920×1080; Short's events fill the vertical by the conform rule; the fps field is the same in both and labelled as the project's
- **PATH** click the crumb "Short" → File → Project settings → the field "Frame size of Short" → 1080×1920 → the preview turns vertical, the shots fill it → click the crumb → Main → the preview is 16:9 again; the frame-rate field reads the same in both
- **TEST** t4178 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Shared voice sentences are re-spoken once for every version
When a sentence named by voice events in several versions is re-spoken, every event naming it in every
version SHALL take the new take and length in the same undo step, each version's voice track rippling by
its own rule.
Why: `speech-voiceover` D11 — the two cuts say one script; a re-worded sentence is one fix.

#### Scenario: One sentence, two cuts
- **WHEN** a sentence named in the main version and in Short is re-worded in Short and its new take is longer
- **THEN** both versions' voice events carry the new take; in each version the later voice events of that voice track moved by the difference; one undo restores both
- **TEST** t4175 (`src/libs/kt-model/tests/versions.rs`)

### Requirement: A version at rest costs nothing
A version not shown SHALL order no prefetch, no composition previews and no build; a switch SHALL cost
one build and one composite of the shown moment.
Why: the owner's rule "the program at rest costs nothing, and this is tested".

#### Scenario: Two versions at rest
- **WHEN** a project with heavy effects in two versions and a shared composition is paused, the mouse moves over the version crumb, the person switches and switches back, then rests
- **THEN** the work counters show one build per switch and nothing at rest; no order for the hidden version's events
- **PATH** open the two-version fixture → pause → move the mouse over the crumb "Main" → click it → Short → the preview shows Short's frame → click the crumb → Main → rest; the performance panel shows no work
- **TEST** t4176 (`src/apps/kt-app/src/idle_tests.rs`)
