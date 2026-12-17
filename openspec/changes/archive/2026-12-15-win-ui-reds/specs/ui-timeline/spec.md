## MODIFIED Requirements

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
clock, no retries — the program rests, and the Performance line ("FX: no device", "FX: GPU lost: …")
and the notice say why (found-defects 1188). A picture shown before the loss stays as it was held.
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
- **THEN** the preview asks no frame and nothing is loading: the place of a picture not yet shown is empty with no scrim, no clock asks for a frame (a rest past an hour; after an edit only the autosave's clock), and the Performance line says why. Before found-defects 1188 every ask was answered with no picture and read as a frame still loading: "Loading" for ever, and its clock and the retries woke the program after every change
- **PATH** a machine with no video device: the program starts → the preview's place is empty and says nothing → an edit → still nothing, the program rests → the device is lost on another machine → one notice says the picture is off, no Loading stands over the picture held
- **TEST** t4615 (`src/apps/kt-app/src/idle_tests.rs`; its scene removes the executor itself, so it is red on the old code on any machine), t1833, t3003, t3006, t3221, t3236, t3281 (`src/apps/kt-app/src/idle_tests.rs`: green where no device stands)

#### Scenario: A person opens the heavy showcase
- **PATH** a small project is open → File › Open… → the heavy showcase → the timeline shows its events, the preview's place is empty under Loading → the picture lands, whole
- **WHEN** the live scenario polls the preview while the fresh project loads
- **THEN** no picture is ever on screen before a complete composite was taken, both read from the geometry dump's `compose.picture` and `compose.complete_taken` at the one instant it was written (the dump's `fields` gather every frame since the last dump and cannot say it); the old build drew 29 looks of a partial picture on one run; the open's work and the pause after it are printed
- **TEST** t2534 live `open_heavy.py` (`src/scripts/live/open_heavy.py`, via `src/scripts/live-check.sh`)

