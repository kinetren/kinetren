## ADDED Requirements

### Requirement: A saved frame is the export's frame
Saving a frame SHALL render it by the export's own video pass as a one-frame range at the target size
(the shown version, frame format or composition, full size by default), on the export's device, with
the export's rule that an incomplete frame is composed again; with no video device it SHALL be refused
with the export's words and no file SHALL be written. The picture SHALL be PNG or JPEG chosen by the
file's extension, encoded with fixed settings and no time or date inside, so the same frame gives the
same bytes on every run.
Why: F-EXP-011 — every other editor's frame grab once came out at the preview's size; invariants 7 and
11 hold for a still as for a render.

#### Scenario: The still equals the render's frame
- **WHEN** a frame at 3.4 s of a project with a generator, an effect and a missing source is saved at full size and at 1280×720, and the export's video pass renders the same tick at the same sizes on the same device
- **THEN** the still's pixels equal the export's frame byte for byte at both sizes; the missing source is its placeholder in both; with no device the still is refused with the export's error and nothing is written
- **TEST** t4350 (`src/libs/kt-engine/tests/still.rs`)

#### Scenario: The bytes are deterministic and carry no clock
- **WHEN** the same still is encoded twice as PNG and as JPEG, and the PNG is decoded
- **THEN** each pair of files is byte-identical; the PNG has no `tIME` or text chunk and decodes to the still's pixels exactly; the JPEG has no EXIF block
- **TEST** t4351 (`src/libs/kt-engine/tests/still.rs`)

### Requirement: kt-cli saves a frame
`kt-cli frame <project.kt> <time_s> <out.png|.jpg> [--size WxH] [--format NAME] [--version NAME]
[--force]` SHALL save the frame at that time as the program does; a size of other proportions than the
target SHALL exit 2 pointing at `--format`; an existing output without `--force` SHALL exit 2 naming the
flag and leave the file intact; no device SHALL exit 1 with the export's words.
Why: the headless interface of the same engine (export capability, t387 rule).

#### Scenario: A frame from the command line
- **WHEN** `kt-cli frame demo.kt 3.4 cover.png`, then the same again, then with `--force`, then `--size 1000x1000`
- **THEN** `cover.png` at the project's size is written and its size printed; the second run exits 2 naming `--force` and the file is unchanged; `--force` rewrites the same bytes atomically; the square size exits 2 pointing at `--format`
- **TEST** t4355 (`src/apps/kt-cli/tests/cli.rs`)

### Requirement: A saved frame is named like a render and asks before replacing
The default name SHALL be `kt-<project>[-<version>][-<format>][-<marker>]-<HH>h<MM>m<SS>s<FF>f.<ext>`,
the version only when not the main one, the format only when not the master, the marker the named point
marker at that frame or else the innermost named range marker containing it; an existing file SHALL be
asked about with the render's question (name, size, date; Replace / Choose another name) and nothing
SHALL be written before Replace; a failure SHALL leave no file and no temporary file.
Why: the render's name and overwrite rules (t201, t958) — a cover is a deliverable paired with the render.

#### Scenario: Name and overwrite
- **WHEN** project `demo`, version Short, range marker `hook` 2–5 s, the frame at 3 s 12 frames is saved; then saved again onto the same path, answered Choose another name, then Replace; then saved with the device removed
- **THEN** the name is `kt-demo-Short-hook-00h00m03s12f.png`; the second save asks and the file is unchanged until Replace; the device-less save leaves no file and the hint says why in the error style
- **PATH** right click the preview → Save frame as image ▸ Full size → the save dialog offers `kt-demo-Short-hook-00h00m03s12f.png` → Save → the hint "Saved … 1080×1920" → again → the same name → the question "already exists (…) Replace it?" → Choose another name → the dialog again → Replace → the hint "Saved"
- **TEST** t4352, t4354, t4359, t4359b (`src/apps/kt-app/src/save_frame_tests.rs`), live `save_frame`

### Requirement: The saved frame is the one shown, and nothing runs before the press
The frame saved SHALL be of what the preview shows — the current version, the frame format chosen, or the
composition entered at its own raster and time — at the frame the preview displays, also while playing;
before the press nothing SHALL be opened or run, and after the save its sources SHALL be closed.
Why: what you see is what you save; the owner's rule that the program at rest costs nothing.

#### Scenario: Inside a composition, while playing, at rest
- **WHEN** a 1080×1080 composition is entered and the frame saved; playback runs and the frame is saved mid-play; then the program rests
- **THEN** the first picture is 1080×1080 of the composition's own moment; the second is the frame displayed at the press; at rest after both saves no source is open and no work counter moves
- **PATH** double click the composition → the preview shows it → right click the preview → Save frame as image ▸ Full size (1080×1080) → Save → Space → Ctrl+Shift+E while it plays → Save → Space → rest
- **TEST** t4356, t4357 (`src/apps/kt-app/src/save_frame_tests.rs`)

### Requirement: A frame saved into the bin may follow the edit
"Save frame as image" SHALL offer to put the frame into the bin as a still card that remembers the moment and the target it
came from; the card's sync SHALL be Off (the classic still, the default), Automatic or By hand; by hand, a changed moment SHALL
mark the card and offer "Update the frame"; automatic, the update SHALL run at rest only; the change SHALL be known from the
moment's content key without composing a frame; a still placed inside the moment it captures SHALL NOT follow it while it stands
there — its sync kept, By hand and Automatic offered disabled — and SHALL say why. An update SHALL write a new file named by the
moment's key: by hand it is one undo step naming the new file, an undo names the old one, which stays; an automatic update SHALL
stay out of the person's undo history; an update that fails SHALL NOT be tried again at rest for the same moment, and the card
SHALL say why.
Where nothing covers the frame it SHALL be black, as in a render.
Why: the owner, 2026-11-30 (`kkt-26.11.30.txt` lines 25–26): a synced still beside the classic one, "only without piling up in the ui";
"Black, as in the render".

#### Scenario: Classic, by hand, automatic
- **WHEN** three cards are saved from one moment with sync Off, By hand and Automatic, then the title at that moment is edited, the program rests, and the hand card is updated
- **THEN** the Off card keeps its picture; the hand card is marked changed until "Update the frame" renders the new picture in one undo step; the automatic card has the new picture after the rest with no click; no frame was composed before the rest
- **PATH** right click the preview → Save frame as image ▸ Into the bin → a still card appears → right click the card → Sync › By hand → change the title at that moment → the card shows the "changed" mark → right click → Update the frame → the card shows the new title
- **TEST** t4392, t4392b (`src/apps/kt-app/src/save_frame_tests.rs`), t4392d (`src/apps/kt-app/src/thumbs.rs`), t4393 (`src/libs/kt-engine/tests/still.rs`), live `save_frame`

#### Scenario: A still inside its own moment
- **WHEN** a synced card is placed on the timeline at the moment it captures
- **THEN** it does not update while it stands there, its sync is kept with By hand and Automatic offered disabled, and the card says the frame stands inside its own moment
- **TEST** t4394 (`src/libs/kt-engine/tests/still.rs`), t4394b (`src/libs/kt-otio/tests/convert.rs`), t4394c (`src/apps/kt-app/src/save_frame_tests.rs`)

#### Scenario: The old pictures of updated stills are collected
- **WHEN** this session's updates wrote three keyed pictures of a still (the card names the second, an undo step the first, nothing the third), the folder also holds a keyed picture another project or an earlier session wrote, an automatic update is running and has written its picture, and the project is saved; then the update lands and the project is saved again
- **THEN** after the first save only the third picture is gone; the card's first picture, the two the document and its history name, the other project's, the running update's and a person's own file stay; after the second save the landed update's picture and the other project's still stay; at a clean exit this session's pictures the document does not name go too, and with unsaved work nothing is collected (spec-features' A6, B1, B2)
- **TEST** t4392e (`src/apps/kt-app/src/save_frame_tests.rs`)
