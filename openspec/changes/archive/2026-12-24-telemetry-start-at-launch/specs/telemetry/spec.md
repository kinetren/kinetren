# Media-identity-fresh — the delta of `telemetry`

## MODIFIED Requirements

### Requirement: Start, heartbeat and close, and a missing close is the unclean-exit signal

The GUI SHALL send `app_started` once per process, AT THE PROCESS LAUNCH — right after the telemetry
is installed, before eframe, the GPU and any window — with only the properties known there: the
build, the OS, the arch, the language, `instance_seq`, `instances_running`, `$set` and `$set_once`.
The person's telemetry choice SHALL be read from the data directory's `telemetry-choice` mirror (the
same value the editor's storage holds): the launch's start honours "off" exactly as the editor does.

The GUI SHALL send `app_first_frame` ONCE per process, when the window is shown (the first frame):
it SHALL carry the properties that are known only then — the screen (`screen_scale`, `screen_w`,
`screen_h`) and the GPU facts (`gpu_vendor`, `gpu_name`, `gpu_type`, `gpu_backend`,
`software_render`) — and nothing else. The time from the launch to the first frame SHALL be read as
the difference of the two events.

`app_closed` SHALL leave from `on_exit` with `duration_s` — whole seconds since process start
(`std::time::Instant`, not wall clock) — and the session's final activity counters. Between the start
and the close the sender thread SHALL send `app_heartbeat` every 5 minutes with the cumulative
counters and `uptime_s`, but ONLY when a counter changed since the previous heartbeat (an idle
program sends nothing). All events of one run SHALL carry the same `$session_id`. The program MUST
NOT write an "alive" marker for telemetry: a session whose `app_closed` never arrived did not close
cleanly (owner, 2026-10-22); its last heartbeat bounds how long it ran. A session that carries
`app_started` without `app_first_frame` DID run and never showed a window — exactly the stand of
2026-12-24 (row 1369). `kt-cli` SHALL send nothing.

Why: the owner asked for launches, time in the program and clean closes (2026-10-22), then for what
a session was spent on (2026-10-28), and on 2026-12-24 (word «2. а», 04:11) — for the launch to be
VISIBLE even when the program died before the first frame: his Windows stand lost three old-build
and six current-build launches with nothing in PostHog (row 1369). The 2026-10-22 decision —
`app_started` after the first frame, "no crash marker on disk" — is replaced by this word.

#### Scenario: The start leaves before the first frame
- **WHEN** a `Telemetry` built with a recording sink is started at the launch (the launch call,
  no frame reported), and nothing else happens
- **THEN** the sink holds exactly `app_started` as the first event, with the launch's own keys and
  no screen or GPU values inside `$set`
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The first frame adds exactly one event after the start
- **WHEN** the launch's start is reported and then the first frame with the screen and the GPU facts
  (twice — the second frame changes nothing)
- **THEN** the sink holds `app_started`, then exactly one `app_first_frame` with the screen and the
  GPU facts, both with the same `$session_id`
- **TEST** t4836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: A killed launch without a frame is visible
- **WHEN** the launch's start is reported and the `Telemetry` value is dropped without `on_exit` and
  without a frame (the stand of 2026-12-24: the program died before the first frame)
- **THEN** the sink holds exactly `app_started` — the launch is visible without a window
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: One run produces exactly the pair, linked by the session id
- **WHEN** a `Telemetry` built with a recording sink is started at the launch, the first frame is
  reported twice, nothing is counted, and the app exits after a simulated 125.6 s
- **THEN** the sink holds `app_started`, `app_first_frame`, `app_closed` in that order, all with the
  same `$session_id`, `app_closed.duration_s == 125`, and a second `on_exit` call sends nothing
- **TEST** t836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: A killed session sends only the start
- **WHEN** the session is started and the `Telemetry` value is dropped without `on_exit`
  (the path of a panic unwind, `*self = app` on File → New, or a kill)
- **THEN** the sink holds only the start's events (`app_started`, `app_first_frame` if the frame was
  reported); `Drop` sends nothing
- **TEST** t836 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The heartbeat speaks only after activity
- **WHEN** with a fake clock the session runs 17 minutes: one import at minute 1, playback of
  40 s at minute 7, nothing after minute 8; then it exits
- **THEN** exactly two `app_heartbeat` events arrive (minutes 5 and 10) with cumulative
  counters (`media_imported.video == 1`, then also `playback_s == 40`), none at minute 15,
  and `app_closed` carries the same final counters; the heartbeat timer lives on the sender
  thread and never requests a repaint
- **TEST** t879 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: A crash is reported at the next start, by place only

When the start finds the previous session's crash report (`journal::take_crash_report`, the same
hand-off that already tells the person), telemetry SHALL send `app_crashed` with `crashed_build` (the
version line of the report), `thread` (the thread name) and `location` (the panic's
`file:line:col` with the path cut to the part after `src/`), and the crashed session's
`crashed_session_id` if the report holds it. The panic message text MUST NOT be sent. The panic hook
SHALL write the session id into the report.

THE SUPERVISOR SHALL send `app_crashed` at the moment of the editor's death, before the crash window
opens: the send function SHALL read the report the gather produced, build the same properties, and
send one event synchronously — by the build key (`KINETREN_POSTHOG_KEY`: no key, no send, t842),
bounded by the exit budget, and only when the consent (the data directory's `telemetry-choice`
mirror, the same value the editor holds) allows. After sending, the supervisor SHALL rename the
report to its seen name (as `take_crash_report_at` does), so the next start finds no report and sends
no second `app_crashed`: one crash — one event. The panic message text MUST NOT be sent by the
supervisor either.

Why: where the program crashes, per version, is the most useful number for fixing it; the message
text often holds the person's paths, the location never does. The supervisor's send closes the
owner's stand of 2026-12-24 (row 1369): six launches died with nothing in PostHog because the
crash's report waited for a next start that never reached a frame.

#### Scenario: Only the place leaves the machine
- **WHEN** a crash report is produced by the panic hook for
  `panicked at src/apps/kt-app/src/timeline.rs:812:9: cannot open /home/someone/cut.kt` on
  thread `main` in session S, and the next start hands it to telemetry
- **THEN** `app_crashed` holds `location == "apps/kt-app/src/timeline.rs:812:9"`,
  `thread == "main"`, `crashed_session_id == S`, its keys equal the table row, and the JSON
  contains neither `someone` nor `cannot open`; a second start sends no second `app_crashed`
- **TEST** t882 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The supervisor sends the crash at the death, and once
- **WHEN** the editor dies with a crash report on disk, and the supervisor is asked to send it
  (the key present, the consent on); then the same is asked again, and then a fresh start hands
  the report to telemetry
- **THEN** the supervisor sends exactly one `app_crashed` with the report's properties, the report
  is renamed to its seen name, the second ask sends nothing, and the fresh start sends no second
  `app_crashed`
- **TEST** t4837 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: The environment is described in coarse terms

The environment properties SHALL be: `$os_version` (Linux: `NAME VERSION_ID` from
`/etc/os-release`; Windows: `Windows <major> (build <n>)`), `cpu_cores`, `ram_gb` (total RAM
rounded to whole GB), `gpu_vendor`, `gpu_name` (the wgpu adapter name), `gpu_type`
(`discrete`/`integrated`/`virtual`/`cpu`/`other`), `gpu_backend` (`vulkan`/`gl`/`dx12`/…),
`software_render`, `screen_scale` (pixels per point, two decimals), `screen_w`/`screen_h`
(the logical size of the first monitor, rounded to 10 points), `ffmpeg_major` and
`ffmpeg_source` (`system`/`folder`/`downloaded`/`missing`). They are read once and fail soft: an
unreadable value is omitted, never guessed. The host name, user name, MAC or disk serials MUST NOT
be read for telemetry.

The launch's `app_started` SHALL carry the probe's machine facts that are known without a window
(`$os_version`, `cpu_cores`, `ram_gb`, `ffmpeg_major`, `ffmpeg_source`) and the key `gpu_refused` —
a place for the bad-GPU refusal's reason (the change `bad-gpu-is-said` fills it; absent until
known). The first frame's `app_first_frame` SHALL carry the screen and GPU facts that are known only
then (`screen_scale`, `screen_w`, `screen_h`, `gpu_vendor`, `gpu_name`, `gpu_type`, `gpu_backend`,
`software_render`).

Why: "slow on my machine" and "won't open my video" reports become checkable against what the
machines actually are; `ffmpeg_source == missing` on Windows counts people stuck at the first
step. The screen and GPU facts moved from `app_started` to `app_first_frame` because they are
known only when the window is up (the owner's word «2. а» of 2026-12-24).

#### Scenario: The probe reads coarse facts and nothing personal
- **WHEN** the probe runs over an `os-release` sample (`NAME="Ubuntu"`, `VERSION_ID="24.04"`),
  an adapter description (`NVIDIA GeForce RTX 3060`, discrete, Vulkan), 16.4 GB of RAM, 12
  cores, scale 1.25, a 2560×1440 logical monitor and FFmpeg 7 from the system
- **THEN** it yields `$os_version == "Ubuntu 24.04"`, `ram_gb == 16`, `gpu_type == "discrete"`,
  `gpu_backend == "vulkan"`, `screen_w == 2560`, `ffmpeg_source == "system"`
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

## ADDED Requirements

### Requirement: The supervisor sends the crash of a launch that showed no frame

The SUPERVISOR process (the first process of the pair) SHALL be able to send ONE telemetry event by
itself, without installing the editor's telemetry: a free function that takes the crash report's
path, the data directory and a time budget, checks the same consent mirror and the same build key
the editor uses, builds `app_crashed` from the report (`crash_from_report`, the session id of the
crashed session as `$session_id` when the report holds one), sends it synchronously with the
production sink's timeouts, and renames the report to its seen name after the send. With no key, no
consent, or a send that fails, the report stays for the next start's hand-over and nothing else
changes.

Why: the crash window's show and the next start are both too late for a launch that died before the
first frame — the owner's stand of 2026-12-24 lost nine launches invisibly (row 1369; the owner's
word «2. а» of 2026-12-24 04:11).

#### Scenario: The send is bounded and honest
- **WHEN** the supervisor sends a crash report whose properties name no personal path, with the
  sink's timeouts inside the budget; and the same is called with the key absent
- **THEN** the event leaves within the budget and the report is renamed; with the key absent
  nothing is sent and the report stays (t842's rule)
- **TEST** t4837 (`src/apps/kt-app/src/telemetry.rs`)
