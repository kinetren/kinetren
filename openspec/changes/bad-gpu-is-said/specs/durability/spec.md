# Spec Delta

## MODIFIED Requirements

### Requirement: A crash is shown right after it happens, by a supervisor process
`kinetren` SHALL run as a thin supervisor that starts the editor as its child (the same binary,
`KT_SUPERVISED=1`) and waits; the supervisor initialises no window, GPU, FFmpeg or telemetry until
the child ends. A child that exits with code 0, or is stopped on request (SIGTERM, SIGINT, SIGHUP),
SHALL end the supervisor without a window. Any other exit — a panic (code 101), an abort, a fatal
signal, a non-zero code, a Windows exception code — is a CRASH: the supervisor SHALL take the fresh
panic report (written after the child started) or write one itself naming the exit, mark it
`shown:`, and open the crash window at once. The window SHALL show what happened in words (the
panic message, or the signal or code with its meaning), the build version, the report's path and
the journal lines of the crashed run, with the buttons **Restore the project** (starts the editor
again; it offers the recovery and says so when there is nothing to recover), **Open the log
folder** and **Close** outside the scrolling body. On Linux the editor SHALL die with the
supervisor. `KT_NO_SUPERVISOR=1` runs the editor in the first process. The supervisor and the
window add no link-time dependency (invariant 10).
A child that ends with the GPU refusal's code (`EXIT_GPU_REFUSED`, 3) is NOT a crash: the
verdict is `Refused` — the crash window is not opened, the supervisor ends with the same code,
and the journal line it leaves says the program refused the card (bad-gpu-is-said, row 1366).
Why: the owner, 2026-11-01: "I want the crash window right after the crash, not who knows when".
A dying process cannot show a window reliably: the hook runs on the panicking thread inside the
event loop that is unwinding, and a signal or an abort never reaches a hook. Before this change
the report waited for the next start and a non-panic death left nothing.

#### Scenario: A child's panic is detected and its report taken
- **WHEN** the supervisor runs a child that writes a journal line and panics with the panic hook installed (its data directory a temporary one)
- **THEN** the verdict is a crash with code 101, the panic message is the child's, the report is the child's own (version, backtrace) and now carries `shown:`, and the journal tail holds the child's line
- **PATH** Kinetren closes on an internal error → at once a small "Kinetren closed unexpectedly" window shows the error message, the version and the last log lines
- **TEST** t1072 (`src/apps/kt-app/src/supervisor.rs`)

#### Scenario: Signals and exits are classified
- **WHEN** the supervisor runs a child that aborts, one killed by SIGKILL, one stopped by SIGTERM, and one that exits cleanly (Linux)
- **THEN** the abort is a crash named SIGABRT with a report the supervisor wrote; SIGKILL is a crash whose words mention the system ending the program (often memory); SIGTERM and the clean exit open no window; the pure classification also names the Windows codes 0xC0000005, 0xC00000FD and 0xC0000409
- **PATH** the system kills Kinetren (out of memory) → the crash window says the system ended the program, with the last log lines
- **TEST** t1073 (`src/apps/kt-app/src/supervisor.rs`)

#### Scenario: The crash window says what happened and offers the way back
- **WHEN** the crash window is drawn for a panic with a journal tail, and the buttons are clicked
- **THEN** it shows the headline, the panic message, the version, the report path and the tail lines; Restore the project, Open the log folder and Close are visible below the scrolling body; Restore returns "restart", Close returns "close"
- **PATH** the crash window → read the error and the log lines → press Restore the project → the editor starts again and the recovery window offers the unsaved work
- **TEST** t1074 (`src/apps/kt-app/src/supervisor.rs`)

#### Scenario: The GPU refusal's code is not a crash
- **WHEN** the supervisor runs a child that ends with code 3 (`EXIT_GPU_REFUSED`)
- **THEN** the verdict is `Refused`, no crash window opens, the supervisor's own exit code is 3, and the journal names the card's refusal
- **TEST** t4931 (`src/apps/kt-app/src/supervisor.rs`)

### Requirement: A GPU error never ends the program
Every wgpu device the process creates or receives (the window's device from eframe, every headless
device, the export's devices, the compute host, the D3D12 check) SHALL carry an uncaptured-error
handler and a device-lost callback that write the error (its role, kind and cause chain on one line;
the first twenty per role in full, then every hundredth with its count) to the program's log and
telemetry journal, or to stderr in kt-cli, and never panic. The window SHALL survive a refused
`Surface::configure`: the display engine's frames and every other submission on the window's device
off the UI thread SHALL wait, at most 250 ms, until the UI has painted twice, so egui's reconfigure at
the next paint finds the queue idle, and the window takes its new size while a loop plays.
The crash window's device SHALL carry the same handler (the role `crash-window`): the window that
reports a GPU's death must not stand on that GPU's error path (bad-gpu-is-said, row 1367), and a
panic inside the crash window's app SHALL be caught and answered by the dialog without GPU. The
off-display preview device SHALL be attempted ONCE per process: its refusal's reason is
remembered, the journal says it once, and no thread is started again for it (row 1366).
Why: the owner, kkt-26.11.15 item 1 (N1): kt26.11.10 died on a double click on the window title
while a region looped; the report was wgpu's default handler panicking on "In Surface::configure —
Failed to wait for GPU to come idle", the preview's thread having submitted on the same device.

#### Scenario: An uncaptured error is written, not a panic
- **WHEN** a headless device we opened is asked for a buffer whose usage validation refuses, outside any error scope
- **THEN** the process goes on, the headless role's error count grows by one, and the device serves the next buffer and submission with no new error (before: wgpu's default handler panicked)
- **TEST** t2720 (`src/libs/kt-gpu/tests/gpu_errors.rs`)

#### Scenario: A refused reconfigure holds the display for two UI frames
- **WHEN** the display role's handler sees a `Surface::configure` error, then UI frames tick; and when another error or another role's configure error comes
- **THEN** the display is held for exactly two ticks; other errors hold nothing; a held frame waits at most 250 ms when the UI stops ticking
- **TEST** t2722 (`src/libs/kt-gpu/src/errors.rs`)

#### Scenario: An error line carries its cause on one line
- **WHEN** a validation error with a multi-line cause chain is described
- **THEN** the line names the kind, holds the whole chain joined on one line, and is cut at 600 bytes on a character boundary
- **TEST** t2723 (`src/libs/kt-gpu/src/errors.rs`)

#### Scenario: Maximizing and resizing while a loop plays
- **PATH** open the demo project (generators, no video) with a 2 s loop → press Space → the loop plays → double-click the free part of the title strip: the window fills the screen and the loop goes on → double-click again: the window comes back to its size → four more toggles, then four resizes by the window's edge: each time the window takes the size and the loop still plays → the program never closed; the log holds a "display device: validation error … Surface::configure" line where the queue was busy
- **TEST** t2724 live scenario `src/scripts/live/resize_loop.py`

#### Scenario: The crash window's device is watched and its panic is caught
- **WHEN** the crash window's device raises an uncaptured error, and then the crash window's app panics
- **THEN** the error is a line in the journal under the role `crash-window`, the panic does not end the supervisor with 101, the window closes by Close and the report stands
- **TEST** t4933 (`src/apps/kt-app/src/supervisor.rs`)

#### Scenario: The off-display preview device is attempted once
- **WHEN** the machine's off-display device fails and a second editor view is opened (a second KtApp)
- **THEN** no second device attempt is made (the attempts counter stays at one), the journal said the reason once, and no engine-build thread was started again
- **TEST** t4934 (`src/libs/kt-gpu/src/context.rs`)

### Requirement: Per-user data lives in `kinetren`; the former directory is moved once
The application's per-user data directory SHALL be `$XDG_DATA_HOME/kinetren` (falling
back to `~/.local/share/kinetren`) on Linux and `%APPDATA%\kinetren\data` on Windows (the
Roaming known folder, the same directory eframe uses for its own storage). It covers
recovery files, the journal and crash report, project locks, presets, the workspace and UI
state. Large regenerable downloads (the FFmpeg build) SHALL go to the Local known folder on
Windows (`%LOCALAPPDATA%\kinetren\`), not to Roaming. The resolver MUST NOT fall back to the
working directory: if no per-user directory can be resolved, the program SHALL say so once
and use the system temporary directory. On Linux, if the directory does not exist and the
former `kinotrain` directory does, the first start SHALL move the former one into place
before anything is read or written. This happens once, and nothing is lost or duplicated.
If the move fails (for example, across filesystems), the content SHALL be copied and the
former directory left in place. If both directories exist, the new one wins and the former
one is not touched. The move MUST NOT run on Windows, where no former install exists.
`kt-cli` SHALL resolve the directory with the same code as the app and look for project
locks there.
Every window of the program SHALL keep its storage in this one directory: the crash window
SHALL name a `persistence_path` inside it (and persist nothing), so eframe makes no folder of
its own (bad-gpu-is-said, row 1368).

Why: the full rename must not lose the user's presets, workspace, recovery copies or
locks. On Windows `HOME` is usually unset, and the former fallback `"."` put the data
directory into the working directory. Started from Explorer, that can be `System32`, where
every write fails silently. Started from a source tree, the migration would have renamed
any `kinotrain` folder found there.

#### Scenario: First start moves the former directory; later starts do not touch it
- **WHEN** the data directory is resolved with only `kinotrain/` present (holding a preset file and a lock); then again; then with both present
- **THEN** the first call leaves `kinetren/` with the same files and no `kinotrain/`; the second changes nothing; with both present the new one is used and the former is untouched
- **TEST** t830 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: kt-cli and the app agree on the lock directory
- **WHEN** the app takes the lock of a project, and `kt-cli` checks the same project
- **THEN** `kt-cli` reports the holder's process, i.e. both use `kinetren/locks`
- **TEST** t831 (`src/apps/kt-cli/tests/cli.rs`)

#### Scenario: Directory per OS, never the working directory
- **WHEN** the resolver runs with injected environments: Linux with `XDG_DATA_HOME`; Linux with only `HOME`; Linux with neither; Windows with Roaming and Local known folders and no `HOME`; Windows with known folders unavailable; each time with a `kinotrain/` folder in the working directory
- **THEN** the results are `$XDG_DATA_HOME/kinetren`, `~/.local/share/kinetren`, the temp directory (with a warning), `%APPDATA%\kinetren\data` with downloads under `%LOCALAPPDATA%\kinetren`, and the temp directory (with a warning); the `kinotrain/` folder in the working directory is untouched in every case
- **TEST** t851 (`src/libs/kt-dirs/tests/dirs.rs`)

#### Scenario: The crash window makes no folder of its own
- **WHEN** the supervisor shows the crash window over a temporary data directory and it closes
- **THEN** beside it there is no `com.kinetren.*` folder, and nothing was written outside the program's data directory
- **TEST** t4932 (`src/apps/kt-app/src/supervisor.rs`)

### Requirement: The log and crash report — a channel for when there is no one to show it to
The program SHALL keep a journal `kt-app.log` in the data directory, ONE FILE PER RUN: each start
SHALL move the previous run's journal to `kt-app.log.1` (shifting `.1`…`.3` to `.2`…`.4`; four
previous runs are kept) and begin the new one with a header line naming the build version, the OS
and architecture, the FFmpeg major (or that FFmpeg is missing), the process id and the start time
in local time with its UTC offset. Every record SHALL be stamped in local time with the offset
(`YYYY-MM-DD HH:MM:SS+HH:MM`). Within a run the journal appends; past 1 MiB it shifts the same fan.
A failure to write the journal MUST NOT bring down the program. The panic hook SHALL leave a report
with the version, thread, message, backtrace with names, and a dump of the "black box", without
touching the model; the next start takes the report exactly once (it moves to `.seen` and goes to
telemetry), and announces it in the bell only when no crash window showed it (the report carries
no `shown:` line). The "black box" MUST be readable even under a poisoned mutex.
A start's journal SHALL tell the GPU's facts and the start's stages: the adapters of every
backend (name, backend, driver), the GPU decision (refused, with the reason, or the chosen
adapter), and the stages — the window created and shown, the display device opened, the preview
engine opened or why not (bad-gpu-is-said, row 1371).
Why: the window's `on_exit` no longer exists, and a `.desktop` with `Terminal=false` sends stderr
nowhere — that is exactly where the final record lives; the hook is called in the panicking thread
(invariants 2 and 6 forbid going into the engine), and a second `unwrap` inside the hook is an
`abort` with no report. The owner (kkt-26.11.01 item 9): "it seems the log from an old run stayed,
i.e. we have no log rotation" — the journal appended across runs in UTC without saying so, and the
lines of the crashed run could not be told from the others.

#### Scenario: The journal appends and rotates
- **WHEN** two records are written, then the file goes past the threshold and one more is written
- **THEN** both lines are in place with dates; after the threshold the old content goes to `.log.1` and the new starts from zero; an unavailable path is silently skipped
- **TEST** t354 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: Each run has its own journal with a header
- **WHEN** a run writes two records, then a second run starts and writes one, then five more runs start
- **THEN** after the second start `kt-app.log` holds the second run's header and record only and `kt-app.log.1` the first run's; the header names the version, the OS, the FFmpeg major, the pid and a time with an offset; after the seven runs `kt-app.log.4` exists and `.5` does not; the tail of the last run returns only lines after the last header
- **PATH** start Kinetren → work → close it → start it again → open the log folder: `kt-app.log` begins with a header line of today's run, the previous run is in `kt-app.log.1`
- **TEST** t1075 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: The stamp is local time with its offset
- **WHEN** one moment is stamped with the offsets +03:00, −05:30 and 0
- **THEN** the stamps read the shifted wall-clock time followed by `+03:00`, `-05:30` and `+00:00`, and the date rolls over when the offset crosses midnight
- **PATH** open the log folder → `kt-app.log` → every line starts with the local time and its offset, e.g. `2026-11-01 18:10:12+03:00`
- **TEST** t1079 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: The crash report is complete and is given once
- **WHEN** the hook forms the report and the program starts after the crash
- **THEN** the report holds the version, thread, message, function names, and the dump of the box; the second start stays silent about the crash, and the report lies in `.seen`
- **TEST** t375 (`src/apps/kt-app/src/journal.rs`), t374 (`src/apps/kt-app/src/journal.rs`), t373 (`src/libs/kt-engine/src/flight.rs`)

#### Scenario: The first panic keeps the report
- **WHEN** a process panics on one thread, then on another, then in a destructor during the unwind
- **THEN** `kt-app-crash.txt` begins with the first panic's report and holds two "a later panic" sections with their thread and message (before: each panic rewrote the file and the live `render` report showed only "panic in a destructor during cleanup", the EGL error that started it gone)
- **TEST** t2089 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: A crash the window showed is not announced again
- **WHEN** a report marked `shown:` and then an unmarked one are taken at start
- **THEN** both are taken (moved to `.seen`, handed to telemetry); the bell announces only the unmarked one
- **PATH** Kinetren crashes → the crash window → Restore the project → the editor opens without a second "the previous session ended abnormally" line in the bell
- **TEST** t1078 (`src/apps/kt-app/src/journal.rs`)

#### Scenario: The start's journal names the cards and the stages
- **WHEN** the program starts and its journal is opened
- **THEN** it holds the adapters of every backend with their names and drivers, the GPU decision, and the stages of the start — the window created and shown, the display device opened, the preview engine opened or why not
- **TEST** t4936 (`src/apps/kt-app/src/app.rs`)


## ADDED Requirements

### Requirement: A card without DirectX 12 or Vulkan is refused before anything loads
On Windows the program SHALL ask, at the head of the start — before eframe and before any OpenGL
driver is loaded — for adapters of the DirectX 12 and Vulkan backends only; the Microsoft Basic
Render Driver (WARP) is not an answer. If no adapter answers, the program SHALL NOT create a
window and SHALL NOT load OpenGL: it SHALL show a dialog made by the system (one button, an error
icon, topmost) that names the card found and its driver and says plainly that Kinetren needs a
card with DirectX 12 or Vulkan; it SHALL write the decision and the facts into the journal, mark
the start's telemetry with the refusal (behind the consent gate, as today), and exit with its own
code `3`. The supervisor SHALL treat that code as a refusal, not a crash. Linux SHALL never take
the refusal. A variable (`KT_GPU_ALLOW_GL=1`) SHALL let a developer walk the OpenGL path past the
refusal; nobody sets it in the product.
Why: the owner's stand (Windows 10, Intel HD 4000 — OpenGL 4.0 of 2015, no DirectX 12, no
Vulkan) burned 3.46 GB in seven seconds, showed nothing and was killed by the OpenGL driver
itself — an access violation on the driver's pool thread, nothing of ours in the stack, nothing
of ours able to catch it (row 1366); the owner's word of 2026-12-24 05:06: "make it so that it
at least falls and signals to the user in a comprehensible way that he has crap".

#### Scenario: The decision is a pure function of the answers
- **WHEN** the decision is asked with (Windows, no adapters, the door off), (Windows, a DirectX 12 card, the door off), (Windows, cards without DirectX 12 or Vulkan, the door on), and (Linux, no adapters, the door off)
- **THEN** the answers are respectively: refused with no adapter; the path is open; the path is open (the door); and never refused
- **TEST** t4930 (`src/libs/kt-gpu/src/refuse.rs`)

#### Scenario: The refusal names the card and leaves with its own code
- **WHEN** on Windows the enumeration answers empty (the seam) and the program starts
- **THEN** no window is created, the journal names the refusal and the facts, the dialog is shown (through its seam on the stand), the telemetry carries the refusal behind the consent gate, and the process exits with code 3 — the supervisor's verdict is `Refused`
- **PATH** start Kinetren on a machine whose cards answer empty → a dialog made by Windows names the card and says Kinetren needs DirectX 12 or Vulkan → Close → the program ends, no crash window
- **TEST** t4931 (`src/apps/kt-app/src/supervisor.rs`); the stand's words are the orchestrator's (wine, after the report)
