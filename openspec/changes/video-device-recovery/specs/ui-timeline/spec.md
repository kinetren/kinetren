# Spec Delta

## MODIFIED Requirements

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
Why: the owner's C29 (kkt-26.12.20 M4: "c29: написать") — found-defects 1188 left the last frame on screen
after a loss, and an empty place that says why is the honest one. The words with no device at all are an
extension of his letter, by his rules 33 and 34 (a text says what the person cannot see; what stands still
says why). The button and the end of "until a restart" are his kkt-26.12.20 M8 ("почему не дать
перезапустить устройство?").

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

## ADDED Requirements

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
Why: the owner's kkt-26.12.20 M8 — "почему после C32 мы вынуждены перезапускать всю программу? что за
бред.. почему не дать перезапустить устройство? плохая архитектура у нас?". It is not: the player takes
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
