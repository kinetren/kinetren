# Design: deadline-thread-priority

## Context

Found-defects 933:

- **What happened.** Under a full parallel run, the audio render thread waited for a processor until the 341 ms ring ran dry.
- **What was ruled out.** No lock, pool or device stood behind the wait: the trace and `schedstat` show the thread runnable and
  not running.
- **The tests' half** is closed by `render-starve` (`threads-required = 'num-cpus'` on nine wall-clock tests).
- **The product's half** is this change.
- **What is known so far:**
  - fx-graph: rtkit on this machine grants `nice −10` to a thread of this user.
  - The VM steals ~51 %, so a measurement there decides nothing (D8).

What the scheduler does with a priority (Linux, CFS/EEVDF):

- **A nice value weighs a thread against the threads of its own group.**
  - The group is its cgroup (systemd puts an app in its own `app-*.scope`) or, without one, its session's autogroup.
  - Groups weigh each other by the group's weight, which the program does not set.
  - So nice −10 lifts the render over our own decoders, composer and pool, and over processes started from the same session.
    A nextest started from the same terminal is such a process.
  - It does not lift the render over a browser in another scope.
- **`SCHED_RR`/`SCHED_FIFO` stand above every CFS thread of every group.** Only a real-time class helps against everything.
- **rtkit grants real time only with a cap.**
  - The thread's process must set `RLIMIT_RTTIME` (rtkit's `RTTimeUSecMax`, 200 ms by default).
  - A thread that runs longer without blocking gets SIGXCPU, then SIGKILL, and so does the program.
  - rtkit's canary also demotes every real-time thread of the user when the system starves.

## D1. Which thread gets what

| Thread | Its deadline | Its work per wake | Class | Why |
|---|---|---|---|---|
| cpal's callback thread | the device period (~10 ms) | a copy out of the ring: bounded, no allocation, no lock (invariant 6) | **real time**: Linux `SCHED_RR` at rtkit priority 10 (below PipeWire's own data thread); Windows `TIME_CRITICAL` | it never runs long, so `RLIMIT_RTTIME` cannot fire; and only real time holds against a load in another group |
| `audio-render` (kt-engine `audio_render_loop`) | the ring: 341 ms ahead of the callback | unbounded: an effect chain, a seek's pre-roll of a track stage (`track-stage-preroll`: P can be seconds), 112 % of real time in debug on a dense edit (item 301) | **raised, not real time**: Linux nice −10 by rtkit `MakeThreadHighPriority`; Windows `THREAD_PRIORITY_HIGHEST` (superseded MMCSS "Pro Audio", D5) | a real-time render that runs a heavy pass past 200 ms is killed with the program (Rejected); on Windows the render stays below the device thread it feeds |
| the LEAVES among the background threads (D6, as built) | none | long | **lowered**: Linux nice +10 (`setpriority` on the tid); Windows `THREAD_PRIORITY_BELOW_NORMAL` | lowering needs no permission and gives the render room against our own work; only a thread that starts no shared thread and serves no wait of the preview (a new thread inherits its creator's nice) |
| the rest (D6) | soft or none | — | unchanged | each reason in D6 |

## D2. The device thread without a call in the callback

cpal makes the callback's thread, and our code runs on it only inside the callback, where invariant 6 forbids a lock or an
allocation. A D-Bus call there is both.

- **Linux.** The first callback stores `gettid()` (a syscall, no lock, no allocation) into an `AtomicI64` of `OutputCtl`.
  `audio-output`, the thread that opens the device and already parks on its wake, sees it at its next look and asks rtkit for
  that tid. rtkit takes any tid of the caller's process (`MakeThreadRealtime(u64 tid, u32 prio)`).
- **Windows.** The first callback stores `GetCurrentThreadId()`. `audio-output` opens it with `OpenThread(THREAD_SET_INFORMATION
  | THREAD_QUERY_INFORMATION)`, calls `SetThreadPriority(TIME_CRITICAL)`, reads it back with `GetThreadPriority` and closes
  the handle.
- **On every device open.** A close and an open make a new cpal thread, so the tid is stored again and asked again. This is
  at most once per Play from rest (`kept-mix-settle` D5 opens the device on Play).
- **A first callback later than the open's one-second wait** is asked at the output thread's next pass, which is its next
  wake (Play, pause, seek), not at once: the panel says "not asked yet" meanwhile (the second reading, R3).
- **Before the first callback** the thread runs at its birth priority. That is one period, inside the start's hold (`A start
  begins with its sound`).

Rejected: cpal's `audio_thread_priority` feature. It links libdbus-1 (a new NEEDED library of the release binary, against the
`ldd` ceiling of `release-build.sh`). It also raises only the callback, and on Linux it would choose the priority itself.

## D3. cpal's Windows path is a no-op today

`cpal-0.16.0/src/host/wasapi/stream.rs:347-357`, the path without the feature, calls
`SetThreadPriority(HANDLE(GetCurrentThreadId() as isize), THREAD_PRIORITY_TIME_CRITICAL)`.

- **Why that fails:** a thread id is not a handle, so the call fails with an invalid handle, and its result is dropped
  (`let _`).
- **What follows:** on Windows the WASAPI callback has run at normal priority all along.
- **Proof:** read in the source, not on a machine. Task 2.3's read-back in the trace proves it before and after on the
  Windows CI runner (`GetThreadPriority` of the callback's tid: 0 today, 15 after).
- **Upstream:** a one-line report to cpal (`GetCurrentThread()`). D2 does not wait for it.

## D4. Asking the system on Linux: one D-Bus call of our own

The call is `org.freedesktop.RealtimeKit1` on the system bus, path `/org/freedesktop/RealtimeKit1`. Its methods are
`MakeThreadRealtime(t, u)`, `MakeThreadHighPriority(t, i)`, and the properties `MaxRealtimePriority`, `MinNiceLevel`,
`RTTimeUSecMax`.

**Inside Flatpak** the thread ids of the sandbox are not the host's. The Realtime portal
(`org.freedesktop.portal.Realtime` on the session bus) takes `MakeThreadRealtimeWithPID(t pid, t tid, u)` and
`MakeThreadHighPriorityWithPID(t, t, i)`. It is chosen when `/.flatpak-info` exists (the `flatpak-flathub` change).

The client is ~300 lines in `kt-prio::dbus`:

1. a Unix socket to `/run/dbus/system_bus_socket` (or `DBUS_SESSION_BUS_ADDRESS` for the portal);
2. `AUTH EXTERNAL` with the uid in hex;
3. `Hello`;
4. one method call with the arguments marshalled by hand (`t`, `u`, `i`);
5. the reply or the error name read back.

It is synchronous with a 500 ms socket timeout. It runs on the thread that asks: `audio-output` for the device, the render
thread itself at its start. Neither of them is on the UI.

**Before a `MakeThreadRealtime`,** the process sets `RLIMIT_RTTIME` to `RTTimeUSecMax` (read as a property; 200 ms if absent),
or rtkit refuses. That limit applies only to real-time threads, so the ordinary ones are untouched.

**The levels are read, not assumed:**

- the real-time priority is `min(10, MaxRealtimePriority)`;
- the nice is `max(−10, MinNiceLevel)`.

Rejected:

- **`zbus`** brings an async runtime and ~40 crates for one call.
- **libdbus through `dlopen`** is possible but carries libdbus's threading rules for one call.
- **The plain `sched_setscheduler`** needs `CAP_SYS_NICE` or an `RLIMIT_RTPRIO` that desktop distributions do not set. It is
  tried first anyway, because it costs nothing: a system that grants it (an audio group's limits) needs no bus.

## D5. Windows: MMCSS loaded at run time

> **Amended after the review of 73b25c86 (L1, L2): MMCSS is not used.** "Pro Audio" lifts the calling thread above
> `TIME_CRITICAL`, so the render would outrank the device callback it feeds, and the callback's thread is cpal's, out of
> MMCSS's reach (`AvSetMmThreadCharacteristicsW` takes the calling thread only). The render gets `HIGHEST`, the device
> `TIME_CRITICAL`; with no MMCSS there is nothing to revert and no avrt.dll to load. The text below is the first plan.

The render thread calls `AvSetMmThreadCharacteristicsW("Pro Audio", &task)` at its start and
`AvRevertMmThreadCharacteristics` at its end.

- **Loading.** `avrt.dll` is a system DLL, but the release guard refuses every `av*.dll` import (`release-build.sh:125`,
  invariant 10 written for FFmpeg). So the two functions come from `LoadLibraryW("avrt.dll")` + `GetProcAddress`, the same way
  FFmpeg is loaded. The guard stays as it is.
- **The PE guard test** gets a line naming avrt as run-time loaded.
- **When MMCSS is absent** (Server Core, a disabled service): `SetThreadPriority(THREAD_PRIORITY_HIGHEST)` instead, and the
  trace says which.

**The timer.** Windows sleeps and condvar timeouts have ~15.6 ms grain unless the timer is raised. The render's 8 ms wait then
comes back after up to 16 ms. Against a 341 ms ring that is harmless, so nothing changes. This is written here so that nobody
reads it as starvation.

## D6. Class walk: every thread that keeps a deadline, and every thread that competes with one

| Thread | Deadline | Verdict |
|---|---|---|
| cpal callback (`audio_out.rs` `Device`) | the device period | real time (D1, D2) |
| `audio-render` (`player.rs:423`) | the ring | raised (D1) |
| `audio-output` (`audio_out.rs`, opens and closes the device, refills nothing) | none: the ring is filled by the render | unchanged; it only makes the D2 call |
| `prefetch` (`player.rs:512`) | soft: a miss is a warm-up miss, counted, the render plays silence for that burst only if the cache lacks it at the render's look | unchanged. Raising it would compete with the render it feeds. The render's burst comes from the cache, filled ahead by this thread over seconds; under contention it falls behind as a whole, which D8 measures (row "prefetch behind") before anyone raises it |
| media workers (`worker.rs`, one per source) | serve playback AND thumbnails, analysis and the prerender on the same thread | unchanged: a worker cannot be lowered for its background requests and raised for playback's without a bus call per request (Linux: an unprivileged thread cannot take back a nice it gave up, `RLIMIT_NICE` is 0) |
| the sched pool (`kt-time/src/sched.rs`, classes Now…Offline on shared workers) | Now and Answer: the person's gestures | unchanged, for the same reason: one worker runs every class. Its pausable classes already stop during playback (`sched::pause`), which is the pool's answer to the render |
| `preview-compose` and the GPU submit | a frame (41 ms) | unchanged: the owner's rule, "a slow effect costs frames, never the response"; a late frame is skipped, sound is not |
| the UI thread | input | unchanged |
| `engine-build` | none (an edit's build, off the UI) | unchanged |
| `render-cache` (prerender), `render-cache-read`, `source-copies` (`render_cache.rs`, `copies.rs`) | none | ~~lowered~~ **unchanged, as built**: the prerender wakes the pool and the compute host, the reader decodes the preview's restored moments, a copy swap starts a media worker (the reviews' B1, B2, R1) |
| `bg.rs` jobs (`job-*`), `fonts`, `kt-poster-load`, `front-prewarm`, `pipeline-warm`, `pass-times`, `compute-open`, `compute-warm` | none | **as built:** `fonts`, `kt-poster-load` lowered; the jobs (an export, a clipboard read, a download) and the device openers and warmers unchanged (their pipelines and driver threads inherit) |
| the export's threads | none (offline) | unchanged: an export a person waits for should not lose to a thumbnail; it never runs beside playback (the player pauses) |
| the trace writer | none | **lowered** |

**Amended while building (task 1.3):** on Linux a new thread inherits its creator's nice. A thread that opens or warms a
device (`compute-open`, `compute-warm`, `front-prewarm`, `pipeline-warm`, `pass-times`) starts the driver's threads
(llvmpipe, lavapipe), and those serve the preview: lowered, it lowered them (a `pipeline-warm` started at nice 9 was seen,
and the live `heavy_loop`'s paused frame missed its 120 s on its first try). `bg.rs`'s own-thread jobs are an export, a
clipboard read and a download, what a person waits for; the export's pipelines would inherit it. These stay unchanged.
The rule: **a thread is lowered only if it is a LEAF**: it starts no shared thread, directly or by waking a lazy one.

**Amended after the review of 73b25c86 (B1–B3).** The rule above was checked on direct starts only:
- the copies' swap starts the source's media worker, which serves playback (B1);
- the prerender's first lane post could start the scheduler's whole pool, Answer included, and its decodes and composites
  can reach the lazily opened compute host (B2).

So the prerender and the source copies stay unchanged, and `kt_prio::install` starts the scheduler's pool on the main
thread. The second reading (R1): the disk tier's reader is no leaf either: the preview's restored moments are decoded on
it while a composite waits (`restore_from_disk` → `DiskStore::get`), so it stays unchanged too. Lowered now: the trace
writer, fonts, the poster load, and `audio-drop` (born at the render's raised nice). t3636 plays, composes and prerenders a player with the host installed and reads every thread's nice
from `/proc`: no shared thread above the process's (it is red with the prerender lowered).

A lowered thread loses only under contention: alone on an idle machine it runs at full speed. The `rest-is-said` registry
(`dist_guard` t4117) lists every thread. A new thread names its class in the same table as its actor's, so the walk cannot
fall behind silently (task 1.4).

## D7. What it costs

- **CPU:** one bus call per render thread start and per device open, ~1 ms. Nothing at rest; nothing per pass.
- **Code:** `kt-prio` at ~600 lines (the bus client, the two platforms, the read-back); the hooks in kt-time (~40); the calls
  at ~15 spawns; the panel line.
- **Risk:**
  - A real-time thread that misbehaves can freeze a desktop. The callback is bounded by invariant 6 and t1964, and
    `RLIMIT_RTTIME` backs it: a callback stuck for 200 ms is killed, not left freezing the system.
  - The render is never real time on Linux.
- **What a person can do:**
  - `KT_THREAD_PRIORITY=off` switches it all off.
  - `KT_THREAD_PRIORITY=nice` skips real time.
  - The setting is not in the UI: there is nothing a person should choose here.
- **Tests:** the hook table is a no-op unless the app installs it, so `cargo test` stays deterministic and never talks to a
  bus. `kt-prio`'s own tests marshal against stored bytes and read their own nice back.

## D8. How it is measured, and on what

The VM's steal (~51 %) hides the effect, so the measurement runs on bare metal with steal < 2 % (`vmstat 1`, column `st`): the
owner's machine, or a CI runner checked the same way.

1. **Build and place.** A release build (`cargo build --release -p kt-cli`), with the footage in `/dev/shm`.
2. **The program.** `kt-cli preview <heavy showcase> 0 60` plays through the real player against the wall-clock device.
   kt-cli installs the same hooks as kt-app.
3. **New line in its report:** the render thread's processor wait, p50/p99/max per pass. It is the delta of field 2 of
   `/proc/self/task/<tid>/schedstat` per pass, recorded as `Ev::RenderPass.c` in the trace on Linux.
4. **Beside it:** the callback's empty-ring count, the warm-up misses, "prefetch behind" (bursts the render found missing), and
   V-fps.
5. **The load, started from the same terminal:** `stress-ng --cpu $(nproc) --cpu-method matrixprod`. That is the 933 case: a
   load inside the session. Then the same run from another login session (`systemd-run --user --scope`), which is the
   browser's case.
6. **Four runs each:** off / nice only / nice + background lowered / all (callback real time).
7. **The verdict table** goes into this design.

**The default is "all"** if the last run shows no empty ring with the load inside the session. If the load from another scope
still empties the ring, that is written as the limit of an unprivileged program, with the number. Windows: the same
`kt-cli preview` on the windows-latest runner under `stress-ng` for Windows, or a busy loop of `nproc` processes.

## D9. What the owner checks

One row in `docs/owner-checks.md`:

1. Play the heavy showcase for a minute while a full-core load runs. The command is given in the row, from the same terminal
   as the program.
2. Then the same with `KT_THREAD_PRIORITY=off`.

He sees:

- the panel's line "Audio priority: device real-time 10, render nice −10 (rtkit)", or the reason it was refused;
- no dropout in the first run;
- the counted dropouts in the second.

## Rejected

- **Real time for the render thread on Linux.** A pass longer than `RTTimeUSecMax` without a block kills the program. A seek's
  pre-roll and a debug build both make such passes. Splitting the render into ≤ 50 ms slices with a yield between them is
  possible, but it changes the render loop for a gain D8 has not shown is needed.
- **Raising the prefetch or the media workers.** They would compete with the render they feed. A worker serves background
  and playback alike (D6).
- **A UI setting for priority.** There is no choice a person can make better than the measurement.
- **`SCHED_DEADLINE`.** rtkit does not grant it, and it needs `CAP_SYS_NICE`.
- **Lowering per job in the pool.** An unprivileged thread cannot raise its nice back (D6).
