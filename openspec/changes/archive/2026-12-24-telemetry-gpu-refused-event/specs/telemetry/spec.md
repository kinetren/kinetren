# telemetry-gpu-refused-event — the delta of `telemetry`

## MODIFIED Requirements

### Requirement: The payload is a closed allow-list per event, keyed by a random install
Each event name SHALL have its own closed list of property keys, kept as one table in
`telemetry.rs`, and an event SHALL carry exactly its keys and no others:

- every event: `$session_id`, `$app_version` (`ktYY.MM`), `$app_build` (the full version),
  `$os` (`Linux`/`Windows`), `$os_version`, `arch`, `lang`, `$geoip_disable: true`;
- `app_started`: also `$set`, `$set_once`, `instance_seq`, `instances_running`;
- `app_heartbeat`: also `uptime_s` and the counters;
- `app_closed`: also `duration_s` and the counters;
- `project_opened`, `export_finished`, `app_crashed`, `app_refused`: the keys of their
  requirements below.

`distinct_id` SHALL be the install id: a random UUID v4 stored as plain text in
`<data_dir>/telemetry-id`, created on first need and reused; an unreadable or malformed file
is replaced by a new id. Paths, file names, project, clip, track, marker or media names, media
content, panic message text, user, host or machine names MUST NOT appear in any event.
Why: an allow-list is the only form a reviewer can check; "we only send harmless things" is
not checkable and drifts. The install id is random, not derived from the machine, so it
identifies nothing outside PostHog and is gone when the data directory is removed.

#### Scenario: The serialized event holds only allowed keys
- **WHEN** every event kind is serialized with full counters for a project opened from
  `/home/someone/secret/cut.kt` with media under `/media/someone/`, a clip named `secret clip`
  and a panic whose message names `/home/someone/x.kt`
- **THEN** each event's property keys equal its table row exactly, and no JSON text contains
  `someone`, `secret` or the host name
- **TEST** t837 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The install id survives restarts and heals
- **WHEN** the id is read twice from an empty temp data directory, then the file is replaced
  by `garbage`, then read again
- **THEN** the first two reads return the same UUID and create the file once; after the
  garbage the read returns a new valid UUID and rewrites the file
- **TEST** t838 (`src/apps/kt-app/src/telemetry.rs`)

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
(`$os_version`, `cpu_cores`, `ram_gb`, `ffmpeg_major`, `ffmpeg_source`) and NOTHING about the GPU: the
start leaves before any adapter exists, so a refusal key on its row would stay empty always (the
reviewer's word of 2026-12-24 07:45). The bad-GPU refusal is its own event — "The GPU refusal is its
own event" below. The first frame's `app_first_frame` SHALL carry the screen and GPU facts that are
known only then (`screen_scale`, `screen_w`, `screen_h`, `gpu_vendor`, `gpu_name`, `gpu_type`,
`gpu_backend`, `software_render`).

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

### Requirement: The GPU refusal is its own event

When the editor refuses the graphics adapter — no usable adapter for the chosen backend — telemetry
SHALL send `app_refused` ONCE per process, from the application-level function
`send_refused(reason, adapter, driver) -> bool`, called at the refusal point BEFORE the refusal dialog
is shown (the dialog blocks until a click; the send must not wait for it). The event SHALL carry
`gpu_reason` (the refusal's words), `gpu_adapter` (the card's name as found) and `gpu_driver` (the
driver version, `unknown` when the refusal path has none). Nothing about the refusal SHALL ride
`app_started`: the start leaves at the process launch, before any adapter exists (the reviewer's word
of 2026-12-24 07:45; the intermediate keys of `b70070de` are superseded).

The send SHALL be the same bounded synchronous send as the supervisor's crash — the shared body
`send_now`: by the build key (`KINETREN_POSTHOG_KEY` — no key, no send, t842), only when the consent
(the data directory's `telemetry-choice` mirror, the same value the editor holds) allows, on its own
thread, bounded by the budget. `$session_id` SHALL be THIS launch's session — taken from the installed
telemetry when it is installed, a fresh UUID v7 otherwise — so `app_started` and `app_refused` of one
launch share a session. One refusal — one event: a second call in the same process SHALL send nothing.

Why: the owner asked to see the machines the program refuses to start graphics on (the stand of
2026-12-24, row 1369); the refusal is discovered inside `app::run`, long after the launch's start left,
so it cannot be a property of that start («один отказ — одно событие», by the model of the supervisor's
`app_crashed`).

#### Scenario: The refusal leaves once, with its keys and this launch's session
- **WHEN** the editor refuses the adapter and calls the send function with the key and the consent on,
  and then calls it again in the same process
- **THEN** exactly one `app_refused` leaves, its own keys are exactly `gpu_reason`, `gpu_adapter` and
  `gpu_driver`, `$session_id` equals the installed telemetry's session (the value `app_started` of the
  same launch carried), and the second call sends nothing and returns false
- **TEST** t4839 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: No consent or no key sends nothing
- **WHEN** the send function is called without the build key (a test build), or with the consent off in
  the data directory's mirror
- **THEN** nothing leaves, and the once-slot is not consumed: a later consented call sends the event
- **TEST** t4839 (`src/apps/kt-app/src/telemetry.rs`)
