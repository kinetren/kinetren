# Spec Delta

## MODIFIED Requirements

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
Why: kkt-26.11.14 M1 — "пустое, нигде не допустима частичный показ и введение в заблуждение, частичный
показ - это опять лишняя работа по отрисовке!!" (found-defects 461: the first picture of a fresh preview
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

## ADDED Requirements

### Requirement: The preview's place says in words when no picture can come
When no picture can come to the preview — the video device is lost, or there is none and none is on its
way — the place SHALL NOT keep the picture shown before: the picture is not drawn, and its texture, its glow,
the display's registration of it and the bytes of the last frame are forgotten. The place SHALL say why in
words, where Loading is written and in its style, in one line inside the project's canvas (cut with an
ellipsis when wider, never wrapped): after a loss "Video device lost — the picture is off until a restart"
(`preview.device_lost`); with no device "No video device — the picture and the render are off"
(`preview.no_device`), in the five catalogues. The detached preview is the same place and says the same
words. The words SHALL be the last choice of the place's one text of the centre: a Play's wait for its sound
device is said first, and the words stand again when the wait ends. The words SHALL NOT stand while a video
device is on its way — Loading is the truth then — and when an executor stands again they SHALL go and the
frame SHALL be asked anew. The words SHALL ask for no frame: no clock, no retry, no wake. Nothing of this
touches the export, the compose thread or the notice, which is said once as before.
Why: the owner's C29 (kkt-26.12.20 M4: "c29: написать") — found-defects 1188 left the last frame on screen
after a loss, and an empty place that says why is the honest one. The words with no device at all are an
extension of his letter, by his rules 33 and 34 (a text says what the person cannot see; what stands still
says why).

#### Scenario: A device lost in the middle of a session
- **WHEN** the executor that stood is lost (a compose answers DeviceLost) and a picture was shown before
- **THEN** the picture shown before is not drawn and its handles are forgotten; the place says "Video device lost — the picture is off until a restart" where Loading is written; no Loading and no scrim stand; nothing is asked; the notice is said once and the Performance line says "FX: GPU lost: …"
- **PATH** a project plays → the device is lost: the picture goes, the preview's place says that the video device is lost, one notice says the picture is off until a restart → an edit: the same words, nothing loads
- **TEST** t4648 (`src/apps/kt-app/src/layout_tests.rs`), t185 and t3819 (`src/apps/kt-app/src/layout_tests.rs`: the notice once)

#### Scenario: No video device at all
- **WHEN** no executor stands and none is on its way
- **THEN** the place says "No video device — the picture and the render are off" where Loading is written, with no picture, no scrim and no ask
- **PATH** a machine with no video device: the program starts → the preview's place says that there is no video device → an edit → the same words, the program rests
- **TEST** t4649 (`src/apps/kt-app/src/idle_tests.rs`; its scene removes the executor itself, so it is red on the old code on any machine)

#### Scenario: No device, and a Play waiting for the sound device
- **WHEN** no video device stands and a Play waits for its sound device past its two seconds
- **THEN** one text stands in the centre: the sound device's wait; the words of the missing device do not stand on it, and when the wait ends they stand again
- **PATH** the place says there is no video device → Play while the sound device is slow to open: "Waiting for the sound device…" there, one text → the device opened: the words are back
- **TEST** t4649 (`src/apps/kt-app/src/idle_tests.rs`, its second scene)

#### Scenario: A device on its way
- **WHEN** the device is on its way (`gpu_building`: the engine is being built)
- **THEN** the words do not stand: the frames are asked and Loading is the truth until the device stands (found-defects 990)
- **PATH** the program starts on a slow machine → "Loading" in the preview's place, no words of a lost device → the device stands → the picture
- **TEST** none of the harness: it has no window device (`egui_kittest` without its `wgpu` feature), so `gpu_building` cannot be set in a test; the words are drawn under the same `!compose` that keeps Loading in that state; t3634 (`src/apps/kt-app/src/ui_wait_tests.rs`) holds the ask before the device stands and after it

#### Scenario: A device that stands again
- **WHEN** an executor stands after the words stood
- **THEN** the words go, the frame is asked anew, and the picture is shown when it lands; the words do not come back
- **PATH** the words stand in the preview's place → a device stands → the words go; the place is empty, Loading if the frame is long, then the picture
- **TEST** t4650 (`src/apps/kt-app/src/idle_tests.rs`; the half with a picture does not run where no device stands and says so, failing there under `KT_REQUIRE_GPU=1`), t4615 (`src/apps/kt-app/src/idle_tests.rs`: its third scene)

#### Scenario: Rest after the words
- **WHEN** the words stand, with no device and after a loss
- **THEN** nothing wakes the program: no clock and no retry — a rest past an hour with no edit, after an edit only the autosave's clock
- **PATH** the words stand in the preview's place → a minute passes: nothing changes, the program rests → an edit → the same words
- **TEST** t4651 (`src/apps/kt-app/src/idle_tests.rs`)

#### Scenario: The words at any size, in every language
- **WHEN** the words stand in each of the five languages, at the default size of the window, at its smallest (640 px), and with a portrait project
- **THEN** they are written in one line inside the project's canvas, centred; whole when they fit, cut with an ellipsis when the whole text is wider than the canvas
- **PATH** the words stand → the window is made as small as it goes: the words are inside the preview's frame, cut with an ellipsis if long → a double click on the preview: its own window says the same
- **TEST** t4652 (`src/apps/kt-app/src/layout_tests.rs`), live `no_device_words.py` (`src/scripts/live/no_device_words.py`, via `src/scripts/live-check.sh`)
