# Telemetry

## Purpose

What Kinetren reports about its own use: how many times it is started, how long a session
lasts, and whether it closed cleanly. The report is anonymous, goes to one PostHog Cloud EU
project, is on by default with a visible off switch, and never costs the person a frame of
UI or a second of exit.

The same capability holds what the program records LOCALLY and never sends: the journal, the
structured trace and its queries (`kt-cli trace`), the GPU timing, the load watch, the telemetry
journal and the native-crash report.

## Requirements

### Requirement: Start, heartbeat and close, and a missing close is the unclean-exit signal

The GUI SHALL send `app_started` once per process, AT THE PROCESS LAUNCH — right after the telemetry
is installed, before eframe, the GPU and any window — with only the properties known there: the
build, the OS, the arch, the language, `instance_seq`, `instances_running`, `$set` and `$set_once`.
The person's telemetry choice SHALL be read from the data directory's `telemetry-choice` mirror (the
same value the editor's storage holds), and the launch's start SHALL stand BEHIND THE SAME CONSENT
DOOR every `signal()` takes: when the consent is off — the person's stored "off", the environment's
`KINETREN_TELEMETRY=0` or `DO_NOT_TRACK=1`, or a build without a project key — the launch's start
SHALL set nothing and spawn no sender thread; the session stays unstarted, so its `app_closed` never
leaves (owner, 2026-10-22: consent «on by default, can be switched off»; found-defects 1375: the
start left past the door and a key-less build knocked on PostHog at every start).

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
a session was spent on (2026-10-28), and on 2026-12-24 (word «2. a», 04:11) — for the launch to be
VISIBLE even when the program died before the first frame: his Windows stand lost three old-build
and six current-build launches with nothing in PostHog (row 1369). The 2026-10-22 decision —
`app_started` after the first frame, "no crash marker on disk" — is replaced by this word. The
visibility never outranked the consent: a launch that the person switched off is not invisible to
PostHog, it is NOT SENT (row 1375, the same day).

#### Scenario: The start leaves before the first frame
- **WHEN** a `Telemetry` built with a recording sink is started at the launch (the launch call,
  no frame reported), and nothing else happens
- **THEN** the sink holds exactly `app_started` as the first event, with the launch's own keys and
  no screen or GPU values inside `$set`
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The start stands behind the consent, all four shapes
- **WHEN** `started_at_launch()` is called on four telemetries built by the resolver's own table —
  a key and nothing stored (on); the key and the mirror's stored "off"; the key and
  `KINETREN_TELEMETRY=0`; no key at all — and then a frame is reported and `exit()` runs on each of
  the refused ones
- **THEN** only the consented one spawns the sender thread and sends `app_started`; the three
  refused ones hold no thread, no events, and the frame and the exit add nothing
- **TEST** t4840 (`src/apps/kt-app/src/telemetry.rs`)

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

### Requirement: On by default, said once, switched off in Preferences
Telemetry SHALL be enabled unless any of these holds: the build has no project key; the
environment has `KINETREN_TELEMETRY=0` (or `off`/`false`) or `DO_NOT_TRACK=1`; the person
turned it off. The choice SHALL be stored in eframe storage under `telemetry` (`on`/`off`)
(the language itself moved to the user store, welcome-window-and-settings D8). On the first start of a build with a key (no stored choice) the program SHALL
post one info entry to the bell (the notices list) and store `on`; it MUST NOT put a headline
into the status line, MUST NOT open any window by itself, and MUST NOT post the entry again —
also not when the list of what is sent grows (owner, 2026-10-28). The entry SHALL read as one
calm line (anonymous statistics help improve Kinetren; how to switch them off: the File › Preferences…
item) with the details under a collapsed spoiler: what IS sent, grouped in plain words
(starts and closes, time in the program, which features are used and how often — as numbers,
version, system and hardware, FFmpeg, crash places), where it goes (PostHog, EU servers), and
what is NOT sent (projects, file and media names and paths, frames or sound, your name, the
computer name; the IP address is not stored). The File › Preferences… window SHALL carry the checkbox "Send
anonymous usage statistics" under Language; its hover text is the same one-line summary
plus the "not sent" sentence. Turning it off during a session SHALL cancel that session's
remaining events. With no key in the build, the checkbox is shown disabled with a hover text
saying this build does not send statistics. Every text comes from the catalogs, in all five
languages.
Why: the owner chose opt-out (2026-10-22) and asked that the person see what is and is NOT
sent (Audacity finding, F-COL-046). On 2026-10-28 he asked to keep it to the bell, not to
show it again, and not to frighten people: details stay one click away under a spoiler.
On 2026-11-01 (kkt-26.11.01 item 13) the program's preferences left View for File ›
Preferences… (design D7 of welcome-window-and-settings).

#### Scenario: Consent resolution
- **WHEN** `resolve_consent(key, env, stored)` is called over the table: no key; key + nothing
  stored; key + `KINETREN_TELEMETRY=0`; key + `DO_NOT_TRACK=1`; key + stored `off`;
  key + stored `on` + `KINETREN_TELEMETRY=1`
- **THEN** the results are: off (no key); on and `first_start`; off; off; off; on, not first
  start — and a `Telemetry` resolved off never spawns the sender thread
- **TEST** t839 (`src/apps/kt-app/src/telemetry.rs`)

#### Scenario: The checkbox is reachable and the notice is said once
- **WHEN** the harness app starts with a key and no stored choice, then opens File › Preferences…, then
  restarts with the stored state
- **THEN** the notices list holds the telemetry entry once after the first start and not after
  the restart; the status line does not show it and no window opened; in every catalog the
  entry's summary names File, Preferences… and the checkbox and its details hold both the "sent" and the "not
  sent" text; the Preferences window holds the checkbox, checked; unchecking it sets the stored value to `off`
  and the recording sink receives nothing more, `app_closed` included
- **PATH** start Kinetren for the first time → the bell shows one unread entry, nothing pops
  up → click the bell → the entry reads one calm line with "Details" collapsed → click
  "Details" → what is sent and what is NOT sent → File › Preferences… → "Send anonymous usage
  statistics" is checked under Language → uncheck it → it stays unchecked after a restart,
  and no entry appears again
- **TEST** t840 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Who saw the old list is not told again
- **WHEN** the app starts with a key and the stored choice `on` left by the previous version
- **THEN** no telemetry entry is posted, and the events carry the new properties
- **TEST** t885 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The multi-line notice keeps the live-scenario dump readable
- **WHEN** a notice with line breaks, quotes and a tab is posted while `KT_GEOM_DUMP` is set
- **THEN** the dump is valid JSON and the notice reads with ` | ` in place of each break.
  Found by the live check of telemetry-posthog: the first multi-line notice in the program
  made `geom.json` unparsable, and every live scenario waited for a frame it could not see
- **TEST** t843 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Sending never blocks the UI and never holds the exit
Events SHALL be sent from one background thread fed by a bounded channel; the UI thread only
enqueues events and bumps counters, which are atomics (or a map behind a lock taken only by
the bump and by the sender thread, never across I/O). The heartbeat timer SHALL run on the
sender thread (`recv_timeout`), not on the UI clock. The HTTP request SHALL use HTTPS to the EU
ingestion host (`https://eu.i.posthog.com/i/v0/e/`) with a connect timeout of 1 s and a total
timeout of 2 s. `on_exit` SHALL send `app_closed` only AFTER the recovery write (durability)
and SHALL wait for it at most 2 s in total; a failed or slow request is dropped silently (one
`journal::log` line), with no retry and no on-disk queue. A full channel drops the event
instead of blocking.
Why: invariant 12 (the UI does not wait on anything it does not draw, and an idle program
does not wake) and the durability order of `on_exit`. A telemetry server that is down must
look exactly like no telemetry.

#### Scenario: A black-hole server costs at most the budget
- **WHEN** the sender points at a local `TcpListener` that accepts and never answers, and
  `app_started` plus `app_closed` are sent, then the exit wait runs
- **THEN** enqueuing returns in under 1 ms each, the exit wait returns in under 2.5 s, and the
  process does not panic; against a listener that answers `200` the same pair arrives as two
  POSTs with JSON bodies holding `api_key`, `event` and `distinct_id`
- **TEST** t841 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: Only release builds carry the key
The project key SHALL enter the binary only at compile time through
`option_env!("KINETREN_POSTHOG_KEY")`; the source tree MUST NOT hard-code it in Rust code.
`src/scripts/release-build.sh` (and through it `make` and the release workflow) SHALL read
the committed public key file `src/packaging/posthog-key` and pass it into the container
build. `cargo build`, `cargo test`, `finish.sh`, kittest and the live scenarios build without
it and therefore never send.
Why: the owner's live scenarios and tests start the real `kinetren` dozens of times a day; with
the key in source every one of them would be a "user". The key itself is public (PostHog
project keys only allow writing events), so it may live in the repository — just not in a
build that tests run.

#### Scenario: The tree keeps the key out of dev builds
- **WHEN** the tree is checked
- **THEN** no `.rs` file under `src/` contains a `phc_` literal; `telemetry.rs` reads the key
  only via `option_env!("KINETREN_POSTHOG_KEY")`; `release-build.sh` passes
  `KINETREN_POSTHOG_KEY` into `docker run`; a debug test binary reports `key_present() == false`
- **TEST** t842 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: One PostHog person per install, identified on every start
Events SHALL NOT carry `$process_person_profile: false`. `app_started` SHALL carry `$set` with
the install's current properties (`$app_version`, `$os`, `$os_version`, `arch`, `lang`, the
environment keys of the environment requirement) and `$set_once` with `first_app_version`,
`first_os`. The person's distinct id is the install id; no other identifier SHALL be sent.
Why: the owner asked for identify (2026-10-28): the Persons list then shows each install with
its current version, system and hardware, and cohorts ("installs still on kt26.10", "Windows
without FFmpeg") become one filter. The person stays a random number — pseudonymous, not a
person — and GeoIP stays off; the project discards the IP (owner, 2026-10-22).
Reconsideration: telemetry-posthog D3 set `$process_person_profile: false` to keep events
anonymous; the owner's request for identify reverses it, the rest of D3 (no GeoIP, IP
discarded, random id) stands.

#### Scenario: The start identifies the install
- **WHEN** `app_started` is built for an install first seen on `kt26.10` / Linux, now `kt26.11`
- **THEN** it has no `$process_person_profile` key, `$set` holds exactly the person keys with
  `$app_version == "kt26.11"`, and `$set_once` holds `first_app_version` and `first_os`
- **TEST** t880 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: Instances on one machine are told apart
`$session_id` SHALL be a fresh UUID v7 per process (PostHog groups sessions only by v7 ids).
`app_started` SHALL carry `instance_seq` — the n-th start of this install, a counter in
`<data_dir>/telemetry-seq` — and `instances_running` — how many OTHER Kinetren processes are
alive at start, counted by exclusive locks on `<data_dir>/instances/<session>.lock` that each
process holds for its lifetime; a lock file nobody holds is stale and is removed. Activity is
per process: two instances report separate counters under their own session ids.
Why: the owner's example — two instances on one computer, one importing and playing, the other
closed almost at once (2026-10-28). Separate session ids already split the runs; the counters
show what each did, and `instances_running` says that they overlapped.

#### Scenario: Two processes, one install
- **WHEN** in a temp data dir instance A registers, then B registers while A holds its lock,
  then A releases and C registers; and a lock file left without a holder is present
- **THEN** A sees `instances_running == 0`, B sees 1, C sees 1 (B only; the stale file is
  removed), `instance_seq` is 1, 2, 3, and every session id is a valid UUID v7 with a
  non-decreasing time prefix
- **TEST** t881 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: Activity is counted, not narrated
The session SHALL count, without names: `active_s` (10-second slots with input or playback),
`playback_s` and `playback_starts`, `media_imported` by kind (`video`, `audio`, `image`,
`generator` — the kind is derived inside `telemetry.rs` from the media path, the path itself
never leaves the module), `clips_added`, `edits`, `undos`, `redos`, `projects_opened`, `saves`,
`exports` by outcome (`ok`, `failed`, `cancelled`) and `fx_added` by effect kind (the name from
our effect registry, never a user-given name). The counts SHALL be derived inside
`telemetry.rs` from the signals of the one door below — above all from the model COMMANDS the
apply wrappers already hold — not computed at the call sites.
Why: "what was this session spent on" is what the owner asked for; per-action events would
multiply the volume tens of times for the same answer. Deriving the counts from the commands
means one line per apply wrapper instead of a hook in every feature.

#### Scenario: Real UI paths move the counters
- **WHEN** the harness app with a recording telemetry gets a fixture video and an audio file
  dropped onto the window (each lands on the timeline as a clip), adds a Blur in the video
  event's FX window, plays for 2 s of fake time, stops, undoes once and saves
- **THEN** the counters read `media_imported {video:1, audio:1}`, `clips_added >= 1`,
  `fx_added {Blur:1}`, `playback_starts == 1`, `playback_s == 2`, `undos == 1`, `saves == 1`,
  `edits >= 3`, `active_s > 0`
- **PATH** drop a video and an audio file onto the window → both appear on the timeline → open
  the video event's FX window → "+ effect", type "blur", click Blur → the chain shows Blur →
  Esc → Space, the playhead runs; wait; Space, it stops → Ctrl+Z → Ctrl+S, the title loses
  its star; nothing else changes for the person — the counting is invisible
- **TEST** t884 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Rare milestones are events
`project_opened` SHALL be sent when a project is opened, imported or recovered, with `how`
(`open`, `import`, `recovery`, `new`), size buckets (`clips`, `tracks`, `media` in
`0`, `1-9`, `10-99`, `100-999`, `1000+`), `duration_bucket` (`<1m`, `1-10m`, `10-60m`, `>60m`)
and flags `has_reels`, `has_morphers`, `has_automation`. `export_finished` SHALL be sent when an
export ends, with `outcome` (`ok`/`failed`/`cancelled`), `container`, `video_codec`,
`audio_codec`, `width`, `height`, `fps`, `duration_bucket`, `backend` (`gpu`, or `none` when no video device was found and the export failed) and
`speed_x` (media seconds per wall second, one decimal). No project or file name is sent.
Why: these are rare and each answers a product question by itself (which projects people make,
whether exports succeed and how fast), so they earn their own events.

#### Scenario: Buckets and export properties
- **WHEN** the bucket function gets 0, 1, 9, 10, 999, 1000 and the durations 59 s, 60 s,
  3600 s, 3601 s; and `export_finished` is built from a cancelled GPU export of a 1920×1080
  30 fps H.264/AAC MP4 of 75 s that took 50 s
- **THEN** the buckets are `0`, `1-9`, `1-9`, `10-99`, `100-999`, `1000+` and `<1m`, `1-10m`,
  `10-60m`, `>60m`; the event holds exactly its keys with `outcome == "cancelled"`,
  `backend == "gpu"`, `speed_x == 1.5`
- **TEST** t883 (`src/apps/kt-app/src/telemetry.rs`)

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
(`$os_version`, `cpu_cores`, `ram_gb`, `ffmpeg_major`, `ffmpeg_source`) and NOTHING about the GPU: the
start leaves before any adapter exists, so a refusal key on its row would stay empty always (the
reviewer's word of 2026-12-24 07:45). The bad-GPU refusal is its own event — "The GPU refusal is its
own event" below. The first frame's `app_first_frame` SHALL carry the screen and GPU facts that are
known only then (`screen_scale`, `screen_w`, `screen_h`, `gpu_vendor`, `gpu_name`, `gpu_type`,
`gpu_backend`, `software_render`).

Why: "slow on my machine" and "won't open my video" reports become checkable against what the
machines actually are; `ffmpeg_source == missing` on Windows counts people stuck at the first
step. The screen and GPU facts moved from `app_started` to `app_first_frame` because they are
known only when the window is up (the owner's word «2. a» of 2026-12-24).

#### Scenario: The probe reads coarse facts and nothing personal
- **WHEN** the probe runs over an `os-release` sample (`NAME="Ubuntu"`, `VERSION_ID="24.04"`),
  an adapter description (`NVIDIA GeForce RTX 3060`, discrete, Vulkan), 16.4 GB of RAM, 12
  cores, scale 1.25, a 2560×1440 logical monitor and FFmpeg 7 from the system
- **THEN** it yields `$os_version == "Ubuntu 24.04"`, `ram_gb == 16`, `gpu_type == "discrete"`,
  `gpu_backend == "vulkan"`, `screen_w == 2560`, `ffmpeg_source == "system"`
- **TEST** t4835 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: Telemetry enters the application through one door
Code outside `telemetry.rs` SHALL talk to telemetry only through `telemetry::signal(Signal)` —
a free function that is a no-op when telemetry is off or not installed — plus the start-up and
UI plumbing that exists for the switch (`install`, `global`, the notice and hint texts, the
Preferences checkbox). `Signal` is a small enum of FACTS (`Commands(&[Command], &model)`, `Command`,
`Gesture` (one edit per gesture), `Undo`, `Redo`, `Saved`, `ProjectOpened(how, &Project)`,
`ExportEnded(&RenderJob)`, `Gpu(&AdapterInfo, software)`, `Frame { ctx, playing }`,
`CrashReport(&Path)`, `Exit`); classifying, counting, bucketing, building events and deciding what to send live in
`telemetry.rs` only. Each call site is ONE line, there are at most 16 of them, and the list is
kept by a guard test. `signal` MUST NOT block, perform I/O or allocate on the per-frame path
(`Frame`): it is a branch and atomic adds; other signals may take a short lock on the
counters' maps, never across I/O.
Why: the owner asked (2026-10-28) that telemetry not smear across the code — neat insertions,
handled in one module, without slowing the program. A fixed door plus a counted list of doors
keeps the next feature from adding its own telemetry code where it lives.

#### Scenario: The doors are counted
- **WHEN** the guard scans `src/apps/kt-app/src/**/*.rs` except `telemetry.rs` and the test
  modules for `telemetry::`
- **THEN** every occurrence is `telemetry::signal(`, `telemetry::Signal::`, `telemetry::install(`,
  `telemetry::global()`, a text helper (`notice_*`, `hint_text`), `telemetry::OpenHow` or a
  type in the checkbox code; the number of `signal(` call sites is at most 16 and equals the number listed in
  the test, so a new site is a deliberate edit of the guard; no file other than `telemetry.rs`
  builds JSON for telemetry or names a PostHog key
- **TEST** t887 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: A local PostHog stand-in checks the whole path
The test suite SHALL carry a local stand-in of PostHog's capture endpoint (an in-process HTTP
server answering `200 {"status":1}` on `POST /i/v0/e/`) that validates each request the way the
ingestion would reject it: JSON body, non-empty `api_key`, `event`, `distinct_id`; `properties`
an object; `$session_id` a UUID v7; `$set`/`$set_once`, when present, objects. A debug build
SHALL send to it when BOTH `KT_TELEMETRY_URL` and `KT_TELEMETRY_KEY` are set (the key variable
is read only by debug builds; a release build ignores both), so a live scenario can drive the
real `kinetren` without the real key and without reaching the internet.
Why: the owner asked for a simple test that the whole thing basically works against a local
PostHog (2026-10-28). A real self-hosted PostHog (ClickHouse, Kafka, Postgres, Redis) is far too
heavy for `cargo test` and the live run; a stand-in that checks what the ingestion checks, plus
the real binary in the live run, covers "it reaches PostHog in the right shape".

#### Scenario: The harness app speaks valid PostHog
- **WHEN** the harness app with an HTTP sink pointed at the stand-in starts, imports a synthetic
  video, plays and stops, and exits
- **THEN** the stand-in accepted, in order, `app_started` (with `$set`), `project_opened` or the
  counters' first heartbeat as applicable, and `app_closed` with `media_imported.video == 1` and
  `playback_starts == 1`; it rejected nothing; all events share one `distinct_id` and one
  `$session_id`
- **TEST** t888 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The real program reaches the stand-in
- **WHEN** the live run starts the real `kinetren` with `KT_TELEMETRY_URL` and `KT_TELEMETRY_KEY`
  pointing at a stand-in, opens a fixture project, plays two seconds, opens the bell and expands
  the telemetry entry, and closes the window
- **THEN** the stand-in holds valid `app_started`, `project_opened` and `app_closed` (counters
  with `playback_starts >= 1`) under one session id; the scenario's screenshots show the entry
  collapsed and expanded
- **PATH** start Kinetren → the bell has one unread entry → click the bell → one calm line with
  "Details" collapsed → click "Details" → the lists of what is and is NOT sent → close the window
- **TEST** live scenario `src/scripts/live/telemetry.py`

### Requirement: The load watch never calls uncounted work rest
A second in which a thread other than the watch's own holds 10 % of a core or more while no work counter
moves SHALL NOT read "at rest": the journal's LOAD record says "NO COUNTER MOVED" and
Diagnostics says that no counter moved. Model edits, project swaps and engine builds SHALL have work
counters (`model_edits`, `project_swaps`, `engine_builds`). The live scenario `idle` SHALL fail a pause
that holds such a thread.
Why: the owner's report read "at rest" at 196 % (its lines 482 and 512) while prefetch and the audio
render rebuilt the engine on every mouse move: the counters did not see that work, and the verdict
believed them. A tool made for proof must not hide what it was made to show.

#### Scenario: A busy thread with no counter
- **WHEN** a second has prefetch at 95 % and the audio render at 92 % of a core and every counter still, and another has only the watch's own tick
- **THEN** the first is not rest and reads "NO COUNTER MOVED", the second is rest
- **TEST** t1880 (`src/apps/kt-app/src/load_watch.rs`)

### Requirement: One local journal, stamped at the moment of the event
The program SHALL keep one journal, `telemetry-journal.log` in the data directory, that never leaves the
machine and that the usage telemetry never reads. Every record SHALL carry the local wall-clock time
with milliseconds and its offset, and the seconds since the process started, both taken when the event
happened by the code that saw it, not when the record is written or read. A record SHALL reach the file
before the next thing happens: one writer thread, blocked while nothing comes, appends each record with
no user-space buffer, so a killed process loses nothing it recorded; a panic flushes it. Past 2 MiB the
journal SHALL rotate into `.1` and `.2`. While nothing happens the journal SHALL cause no wake-up of
any thread. It SHALL hold no media content and no path beyond a file name.
Why: the owner, kkt-26.11.07b G6/G10: "I made deferred writing and I cannot tell you the exact
time"; "Did not think of making one common telemetry - take the playback journal and build it into the telemetry journal,
where both the load-report and playback and the actions would go in"; "telemetry != usage tracking in posthog".

#### Scenario: A record carries the time of its event
- **WHEN** an event is recorded at 10:00:00.250 by a fake clock and the clock has moved an hour before the line is written and read
- **THEN** the line says 10:00:00.250 and the monotonic offset of the event
- **TEST** t1960 (`src/apps/kt-app/src/tele_journal.rs`)

#### Scenario: A killed process keeps what it recorded
- **WHEN** a child process records lines, its writer has written them, and the child is killed with SIGKILL
- **THEN** the file holds every line whole, with no explicit flush or close
- **TEST** t1962 (`src/apps/kt-app/src/tele_journal.rs`)

#### Scenario: Rotation bounds the journal
- **WHEN** records pass the rotation size several times
- **THEN** there are at most the journal and `.1`, `.2`, each under the size plus one line, and the newest record is in the journal
- **TEST** t1963 (`src/apps/kt-app/src/tele_journal.rs`)

#### Scenario: At rest the journal costs nothing
- **WHEN** the journal's writer has nothing to write for a second and a half
- **THEN** its thread made no context switch in that time
- **TEST** t1964 (`src/apps/kt-app/src/tele_journal.rs`)

### Requirement: The journal holds the load, the playback, the notes and the person's actions
Into the journal SHALL go: each busy second of the load watch (threads, work counters, "NO COUNTER
MOVED") and the return to rest; every record of the playback black box as it is pushed (play, pause,
seek, loop region, direction, wrap, stall, underrun snapshot), a run of repeats as one record with
its count and the time of its last repeat; a summary at each stop of playback (length, V-fps, new
frames, skipped cells, rollbacks, underruns); the Diagnostics notes (underruns, eviction spikes,
no-read drops, low video hit, offline media) raised by the load watch at the second they happen; every
`kt-app.log` line, notice and export log line; and the person's actions: an edit by command name and
target, undo, redo, a window opened or closed, the effect selected in a chain, a project opened or
saved (by file name), and a mark he sets with Ctrl+Alt+M or the Diagnostics button, with an optional
note. Every existing record of the program SHALL either be folded in or have its reason to stay apart
written in the capability's design.
Why: the owner could not say what he did at "487 s PROBABLY"; the black box, the load report and the
Diagnostics log answered three halves of one question.

#### Scenario: An action shows up with its name
- **WHEN** an edit, an undo, a window opened and closed, a playback started and stopped and a mark with a note pass through the app's doors
- **THEN** the journal holds each in order with its name: the command, "undo", the window's title, PLAY and PAUSE with the summary, MARK with the note
- **TEST** t1961 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: The playback black box goes into the journal with its repeats closed
- **WHEN** the flight ring gets a play, a hundred identical wraps and a pause
- **THEN** the sink hands over play, one wrap, the run of a hundred with the time of its last repeat, and pause
- **TEST** t1965 (`src/libs/kt-engine/src/flight.rs`)

#### Scenario: The loop region the render thread starts with is pushed
- **WHEN** the player's loop region is set before the render thread's first pass (its priority request held until then, as the host's bus call outlasts the app's `set_loop_region` after the open)
- **THEN** the black box has a loop-region record with those bounds, so `trace loop` finds the loop's laps (found-defects 998)
- **TEST** t3639 (`src/libs/kt-engine/tests/render_region.rs`)

#### Scenario: A note is stamped at the second it happened
- **WHEN** the load watch's probe sees two new callback underruns and a no-read drop in one sample, with no UI frame
- **THEN** the journal has NOTE records stamped with that sample's time
- **TEST** t1966 (`src/apps/kt-app/src/load_watch.rs`)

### Requirement: A busy second records what each GPU pass cost
Every pass of every plan the preview, the offline engine and the export execute, and every dispatch of
the compute host, SHALL be timed on the device by a timestamp before and after it where the adapter
offers `TIMESTAMP_QUERY` (every device the program opens asks for it when the adapter has it, the
preview's eframe device included). The timestamps SHALL come back without a wait: with the frame's own
readback, or with a map a later frame collects. The load watch SHALL take the process-wide sum once a
period and, for a busy second in which anything composed, write one `GPU` record into the telemetry
journal at that second, after its `LOAD` record: the adapter, the frame size and the largest decode size
with the number of sources, the frames by who asked (preview, offline, export), the device time per
frame (the sum of its passes) and the span from the first pass's start to the last pass's end, then each
pass's mean and count named by effect and pass (`vhs_tape:s5-head-read`, `camera_isp:s07-demosaic`,
`composite`, `geometry`, `display`), the largest total first, then the compute host's jobs and
dispatches (`datamosh:search`). Diagnostics SHALL show the same record. Where the adapter has no
timestamps, a frame SHALL be timed from its submit to the device's "done" and the record SHALL say so.
A frame SHALL be counted by the device that composed it for the person: the window's device and,
where that device is the UI thread's alone (GL), the preview's own device count preview, whichever
path (present or read back) the frame took; that device's errors, trace description and calls in
flight SHALL name it `preview`.
Nothing SHALL be queried or recorded while nothing composes. `kt-cli preview` prints the record of its run.
Why: the owner, kkt-26.11.08 H9: "on my computer everything that could have - worked faster...
by a lot.."; his journal showed the UI waiting seconds on the integrated Radeon with no word of what it
ran; found-defects 108: no pass was ever measured on a real card. the root AGENTS.md, "The orchestrating session": "I am not going
to take measurements" — a normal run must carry the numbers.

#### Scenario: The passes add up to the frame
- **WHEN** three frames of a plan with VHS Tape over a second layer are read back and one goes through the export's ring
- **THEN** the sum holds four frames (offline 3, export 1) with their size, every tape pass by its name, two composites a frame, and the passes' totals equal the frames' device time to the nanosecond; the line's means times counts equal it within the rounding
- **TEST** t2020 (`src/libs/kt-gpu/tests/pass_time.rs`)

#### Scenario: The journal holds the GPU record of a busy second
- **WHEN** the load watch journals a busy second that carries the device's sum and then one that carries none
- **THEN** the journal holds LOAD, GPU at the same time with the adapter, sizes, frames and each pass's mean and count, then LOAD alone
- **TEST** t2021 (`src/apps/kt-app/src/load_watch.rs`)

#### Scenario: Nothing composes, nothing is recorded
- **WHEN** an engine is open and composes nothing, and again after a taken second
- **THEN** the sum is empty
- **TEST** t2022 (`src/libs/kt-gpu/tests/pass_time.rs`)

#### Scenario: The preview's own device counts its frames as the preview
- **WHEN** on GL the preview's engine off the window's device reads back two moments never shown before
- **THEN** the sum holds them as preview frames and none as offline or export, and its line says "preview"
- **TEST** t2747 (`src/libs/kt-gpu/tests/gl_context_holder.rs`)

### Requirement: A long UI frame names the stage that waited
The journal's note of a UI frame blocked for 100 ms or more SHALL list the frame's stages by their WALL
time (timeline, events, bin, centre, composite, windows; those of a millisecond or more), so a wait —
a lock, a file, the device — is named by its stage even when the thread spent no processor time in
it. The live harness's geometry dump SHALL be written by a thread of its own, so the harness does not
put a file write into the frame it measures.
Why: the owner's journal (kkt-26.11.08 H9) said a frame stood 4.5 s and not where; the per-stage
processor time cannot see a wait. Measuring this change on his project, the note named the timeline
stage, and inside it the harness's own dump: one write stood 10–20 s on a disk busy with the
sidecar's fsyncs.

#### Scenario: A frame whose timeline stage waits
- **WHEN** a frame's timeline stage waits 5 ms without work and its centre stage takes under a millisecond
- **THEN** the frame's wall breakdown names the timeline with at least 5 ms and names neither the centre nor the frame itself
- **TEST** t1846 (`src/apps/kt-app/src/ui_wait_tests.rs`)

### Requirement: One structured trace of the run, typed and joined by ids
The program SHALL record a structured trace beside the text journal: typed fixed-size records (an event,
the time since the process started in nanoseconds, a duration for a span, an id, a cause and the
event's numbers), the names they use written once per file, in bounded ring files under
`<data>/trace` (segments of 8 MiB, all runs within 128 MiB, each segment readable alone). A preview
frame's id SHALL ride with every request it makes: its decode requests, its stream stage's run and its
compute jobs carry it as their cause, and a cache key's id is the same number in the frame's wait, the
request, the decoded entry and the eviction (whose cause is the key that pushed it out). Every
subsystem that waits or keeps SHALL record: the preview frame's life (asked, superseded, planned,
waiting — decode, lock, device —, executed with its kept-composite hit or store, its layers, done,
shown or dropped and why), the "Loading" scrim, playback state changes, the decode queue, cache
evictions, stream stages and their memo, the compute host, the executor's kept composites and pipeline
warm-ups, the audio render and the kept mix's decision, prefetch passes, jobs (thumbnails, effect
thumbnails, reel previews, posters, analysis, export), UI frames of 50 ms or more, edits and what they
invalidated, the load watch's busy seconds; and the machine: processor, cores, memory, OS, and for each
device a role opens its adapter, driver, features and limits. Recording SHALL never wait: a lock-free
ring, no allocation after a thread's first record, a full ring drops and the writer says how many; the
audio callback records nothing. At rest the trace SHALL cause no wake-up. It never leaves the machine.
Why: the owner, kkt-26.11.09 I6/I7: "your logs are a mess, very unstructured logs";
"telemetry should be such that you can understand what is happening to you, without mouse fiddling back and forth
between versions or whatever nonsense you are offering me with the stand".

#### Scenario: Records come back whole, in time order, threads and names resolved
- **WHEN** three named threads record requests with a frame as their cause, a span with an interned kernel name, and a journal line
- **THEN** the files read back every record with its fields, in time order, the threads and the name resolved, the span with its length, the journal line and the machine's facts present
- **TEST** t2140 (`src/libs/kt-time/src/trace/tests.rs`)

#### Scenario: The ring files are bounded and each reads alone
- **WHEN** records pass the segment size many times under a small budget
- **THEN** there are several segments within the budget plus one segment, each names its threads and names, and the newest record is kept
- **TEST** t2141 (`src/libs/kt-time/src/trace/tests.rs`)

#### Scenario: At rest the writer sleeps
- **WHEN** nothing is recorded for a second and a half
- **THEN** the writer thread made no context switch; one record then wakes it and is written
- **TEST** t2142 (`src/libs/kt-time/src/trace/tests.rs`)

#### Scenario: Recording never waits and never allocates
- **WHEN** the writer is held and more records are made than the ring holds; and, in a binary of its own, ten thousand records are made after a thread's first
- **THEN** recording returns at once, the lost records are counted and the writer records how many; the records made no allocation
- **TEST** t2143 (`src/libs/kt-time/src/trace/tests.rs`, `src/libs/kt-time/tests/trace_alloc.rs`)

#### Scenario: A frame is joined to the decode it waited for
- **WHEN** the preview asks for a frame whose layer is not decoded, through the real player on model decoders
- **THEN** the frame's wait names a key, the request of that key names the frame as its cause and went out from the compose thread, the media worker decoded the key on its own thread, and the plan, the executor and the answer name the frame
- **TEST** t2144 (`src/libs/kt-engine/tests/decode_storm.rs`)

### Requirement: The trace answers questions through a query tool
`kt-cli trace [<dir|file>] [--run N] <question>` SHALL answer from one run's trace, with times in the
journal's seconds since the start: `summary`; `loading [from to]` — each stretch the preview waited for
a picture (the UI's scrim records, else a tick asked until a complete frame of it, 180 ms or more), its
waits ranked by time (the decodes waited for and whether they were evicted again, the stream history,
compute by kernel with device time, the stream memo's evictions, plans, the executor, locks, the device,
warm-ups, builds, prefetch passes), the critical path of its last composite and the journal around it;
`loop` — per lap of a loop region the frames kept and composed, the kept mix's replays, and for every
frame composed again on a later lap why (evicted, its key changed and which layer, a held stream frame,
the slow device, incomplete, never kept); `during <from> <to>`; `slow [n]` with each frame's critical
path; `frame <id>`; `machine`; `dump` as JSON lines; `chrome <out.json>` for Perfetto.
Why: the owner asked for telemetry the orchestrator reads to understand a run; a record nobody can
query is the ASCII log again.

#### Scenario: Why the preview was Loading
- **WHEN** a paused frame waits two seconds: three composites, a decode, a history of 60 positions computed by the prefetch thread with 60 compute jobs
- **THEN** one stretch with the three composites, the stream history ranked first, the compute kernel and the decode next, and the last composite's critical path; with the UI's scrim records, the scrim decides the stretch
- **TEST** t2146 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: Pass by pass over a loop
- **WHEN** three laps over three moments: kept on the first, one evicted and one whose key moved on the second, all kept on the third; the kept mix replays once and misses once in the lap's context
- **THEN** the laps' counts, "evicted from the kept composites", "the frame's key changed", "lap context never kept", and the third lap all kept
- **TEST** t2147 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: The slowest frames carry their critical path
- **WHEN** the slow question is asked of a run whose slowest frame ran three compute jobs
- **THEN** that frame comes first with its length, its stream stage, its compute and its executor lines
- **TEST** t2148 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: A window, a frame, and the exports
- **WHEN** a window, one frame, a dump and a Chrome export are asked
- **THEN** the window names the busy threads and the jobs, the frame tells its decode's story, every dump line is JSON, and the Chrome export parses with its threads named and spans as complete events
- **TEST** t2149 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The trace says what the scheduler ran, paused, cancelled, and what a must-not-wait thread waited for
Every scheduled job SHALL be recorded when it is posted (its class, its lane, who posted it), when
it runs (a span with its time in the queue and its outcome; the job's own records carry it as their
cause) and when it is cancelled (the reason); every pause and resume of the background classes
SHALL be recorded with its reasons and the jobs waiting. The UI thread and the audio render thread
SHALL count every blocking call they make — a file open, an fsync, a thread join, a renderer build,
a sidecar open — and record it with its length. `kt-cli trace during` SHALL name them: a job by its
class and lane, a pause, a resume, a cancel by its lane, a blocking call by its thread and kind.
Why: the engine audit of 2026-11-08 M3/M10: nothing knew what background work ran, and nothing stopped the
next panel from calling a blocking API on the UI thread — "no type, lint or counter".

#### Scenario: Every job and pause is traced
- **WHEN** a job runs and records something, a queued job is cancelled, and a vote goes up and down
- **THEN** its post, run (done) and its record with it as the cause are in the trace, the cancel names its reason, the pause and the resume are there
- **TEST** t2234 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: Blocking calls are counted on the marked threads only
- **WHEN** an unmarked thread and the UI thread each make blocking calls, and another thread makes one
- **THEN** only the UI thread's are counted, by kind
- **TEST** t2235 (`src/libs/kt-time/src/block.rs`)

#### Scenario: The query names them
- **WHEN** a window holds a visible thumbnail job, a pause, a cancelled analysis job, a resume and an fsync on the UI thread
- **THEN** `during` lists each by class and lane, the pause and the resume, the cancel by lane, and the UI thread's fsync
- **TEST** t2243 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: At rest nothing wakes on a clock
No thread of the program SHALL wake on a timer at rest. The scheduler's workers park until a post,
a resume or an exit; the load watch parks after five quiet seconds until a work counter moves (a UI
frame included; the bench keeps sampling); telemetry's sender sleeps on its channel once a heartbeat
finds nothing new, until the next counted activity; the media watch looks at the files on the
opening, a focus change and play or stop, never on a clock and never on a pointer move. A pointer
over a still place SHALL start no job. On a settled pause of the heavy showcase none of the
engine's, the scheduler's or the services' threads makes a context switch.
Why: the owner, 2026-11-07: "WHY ARE THE AGENTS NOT ORDERED TO TEST THIS?!?"; the engine audit of 2026-11-08
§2b counted seven timers at rest (rows 122, 174).

#### Scenario: The pool sleeps at rest
- **WHEN** nothing is posted for a second and a half
- **THEN** no worker of the pool makes a context switch
- **TEST** t2233 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: A parked watcher wakes on work only
- **WHEN** a watcher parks until work moves and nothing is counted for 300 ms, then one count
- **THEN** it stays parked, then wakes
- **TEST** t2241 (`src/libs/kt-time/src/work.rs`)

#### Scenario: A settled pause wakes none of our threads
- **WHEN** the heavy showcase project has gone quiet after opening and stands paused for five seconds
- **THEN** the work counters stand still, the trace grows by nothing, and none of the engine's, the scheduler's or the services' threads made a context switch
- **TEST** live `idle` (`src/scripts/live/idle.py`)

#### Scenario: A quiet session's telemetry sleeps
- **WHEN** a heartbeat carried one activity and the next found nothing new; then another activity
- **THEN** the sender sleeps and sends nothing; the activity wakes it and the next beat carries it
- **TEST** t2242 (`src/apps/kt-app/src/telemetry.rs`)

### Requirement: Every ring decision is in the trace
Every admission to a ring SHALL be recorded with its class, the device time it predicted, the time it
waited and the ring; every cut piece and every stopped stream history SHALL be recorded too, with the
frame or job they belong to as the cause. `kt-cli trace gpu` SHALL report, per ring and per class,
submissions and compute jobs per second, admission waits and pieces, and the display's present
latency, and SHALL mark the ring that carries the display and a ring that fronts the person's frame
without one (the slow route; the preview's own device on GL).
Why: the engine audit of 2026-11-08 §2b — "every job is counted per class"; row 134 asked whether the
look-ahead's Datamosh submissions fell, which only a count by class answers.

#### Scenario: The query reports the ring by class
- **WHEN** a window holds admissions of classes now and near on one ring, a cut frame of three pieces, a stopped history and three display presents
- **THEN** `gpu` lists per class the admissions, the waits and the submissions per second, the pieces of the cut frame, the stop, and the presents' latency; the display's ring is marked as carrying the display and a ring admitted as fronting the person's frame says so
- **TEST** t2263 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The trace names a stream schedule's compile and the memo's sizing
The structured trace SHALL record each compile of a stream kernel's schedule (`stream_plan`: the
positions compiled and the positions held after it) and each sizing of the preview's stream memo
(`stream_memo_cap`: the bound, the loop's positions, the memory available then).

Why: the owner's run must say when a schedule was compiled and why the memo held what it held
(structured-telemetry; stream-layout-per-build).

#### Scenario: A compile is a record
- **WHEN** a stream layout with a cell is asked about a position, then about an earlier one, then about a later one
- **THEN** the trace holds two `stream_plan` records, the second starting where the first ended; the earlier position compiled nothing
- **TEST** t2277 (`src/plugins/fx-video-codec/tests/schedule.rs`)

#### Scenario: A sizing is a record
- **WHEN** the preview's memo is sized for a loop
- **THEN** one `stream_memo_cap` record carries the bound and the loop's positions
- **TEST** t2275 (`src/libs/kt-engine/tests/stream_memo.rs`)

### Requirement: The trace names the memory ledger's budget and every grant
The structured trace SHALL record each sizing of the memory ledger (`mem_budget`: the growth budget,
what is granted, the memory available then, whether an export claims it) and each grant that changed
(`mem_grant`: the tenant, its want, its new cap, what it holds). An unchanged sizing SHALL write
nothing. `kt-cli trace memory` SHALL print them in order, and each tenant's last cap and bytes.
Why: the owner's run must say why a loop was or was not kept whole — which cache held what and how much
the machine allowed (memory-ledger).

#### Scenario: A sizing is a record and the query reads it
- **WHEN** a trace holds two ledger sizings, the second taking back a stream grant, and a sizing that changed nothing
- **THEN** it holds two `mem_budget` records and the changed `mem_grant` records only; `kt-cli trace memory` prints both sizings and the stream tenant's last cap
- **TEST** t2300 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: A long frame says how long it waited for a processor
A UI frame of 100 ms or more SHALL be noted with how much of it the UI thread stood ready with no
processor (Linux: the run-queue wait of `/proc/thread-self/schedstat`), beside its stages' wall time. A
check of "no frame was blocked" SHALL judge the frame's wall time less that wait.
Why: at load 142 the live `ui_wait` saw a frame of 410 ms (centre 408 ms) whose work was 10 ms: the
machine's, not a lock's; nothing in the note told the two apart.

#### Scenario: The run-queue wait is read apart from a sleep
- **WHEN** the thread sleeps 50 ms; then spins with four times as many spinning threads as cores
- **THEN** the sleep adds under 50 ms of run-queue wait; the contention adds some
- **TEST** t2215 (`src/apps/kt-app/src/ui_wait_tests.rs`); live `ui_wait`

### Requirement: A recheck of kept moments asks the interface for no frame
While kept moments presented before an edit are rechecked against the new plan, the timeline SHALL ask
for no frame of its own; the preview's thread wakes the UI after each pass of the check.
Why: the timeline asked for the next frame on every frame while the check was pending, and on a
loaded machine the program ran ~150 frames a second "at rest" for seconds (live `edit_drag`,
`cached_range`, `idle`; found-defects 133, 170).

#### Scenario: A pending recheck
- **WHEN** kept moments are pending a recheck and two frames run
- **THEN** none of the repaint causes of the second frame comes from the timeline
- **TEST** t2217 (`src/apps/kt-app/src/ui_wait_tests.rs`); live `edit_drag`, `cached_range`, `idle`

### Requirement: The trace carries the process's memory and the frames cache's sizing
The structured trace SHALL record each sizing of the preview's decoded-frame cache (`frames_cap`: its
bound, the look-ahead window's bytes, the loop's bytes, the preview quality), and, once per busy second,
the process's resident memory with the ledger's sum and the memory available (`mem_sample`) and each
tenant's bytes and bound (`mem_used`) — only what moved by a megabyte since the last sample. A second at
rest SHALL write none of them. `kt-cli trace memory` SHALL print the sizings, each tenant's bytes at the
last busy second, the process's peak with the caches' part and the rest, and the frames cache's
evictions a second.
Why: found-defects 397 — the owner's 4.7 GB had no record: the ledger accounted 1.4–3.7 GB and nothing
said what the rest was or when it grew (kkt-26.11.10 J4).

#### Scenario: A busy second writes what moved, a still one nothing
- **WHEN** a sample follows a change of the frames' bytes, then a sample with nothing moved, then one after the frames moved again
- **THEN** the first writes the process's record and every tenant's; the second writes nothing; the third writes the process's record and the frames' alone
- **TEST** t2395 (`src/libs/kt-time/src/mem.rs`)

#### Scenario: The query names the frames cap and the whole process
- **WHEN** a run holds a frames cache sizing, two process samples, a tenant's bytes and evictions over two seconds
- **THEN** `trace memory` prints the sizing's bound, window and loop, the tenant's bytes against its bound, the process's peak with the caches' part and the rest, and the evictions with the worst second
- **TEST** t2396 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: The process's resident memory is read
- **WHEN** the process touches 64 MB more
- **THEN** its resident memory, read on Linux and Windows, grows by at least 48 MB
- **TEST** t2399 (`src/libs/kt-gpu/src/memory.rs`)

### Requirement: The trace says when a compute submission ran on the device, on the CPU clock
Every compute job SHALL leave a record of when its submission was made and when its first dispatch
started and its last ended on the device, both on the trace's own CPU clock: the device's timestamps
mapped through a calibration (a timestamp written by an otherwise empty submission, bracketed by the
CPU clock before the submission and after its completion; the narrowest bracket of the recent ones
wins, and the record carries its width as the error). A device without timestamps SHALL say so in the
record instead of a start. `kt-cli trace gpu` SHALL report, per class, how long submissions waited
before their device start and how long the device took, so a late start (a queue behind other work)
is told from a late completion signal.
Why: found-defects 398 — his trace could not tell whether a 46 ms round trip for a 0.2 ms job was spent
waiting to start or waiting to be told it had finished.

#### Scenario: A start lies between the submission and the completion
- **WHEN** compute jobs run on a device with timestamps, one after another and behind a long job
- **THEN** each record's device start is at or after its submission minus the calibration error and its end at or before the moment its buffers came back plus the error; the job behind the long one starts late by about the long one's device time; `trace gpu` prints the start delay per class
- **TEST** t2357 (`src/libs/kt-gpu/tests/compute_start.rs`), t2362 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The trace names each batch of a stream history walk
Each submission of a stream history walk SHALL be a `stream_walk` record: its first position, the
positions in it, the pictures it read back and the checkpoints it kept; `kt-cli trace loop` SHALL count,
per lap, the positions computed and the distinct positions among them.
Why: found-defects 394 — "1413 positions computed, 618 distinct" had to be reconstructed by hand from
job records.

#### Scenario: A walk is its batches
- **WHEN** a 40-position mosh is walked cold in batches
- **THEN** the trace holds one `stream_walk` record per submission whose positions sum to 40, and `trace loop` reports 40 computed, 40 distinct
- **TEST** t2363 (`src/plugins/fx-video-codec/tests/walk.rs`), t2364 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The Loading record names a stream catch-up
The trace's `loading` record SHALL carry, when the scrim comes, the positions a stream stage of the frame
on screen still lacks (zero when the frame waits for something else), and `kt-cli trace loading` SHALL
say for such a stretch that the stream history was catching up and by how many positions. Records of
older builds that carry the held flags SHALL still read.
Why: kkt-26.11.10b K1/K2 — Loading now stands where a held picture was; his next trace must tell a
catch-up from a missing decode without reading the stream records by hand.

#### Scenario: A Loading stretch over a catch-up says so
- **WHEN** a trace holds a `loading` record that came with 37 positions short, then one that came with none, each closed by its going
- **THEN** `trace loading` reports the first stretch as the stream history catching up 37 positions and the second without it
- **TEST** t2417 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: Every piece of device work says when it ran and who ran it
Every piece a compute job is cut into SHALL leave its own `gpu_start` record — its submit, its first
dispatch's start and its last's end on the device, on the trace's clock — from a timestamp set of its own
job: concurrent jobs SHALL NOT share a query set (a pool made up front; a job finding none free runs
untimed). Every piece the device runs and every CPU span that does a device's work SHALL leave a `gpu_exec`
record naming its executor. The model's edit record SHALL carry the model's revision. `kt-cli trace gpu`
SHALL report a walk's admission share (admission waits over the job's wall) and the device's idle gaps
between consecutive pieces.
Why: found-defects 486 — `GpuStart.a` was the job's last submit, `b` came from a query set every job shared
(a prefetch job's start equalled the compose job's; up to 27 ms of error), `Edit.a` was always 0, and no
record said which executor ran a piece.

#### Scenario: Concurrent jobs keep their own starts
- **WHEN** two compute jobs run at once on two threads, one cut into pieces
- **THEN** each piece has a `gpu_start` whose submit is its own and whose device start is at or after it, no two jobs' records share a start, and each piece has a `gpu_exec` naming the device
- **TEST** t2437 (`src/libs/kt-gpu/tests/compute_start.rs`)

#### Scenario: The report tells admission from device
- **WHEN** `trace gpu` reads a trace of a cut job whose pieces waited for admission and ran with gaps
- **THEN** it prints the walk's admission share and the device's idle gaps between pieces per class
- **TEST** t2438 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: An edit names its revision
- **WHEN** the player takes a project at a model revision
- **THEN** the `edit` record carries that revision in `a` and the player's version in `b`
- **TEST** t2439 (`src/libs/kt-engine/tests/player_trace.rs`)

### Requirement: The trace names the machine the load report described
Every run's trace SHALL carry, as machine facts at the head of every segment, what the load report's
header said: each adapter the machine offers (`adapter.<i>`: name / kind / backend / vendor:device),
the cards the monitors hang off (`monitors`, "unknown" where the system does not say), the power
choice the UI and offline work run on (`power`), the run's start in local time with milliseconds and
its offset (`clock`), and the FFmpeg the run loaded (`ffmpeg`). The editor SHALL record the devices at
its start from the one adapter listing it makes before the window's device opens; `kt-cli --trace`
SHALL record them too. `kt-cli trace machine` SHALL print the run's label and its start (UTC) before the facts,
`summary` SHALL end with the same lines, and `dump` SHALL start with one JSON line holding them. No
`load-report.txt` SHALL be written. The Diagnostics load section's button SHALL open the trace
folder `<data>/trace` (made if absent).
Why: the owner, kkt-26.11.14 M3: "the load report moves into the trace; `load-report.txt` goes; the
button opens the trace folder". found-defects 487: the header's facts were only in a file nothing
read.

#### Scenario: The machine facts from what was read
- **WHEN** the facts are built from an integrated Radeon and llvmpipe, the monitor on the Radeon, LowPower; and from nothing, HighPerformance
- **THEN** `adapter.0` and `adapter.1` name each with kind, backend and PCI ids, `monitors` names the Radeon, `power` LowPower; with nothing, only `monitors` "unknown" and `power`
- **TEST** t2570 (`src/libs/kt-gpu/src/context.rs`)

#### Scenario: The trace's clock is local time with its offset
- **WHEN** the start 2025-11-07 07:00:00.250 UTC is written at +03:00, -05:30 and 0
- **THEN** it reads 10:00:00.250+03:00, 01:30:00.250-05:30 and 07:00:00.250+00:00
- **TEST** t2571 (`src/apps/kt-app/src/tele_journal.rs`)

#### Scenario: The query shows the machine
- **WHEN** a run carries the clock, the cores, two adapters, the monitors and the power choice
- **THEN** `machine` names the run, its UTC start and every fact; `summary` carries the same lines; `dump`'s first line is JSON with the facts, then one line a record
- **TEST** t2572 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: The button opens the trace folder
- **WHEN** Diagnostics is open and its load section's button is clicked with no trace folder yet
- **THEN** the button reads "Open the trace folder", the folder exists after the click, and no `load-report.txt` is in the data directory
- **PATH** open Diagnostics (toolbar) → the Performance section shows the processor's second and the button "Open the trace folder" → click it → the file manager shows `<data>/trace`
- **TEST** t2573 (`src/apps/kt-app/src/diag_tests.rs`)

#### Scenario: The real program's trace names its machine
- **WHEN** the live `idle` scenario opens Diagnostics on the heavy showcase and clicks the button
- **THEN** the program asked to open `<data>/trace`, `kt-cli trace <data>/trace machine` names `adapter.0`, `monitors`, `power` and `clock`, and no `load-report.txt` exists
- **PATH** the heavy showcase open → toolbar "Diagnostics" → "Open the trace folder" → the trace folder opens
- **TEST** live `idle` (`src/scripts/live/idle.py`)

### Requirement: A stale calibration places no device time
A compute job that finds another job calibrating SHALL go on without waiting, and SHALL NOT place its
device-time records on a calibration older than its age: such a record says it has no position
(`aux` = u32::MAX − 1) and is counted (`compute::stale_records`). Reading the calibration SHALL NOT
wait for one in progress. The next job calibrates again.
Why: found-defects 562 — gpu-leftovers D1's `try_lock` let such a job record on the older
calibration, which places its device times on a drifted clock.

#### Scenario: A job past the calibration's age while another calibrates
- **WHEN** the calibration is 11 s old, another job holds it, and a job runs with the trace recording
- **THEN** the job's `gpu_start` records carry no position, the stale count grows, and the next job places its record
- **TEST** t2623 (`src/libs/kt-gpu/tests/compute_start.rs`)

### Requirement: A loop's report names a moment's key by its complete composites
`kt-cli trace … loop` SHALL compare a moment's key on a later lap only with a COMPLETE composite of it on an
earlier lap; a moment complete for the first time SHALL read as never kept, not as a changed key.
Why: kkt-26.11.16 — his trace read 6–25 moments a lap as "the frame's key changed"; every complete composite
of a moment had one key, the earlier record was an incomplete composite.

#### Scenario: An incomplete lap is not a key change
- **WHEN** a moment is composed incomplete under one key on a lap and complete under another on the next
- **THEN** the report gives "never kept on an earlier lap", not a changed key
- **TEST** t2760 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The trace says where an export's time went
`kt-cli trace … export` SHALL report each export of a run: its frames, the timeline it covered against its
wall (the real-time factor), the serial or pipelined form, each stage busy at all with its share of the wall,
and how long its submissions waited for admission on the device rings, with the pieces cut and whether a
display shared the device. It SHALL state the device's own time a frame (from the export's timed frames),
the readback ring's depth, the most and the mean frames in flight and a frame's time from submission to
collection — or, for a run recorded before those records, how long a collect waited — and the run's render
log lines (`EXPORT` journal records) within the export. A run without an export SHALL say so.
Why: kkt-26.11.15 N3 — the owner's render is slower than his preview; on his iGPU the export's frames are
admitted last on the ring the display shares (loop-laps-regression D2), and only his run can say whether
that, the work at nine times the preview's pixels, or a stage costs his render the time. kkt-26.11.18 T3:
his simple region took 52.7 ms from submission to readback for 1.06 ms of device work, which only the
device time beside the latency shows; T4: the render's lines belong to the one trace he sends.

#### Scenario: An export read back from its records
- **WHEN** a run holds an export's stage records (compose 18 s, device wait 15 s, an idle readback, a 20 s wall over 10 s of timeline), two of its admissions on a ring with a display and a cut piece, and an admission of the preview before it
- **THEN** the report reads 0.50× real time with four frame workers, compose 90 % and device wait 75 % of the wall, no readback line, two submissions that waited 3 s (15 % of the wall) with one piece cut beside a display; a run with no export says there is none
- **TEST** t2791 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: The export view states the device time, the ring and the render's lines
- **WHEN** a run holds an export with three timed export frames of 1, 1 and 4 ms, its ring record (depth 16,
  at most 12 in flight, 30 summed over 3 submissions), its latency record (150 ms over 3 frames), two
  `EXPORT` journal lines inside it and one after it; and a second run's export without ring records but
  with three `export_frame` spans of 10, 15 and 20 ms
- **THEN** the first report says 1.00 ms a frame of device work (p50 of 3), up to 12 in flight of 16 (mean
  10.0), a frame back 50.0 ms after its submission, and lists the two lines inside the export and not the
  later one; the second says a collect waited 15.0 ms (p50 of 3)
- **TEST** t2962 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: `trace gpu` reads a compute job's pieces as one job
`kt-cli trace … gpu` SHALL read the device records of a compute job's pieces as ONE job: the records a
job's span holds on its thread. The wait for the job's buffers SHALL be read from its LAST piece's device
end to when its records were written; a record outside any job's span is a job of its own.
Why: found-defects 693 — every piece's record carries its own instant, and keyed by the instant every piece
counted as a job's last one: the admission waits between a Datamosh job's pieces read as "buffers after end
p50 607 ms p95 1990 ms" on the owner's trace, where the job's buffers came back p50 37 ms after its end.

#### Scenario: A job's pieces read as one job
- **WHEN** two near jobs of five pieces each, 100 ms apart, end 3 ms before their buffers come back, and their records are written a microsecond apart
- **THEN** the report counts ten pieces on the device and reads the buffers after the end at 3 ms, p50 and p95
- **TEST** t2863 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The trace says how busy the device was while frames were missing
Every preview, offline or export frame whose pass timestamps come back SHALL write a `GpuFrame` trace
record (`a` its device nanoseconds — the sum of its passes, `b` its span from the first pass's start to the
last pass's end, `aux` its role) when the timer harvests it. `kt-cli trace loop` SHALL print for every lap
the device's busy share (the device nanoseconds of the frames harvested in the lap over the lap's wall),
and, over the laps that had a moment not kept, the share "while frames were missing"; `kt-cli trace gpu`
SHALL print the run's frames and their device time.
Why: the architecture review of 2026-11-17 §2 — a performance change was accepted when the mechanism found
in the owner's trace was gone, never by the property he notices: on his iGPU the card was 4–26 % busy while
frames were missing. render-ahead is accepted by that share.

#### Scenario: A lap reads its device share
- **WHEN** a trace holds two laps of a loop, the first with moments not kept and frames of known device time harvested in each
- **THEN** `trace loop` prints each lap's device share as the harvested device time over the lap's wall, and the share while frames were missing over the first lap alone
- **TEST** t2926 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: A loop's report says why moments ahead were not kept and how long work waited for its ring
Every render-ahead job record SHALL say what came of its moment (`b`: 0 kept, 1 incomplete, 3 refused by the
display's memo, 4 short of its stream history). `kt-cli trace loop` SHALL print for every lap, beside the
producer's kept and composed counts, how many were short of the history, incomplete otherwise and refused,
and the sum of the waits of the ring admissions in the lap with their count.
Why: kkt-26.11.18 T2 — "6 kept of 68 composed" did not say why; the dump had to be read record by record to
find that every one was a stream stage short of its history, and that the device stood idle while each
history piece waited for an empty ring.

#### Scenario: A lap says why moments ahead were not kept
- **WHEN** a lap holds five render-ahead jobs (one kept, two short of the history, one incomplete, one refused) and two admissions that waited 0.3 and 0.4 s
- **THEN** `trace loop` prints "1 kept of 5 composed" with "2 short of the history, 1 incomplete, 1 refused by the memo" and "ring waits 0.7 s over 2"
- **TEST** t2932 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The close is in the trace
A close that goes on SHALL write the journal's `close asked` and a `Shutdown` record (`ASKED`); every wait
of the close SHALL write a `Shutdown` span (`aux` who, `dur` how long, `b` 1 when it was left behind); the
durability point (`DURABLE`), eframe's return (`RETURNED`) and a forced exit (`FORCED`, naming what was
still waited for) SHALL be recorded too. The trace SHALL be flushed after `on_exit`, after eframe returns
and before a forced exit. `kt-cli trace … shutdown` SHALL print the close, its waits and what each thread
did after the close was asked; a run without a close SHALL say so with its last record.
Why: close-while-busy (kkt-26.11.18 T1): the owner's three traces of 2026-11-18 had no word of the close —
nothing recorded it, and a clean exit never flushed the writer's last batch — so a close that hung could
not be told from a kill.

#### Scenario: A close's waits are named
- **WHEN** a close joins a thread past its bound and another within it
- **THEN** both waits are `Shutdown` records with their names, durations and outcomes
- **TEST** t2950 (`src/libs/kt-time/src/shutdown.rs`)

#### Scenario: The live close is read back
- **WHEN** the live scenario closes the busy program
- **THEN** `kt-cli trace shutdown` of its run prints "the program closes" and no forced exit
- **TEST** t2954 live scenario `src/scripts/live/close_busy.py`

### Requirement: The trace says what the disk prerender did
Every restore of a moment from disk into the display's memo, every write, every eviction, every moment the
prerender measured (heavy or light), every moment it abandoned and every scan for the bars SHALL be a
`render_cache` record (`aux` the kind, `a` the tick, `b` bytes or device ns, `c` the durable key).
A written or evicted segment's record SHALL carry its moments and bytes, a written one the encoder's name;
a store that opens no encoder SHALL record why. `kt-cli trace cache` SHALL print per kind the count and the
bytes, the moments and segments written with their encoders, the moments restored per lap of a loop, the
prerender's heavy and light moments with their device time, why it stopped (input, Play, an export, the
cap, nothing left, no hardware encoder) and the reason the cache writes nothing.
Why: kkt-26.11.17 S5 — the work the program does by itself at rest must be readable from the owner's trace
(owner, 2026-11-09: diagnose from structured telemetry), or a busy machine at rest is a complaint nobody can
place.

#### Scenario: `trace cache` reads the tier's work
- **WHEN** a run holds two prerendered heavy moments, a light one, an abandon by input, a segment of two moments written by `h264_vaapi`, an eviction of four moments and three restores in one lap of a loop
- **THEN** `trace cache` prints the counts and bytes per kind, "written 2 moments in 1 segments (… encoder h264_vaapi)", "3 restored" for the lap, the heavy and light moments with their device times and "stopped: input 1"
- **TEST** t2987 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: A kt-app test process that dies natively leaves a raw report
A kt-app test process SHALL install the native-crash handler when it installs the plugin set, writing
the raw report to `<temp>/kt-test-crashes/<binary>-<pid>.raw` with the test's arguments in its header.

Why: found-defects 695, 785, 784 — reel scene tests died at exit ("double free or corruption", SIGSEGV)
under loaded full runs and left only their signal (poster-from-kept D3).

#### Scenario: An aborting test process leaves its report
- **WHEN** a kt-app test process installs the plugin set and aborts
- **THEN** a raw report of that binary names signal 6 and the test
- **TEST** t2979 (`src/apps/kt-app/src/plugins.rs`; Linux only — kt-crash's handler is Linux's and the test is
  compiled on Linux only, found-defects 1046)

### Requirement: The trace names each cache of the project folder
Every cache of the project's cache folder SHALL report to the trace:
- its bytes at open and after each drop;
- its hits and misses;
- each drop with its reason (the cap, the disk, a quota, another build, a broken entry).

The place of the folder and the reason for a fallback SHALL be a record of their own. `kt-cli trace cache`
SHALL print them per cache beside the prerender's records. `kt-cli cache <project> size|prune|clear`
SHALL show and act on a project's folder headless, and `--cache-dir` SHALL place it for a run.
Why: a "the cache does not hold" complaint is answered from the owner's trace (telemetry rule,
2026-11-09); project-cache-folder D8.

#### Scenario: The caches in the trace and headless
- **WHEN** a run opens a project, reads peaks and prerendered moments, and a full folder drops some, and then `kt-cli cache <project> size` runs
- **THEN** `trace cache` prints per cache the bytes, hits, misses and evictions with their reasons, and `kt-cli cache` prints the same sizes as the trace's last count
- **TEST** t3841 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The export trace states every move of a frame
An export's stage profile SHALL count apart the copy out of the device, the conversion and the upload to
a hardware encoder's surface (no longer inside the encode), and `kt-cli trace … export` SHALL print each per
frame beside the device time and the time back.
Why: found-defects 741 and export-readback D4 — what binds a card export after the latency fix is to be read
from the owner's next render, not guessed (owner, 2026-11-09).

#### Scenario: `trace export` names copy, convert and upload
- **WHEN** a run holds an export of sixty frames with copy, convert, upload and encode stage records
- **THEN** `trace … export` prints the per-frame copy out, convert and upload, and the encode without the upload
- **TEST** t3316 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The trace names every wait inside a frame's device part
A wait of half a millisecond or more inside a composite's device part SHALL be a record of the trace
(`gpu_wait`) that names what was waited for, its kind and the device's role: a lock or a turn somebody
else held (the GL gate, the engine, the pipelines' tables, the pass times, the display's hold), one call into
the device (a pipeline's creation, an upload, the uniforms, a submission, a poll, the wait for a submission
and its map), a file of the GPU layer read or written. `kt-cli trace frame` SHALL print those of the frame's
thread inside the executor's span, `during` SHALL sum them by name. At rest nothing is recorded.
Why: found-defects 835 — two frames stood 4.8 s and the trace held two empty spans.

#### Scenario: A wait past the threshold is a record that names it
- **WHEN** a thread takes a lock another holds, makes a device call and touches a file past the threshold, and takes a free lock
- **THEN** the first three are records with their name, kind and role, and the free lock leaves none
- **TEST** t3251 (`src/libs/kt-gpu/src/holds.rs`)

#### Scenario: The query says what a standing frame stood on
- **WHEN** a frame's executor stood 4.8 s on a lock while another thread wrote the file under it
- **THEN** `frame` prints the lock and its length and not the other thread's file; `during` lists both
- **TEST** t3253 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: The export says which way its frames went to the encoder
An export's stage records SHALL count the frames handed to the encoder on the card and those uploaded, with the reason of
the latter; `kt-cli trace … export` and the render window's log SHALL print them.
Why: the gain and the refusals are known only on the owner's machine (C11; owner, 2026-11-09: telemetry explains).

#### Scenario: `trace export` names the way
- **WHEN** a run holds an export of sixty frames, fifty by surface and ten by upload with a reason
- **THEN** `trace … export` prints both counts and the reason, and no copy out, conversion or upload for the fifty
- **TEST** t4134 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: The log's line in a live render
- **WHEN** live `hwencode` renders on the fake driver
- **THEN** the render window's log holds the line with the frames' counts
- **PATH** File › Render… → the encoder h264_vaapi, Render → the progress window runs, the finished block comes; its log's last lines say "handed to the encoder on the card: N of N"
- **TEST** t4136 (`src/apps/kt-app/src/render_dialog.rs`), live `hwencode`

### Requirement: The trace says who decoded each picture
Every `Decoded` record SHALL carry its decoder's kind (processor or device). Every device decoder's open
or refusal SHALL be a record with the file, the device, the pool's bytes and the reason of a refusal
(ledger, flavour, crop, proof, fault). The transfer time of device pictures SHALL be summed per source.
`kt-cli trace summary` SHALL print the pictures decoded on the device with the transfer's p50, those on the
processor and why. `kt-cli probe <project> <from> <to> --decode-check` SHALL decode the range's pictures
both ways on this machine and count those that differ.
Why: owner, 2026-11-09 — diagnose from the telemetry of his run; the gain of the device depends on his
chip's transfer cost, which this VM cannot measure (device-decode-sources D7, Q1).

#### Scenario: `trace summary` reads the decode split
- **WHEN** a run holds forty device pictures with transfer times, ten processor pictures, a refusal by the ledger and one by the proof
- **THEN** `trace summary` prints "40 on the device", the transfer p50, "10 on the processor" and both reasons
- **TEST** t3308 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: The decode check counts differing pictures
- **WHEN** `probe --decode-check` runs over a fake-driver file, and again with the driver told to change samples after the first keyframe
- **THEN** the first reports zero differing pictures, the second the pictures after the keyframe
- **TEST** t3311 (`src/apps/kt-cli/tests/cli.rs`)

### Requirement: Diagnostics graphs the disk caches
Diagnostics SHALL draw a Disk cache graph with frames restored and missed per second, the prerender's encode time per
frame (V-enc), mix bursts restored and missed per second, and the bytes read from and written to the cache folder per
second; its text SHALL give the occupancy of each tenant against the folder's cap, the drops since the open and the
frames tier's state. The counters it reads SHALL exist in the engine: an encode timer around the prerender's encoding,
a miss count at the disk tiers' lookups, and byte counts of their reads and writes. It SHALL sample only while the panel is
open.
Why: the owner, kkt-26.12.05 z3 (H9) — "where in the diagnostics graphs is v-enc? … there are no graphs for the new caches there". cache-graphs D2.

#### Scenario: The counters move with the work
- **WHEN** the prerender keeps five heavy moments with a test encoder, they are restored, an absent moment is looked up, and the mix tier restores a block and misses another
- **THEN** stores, V-enc time and written bytes rise with the keeping; hits and read bytes with the restore; one miss for the absent moment; the mix's restore and miss counts move the same way
- **TEST** t4520 (`src/libs/kt-engine/tests/render_cache.rs`: the frames; `src/libs/kt-engine/tests/mix_durable.rs`: the mix)

#### Scenario: The graph is there and quiet when closed
- **WHEN** Diagnostics is opened while a heavy loop plays and the tier writes, then closed
- **THEN** the Disk cache graph shows its five series and its text with the MB/s read and written; with the panel closed nothing samples and nothing repaints
- **TEST** t4521 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: The trace says what a restart cost and what the mix tier restored
Over the first minute after a project opens the trace SHALL sum the history positions walked from their cut with
their device time, the covered audio bursts rendered again and the bursts the mix tier restored; every restore and
write of a mix run SHALL be a `render_cache` record of its own kind with its bytes. `kt-cli trace summary` SHALL
print the restart's cost, and `kt-cli trace cache` the mix runs restored and written beside the composites.
Why: durable-history-and-mix D1 — the owner chose final frames only for the Datamosh history (kkt-26.11.22 D6), so
the walk from the cut after a restart is its price, shown on his projects; the mix tier's restores show what it
saved (owner, 2026-11-09: diagnose from the trace).

#### Scenario: The restart line
- **WHEN** a run opens a project and walks 300 history positions, renders 200 covered bursts again and restores 150 in its first minute
- **THEN** `trace summary` prints "after the start: 300 history positions walked" with the time of the walks (the prefetch's advance spans: the walk's wall time, the device's share inside it), "200 audio bursts rendered live" and "150 restored from disk"; nothing past the first minute is counted
- **TEST** t3336 (`src/apps/kt-cli/src/trace_query/tests.rs`)

#### Scenario: `trace cache` counts the mix tier
- **WHEN** a run holds mix runs restored and written
- **THEN** `trace cache` prints their counts and bytes beside the composites
- **TEST** t3337 (`src/apps/kt-cli/src/trace_query/tests.rs`)

### Requirement: A lap of a loop query is what was played
The loop and cache queries of the trace SHALL count a lap from Play, from a wrap or from a seek while playing. The
render thread's own seek at the place Play started SHALL cut no lap, and a seek of a paused transport SHALL start none.
`flush` SHALL say when the tail of the trace is not written, and the callers that end a run SHALL report it.

Why: found-defects 846, 918 — an empty lap read as "the first lap restored nothing", and which one it was depended on
two threads' order.

#### Scenario: Play, its own seek, a wrap and a pause
- **WHEN** a loop is opened, played, sought while playing, paused and sought again
- **THEN** the laps are the played stretches, whichever of the opening's records came first
- **TEST** t3269 (`src/apps/kt-cli/src/trace_query/tests.rs`)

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
word «2. a» of 2026-12-24 04:11).

#### Scenario: The send is bounded and honest
- **WHEN** the supervisor sends a crash report whose properties name no personal path, with the
  sink's timeouts inside the budget; and the same is called with the key absent
- **THEN** the event leaves within the budget and the report is renamed; with the key absent
  nothing is sent and the report stays (t842's rule)
- **TEST** t4837 (`src/apps/kt-app/src/telemetry.rs`)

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
so it cannot be a property of that start ("one refusal — one event", by the model of the supervisor's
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

### Requirement: The module compiles clean of warnings

`cargo check -p kt-app` and `cargo check -p kt-app --tests` SHALL hold `telemetry.rs` at zero warnings. A function or
field that waits for its caller in another change MAY carry `#[cfg_attr(not(test), allow(dead_code))]` — the shape
`PERSON_KEYS` wears — and the allowance's comment SHALL name what lifts it. An item that is dead in the tests too SHALL
NOT hide behind the allowance (a plain comment and the orchestrator's word carry it instead).

Why: warnings a merge leaves read as the merge's own debt — the next reader pays for them in attention, and a clean
check is what makes a warning a signal again (row 1376).

#### Scenario: The check is clean and every allowance names its lifting
- **WHEN** both check targets run over the tree
- **THEN** each holds zero warnings, and every `allow(dead_code)` in `telemetry.rs` sits beside a comment naming the
  change or the use that lifts it
- **TEST** the check itself (`cargo check -p kt-app`, `cargo check -p kt-app --tests`; no test function — the
  behavior does not change, row 1376)

### Requirement: A loss of a video device is one block in the journal and one event of the trace
At the moment a video device is lost, refuses a frame or is restarted by the program, the journal SHALL
receive one record for the loss (`GPU-LOSS`) and one line per attempt (`GPU-RESTART`), and the block SHALL
name: the time; the role of the device (display, preview, headless, export, compute); the source — lost
(wgpu's reason and the driver's message), refused (the site and wgpu's words) or validation (wgpu's
words); the adapter's name, type, backend and vendor:device; the driver and its version; the program's
version and the operating system; the bytes held on the device by each tenant of the memory ledger; the
work in flight — the actors of the video path that work and why, whether the preview plays, whether an
export or a wand pass runs; the number of uncaptured errors seen on each role before, with the last line
of each; and the attempt's number. The same facts SHALL be one typed event of the trace, and each
attempt and its result an event. The block SHALL be built without a lock of the player or of the model,
on any thread, and its absence SHALL never be a reason to fail.
Why: the owner's kkt-26.12.20 M8 — "either we understand now why it gets lost, or for the future
place traces for understanding, or were the current trace files enough to understand past problems?". By the
rows of found-defects they did not: 682 (who held the GL context was inferred, not seen), 934 and 994 (one
thread's stack), 600 (no symbols of the driver), 1187 (no stack, "a ranking, not a proof"); and no row of
a lost device names its cause, for the journal line said the one word. What the trace already had — the
adapter and the driver per role — it had only when the trace was on, and never next to the error.

#### Scenario: A loss is read from the journal
- **WHEN** the preview's executor is lost
- **THEN** the journal's file holds one `GPU-LOSS` record with every line of the block, and one line per attempt
- **TEST** t4663 (`src/apps/kt-app/src/video_recovery.rs`: the lines of the block), t4664 (the same file: the journal's file)

#### Scenario: The block costs nothing where nothing is lost
- **WHEN** no device is lost in a session
- **THEN** no record of a loss is written and no lock of the player is taken for it
- **TEST** t4664 (`src/apps/kt-app/src/video_recovery.rs`, its second scene)
