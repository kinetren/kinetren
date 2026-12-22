# Spec Delta

## MODIFIED Requirements

### Requirement: One hint; an impossible action is an error; there are no layers over the interface
The hint's place SHALL be one — the bottom right of the status line, priority hover → mode
→ message → standby line; there MUST NOT be pop-up tooltips or teaching overlays (`tooltip_delay` is blocking). A refused gesture SHALL be shown in an error style,
overriding the hover: the obstacle is highlighted, and if it is outside the view the
side and the distance are named, and at the edge of the strip a red arrow. A grey hover means "here is what can be done", not
"it cannot be done".
A file that does not open at the gesture of adding SHALL be shown by its cause, where the person
looks: a path that names no file, a file that is not read as media, and a system without FFmpeg are
errors — in the status line, in the error style, in the log as a refusal — and nothing is added; a file
that is media and whose codec the loaded FFmpeg lacks lands where it was dropped, as long as the file, as a
placeholder whose plate says why, and a warning stands in the bell for as long as the placeholder
stands (media-index, "A missing source is a placeholder"). The words SHALL be the catalogues' in the
five languages and SHALL name the codec; a raw error string MUST NOT be shown.
Why: the owner's decision "there are no pop-up hints at all" and the complaint "the hint is a pale faded little thing — everywhere such situations are made as errors"; both are direct requests and do not
change without a new one.
The file at the gesture of adding since why-it-does-not-open: before it the failure was a plain
notice — the grey kind, untranslated, "/home/x/clip.mp4: decode failed: no video decoder" — that
went with the next message, and the person who dropped a file saw nothing land and nothing red.

#### Scenario: A blocked move is an error with the address of the obstacle
- **WHEN** the move of an event runs into a neighbour, including one outside the view
- **THEN** the obstacle is known (there is something to highlight), in the status line the kind "error" overrides the hover, and outside the view — where to look
- **TEST** t172 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: There are no tooltips
- **WHEN** two frames pass after hovering
- **THEN** no egui layer has the `Tooltip` order
- **TEST** t83 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A hint's words are made on the frame that shows it
- **WHEN** the effects graph is drawn frame after frame with the pointer away from it, and then the pointer comes over an input socket or over an extra output's dot
- **THEN** no frame makes a text that nobody reads: a hint with words of its own (`tf!`, `format!`, a name a function returns as a `String`) goes through `app::hint_when`, which makes it where the status line shows it, and the words under the pointer are the catalog's own — a socket names itself, an output's dot names the output (t4613 reads every `hint_into` call of the interface's sources and hovers a socket; it was red on the old code at four sites)
- **PATH** open an event's effects with a Vignette between two Geometry nodes → hover the last Geometry's input socket → the status line says "In: drag the wire away to move it or take it off" → move the pointer off the graph → the status line goes back to its standby line
- **TEST** t4613 (`src/apps/kt-app/src/reach_tests.rs`), t4609 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: A file that does not open says which of the three it was
- **WHEN** three files are dropped on a track in turn: one whose path names no file, one that is a text file under a media name, and one ordinary file while the stand-in `KT_FFMPEG_NO_DECODER=hevc` stands
- **THEN** the first and the second: the status line says "«gone.mp4»: not added — there is no file at this path" and "«notes.mp4»: not added — the file is not read as media: Invalid data found when processing input" in the error style, the journal has a REFUSE line for each, no media and no clip are added, the history has not moved; the third: the media and the clip land at the drop in one history step, as long as the file, the placeholder's set holds the media, the bell holds a warning — "«clip.mp4»: added as a placeholder — this FFmpeg has no hevc decoder" — and it stands while the clip does; no notice of the three carries the words "decode failed"; the hover of the placeholder clip names its cause
- **PATH** drop `gone.mp4` (away) on a track → the status line is red: not added, there is no file at this path, and the track is as it was → drop `notes.mp4` (a text file) → the status line is red: not added, the file is not read as media → drop `clip.mp4` with `KT_FFMPEG_NO_DECODER=hevc` → the clip lands as long as the file, its plate says `NO DECODER: HEVC`, the bell says: this FFmpeg has no hevc decoder → wait a minute → the warning still stands in the bell
- **TEST** t3698 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/why_not_open.py`
