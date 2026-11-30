## ADDED Requirements

### Requirement: The device thread is raised to real time without a call in the callback
The thread that runs the output callback SHALL be raised to the real-time class wherever the system grants it. On Linux that
is `SCHED_RR` through rtkit, or through the Realtime portal inside a sandbox. On Windows it is `TIME_CRITICAL` on the
callback's own thread.

The callback SHALL only store its thread id: a syscall, with no lock and no allocation. The output thread SHALL make the
request after each device open and read the result back.

A refusal SHALL leave playback as it was, and SHALL be said in the trace and in the performance panel.
`KT_THREAD_PRIORITY=off` SHALL make no request at all.

Why: found-defects 933. A thread in the ordinary class waits behind any load. cpal 0.16's own Windows path passes a thread id
where a handle is wanted, so it raises nothing (design D3).

#### Scenario: The callback's thread is raised after an open
- **WHEN** Play opens the device on Linux with rtkit present, and the first callback has run
- **THEN** within the output thread's next look the callback's tid has the real-time class at the granted priority, the trace holds one `Priority` record for it, and the callback made no lock or allocation (t1964 stays green)
- **TEST** t4174 (`src/apps/kt-app/src/audio_out.rs`)

#### Scenario: The request is the bytes rtkit expects
- **WHEN** the client marshals `MakeThreadRealtime(tid, 10)` and `MakeThreadHighPriority(tid, -10)`, and their portal forms with the pid
- **THEN** the messages equal the stored bytes, and an error reply is read back as a refusal with its name
- **TEST** t4175 (`src/libs/kt-prio/src/dbus.rs`)

#### Scenario: On Windows the callback is raised for real
- **WHEN** the device opens on the Windows runner and the output thread raises the callback's tid
- **THEN** `GetThreadPriority` of that thread reads `THREAD_PRIORITY_TIME_CRITICAL`, where before this change it read normal
- **TEST** t4177 (`src/apps/kt-app/src/audio_out.rs`)

#### Scenario: The preview bench's clock asks what the device's thread asks
- **WHEN** `kt-cli preview` (the preview bench) plays a range with the host's priorities installed
- **THEN** its output clock, the stand-in for the callback's thread, asks `Want::Device` once for itself at its start, so a run under `KT_THREAD_PRIORITY=all` and one under `nice` differ in the device as they do in the editor (spec-engine's reading of the owner check, found-defects 996)
- **TEST** t3638 (`src/libs/kt-engine/tests/bench_priority.rs`)

### Requirement: The performance panel says the priority playback got
The performance panel SHALL show one line, "Audio priority". It SHALL name what the device thread and the render thread got,
or why each was refused (no rtkit, refused by the bus, switched off).

#### Scenario: The line after Play
- **WHEN** the person plays and opens the performance panel
- **THEN** the line names the device thread's class and the render thread's level, or the reason of a refusal, and it does not change while playing
- **PATH** press Play → the sound starts → open the performance panel → the "Audio priority" line reads "device real-time 10, render nice −10 (rtkit)" or the refusal's reason
- **TEST** t4178 (`src/apps/kt-app/src/layout_tests.rs`)
