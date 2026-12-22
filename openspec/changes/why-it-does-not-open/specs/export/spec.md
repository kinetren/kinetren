# Spec Delta

## MODIFIED Requirements

### Requirement: A render with unavailable sources proceeds rather than being cancelled
In the GUI an unavailable source SHALL get a stub (a dark plate with the file name; audio is
silence); the settings window BEFORE the start SHALL list such sources, and the summary AFTER SHALL
show the number of stubs and the engine's `missing_video_layers`. The window's list SHALL be the
render's own: the check before the start opens every source as the render does, so a source is
"unavailable" by one definition in the window and in the render — there is no file at this path,
this FFmpeg has no decoder for its codec, the file is not read as media (media-index, "Why a file
did not open is a type, and the phrase names the codec") — and each line of the list names the
source and its cause. In kt-cli unavailable media is
a REFUSAL without an output file, one line per source with the same cause; `--allow-missing`
switches this on deliberately.
Why: the owner's requirement — "missing sources must not be a blocker: notify and
render"; but kt-cli has no dialog, and silence in a file is worse than a refusal.
One definition since why-it-does-not-open: before it the window's check asked only whether a path
existed, and a file that was there and did not decode went to the render unlisted — two meanings
of "unavailable" in one window, and the person learned of the stub from the summary.

#### Scenario: The GUI warns and renders
- **WHEN** the project has `gone.mp4`, and the render window opens the sources
- **THEN** the export is not cancelled, the list of unavailable items is visible before the start, and the lost layers are in the summary
- **TEST** t210 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The window's list and the render's are one
- **WHEN** a project has a file away, a text file under a media name and a good file, and the settings window opens
- **THEN** the list before the start names the first two by name and by cause — there is no file at this path; the file is not read as media — the render's own opening gives the same two in the same order with the same causes, and the good file is in neither
- **PATH** open a project of three clips — `gone.mp4` away, `notes.mp4` a text file, `clip.mp4` ordinary — click File → Render… → the list names `gone.mp4` and `notes.mp4`, each with its cause → click Start → the export goes on and the summary counts two stubs
- **TEST** t3697 (`src/apps/kt-app/src/render_dialog.rs`), `scripts/live/why_not_open.py`

#### Scenario: kt-cli refuses without the flag
- **WHEN** `kt-cli render` receives a project with nonexistent files
- **THEN** an error code is returned and there is no file; with `--allow-missing` the render passes
- **TEST** t389 (`src/apps/kt-cli/tests/cli.rs`)

#### Scenario: kt-cli's refusal names each cause
- **WHEN** `kt-cli render` receives a project with a file away and a text file under a media name
- **THEN** the refusal has one line per source — the path and "there is no file at this path", the path and "the file is not read as media" with FFmpeg's words — and no line says "decode failed"
- **TEST** t4902 (`src/apps/kt-cli/tests/cli.rs`)
