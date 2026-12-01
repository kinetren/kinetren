# deadline-thread-priority

> DESIGN ONLY (spec-engine, 2026-11-30, base orch `28e706ac`). The follow-up of found-defects 933 (`render-starve` closed the
> tests' half). Tests reserved: t4174–t4178. No owner question holds it; the owner checks the result on his own machine (C-row
> in `docs/owner-checks.md` at the merge).

## Why

The audio render thread is an ordinary thread. In stage 25's finish, a full parallel nextest put the load at about 30 on 32
threads, and the render's 8 ms sleep came back 100–800 ms late. That is past the 341 ms ring, so the device found the ring
empty and the sound stopped.

- **What the trace showed** (`schedstat`, the trace of t1935): the thread was runnable and waiting for a processor for up to
  158 ms of every 250 ms. No lock, pool or device stood behind the wait.
- **What `render-starve` did:** made the tests that judge real time take the whole machine.
- **What it left open:** the product. A person playing while a build, an export or a browser runs is in the same position.

fx-graph found that rtkit grants this user `nice −10`. On the VM, under a load of 60–75 with the steal at ~51 %, that did not
cure the starvation alone. The VM cannot decide the question: half of its processor time is not its own.

## What Changes

- **The device thread.** On Linux, cpal's callback thread (a short, bounded copy out of the ring, invariant 6) is raised to
  real-time (`SCHED_RR`) through rtkit, or through the Realtime portal inside Flatpak. On Windows it is raised to
  `TIME_CRITICAL`, done properly: cpal 0.16's default Windows path passes a thread id where a handle is wanted (D3).
- **The render thread** is raised, but not to real time:
  - Linux: rtkit `MakeThreadHighPriority`, nice −10.
  - Windows: MMCSS "Pro Audio", whose own watchdog keeps a share for the system.
- **Threads that are background for life** go to nice +10 / `BELOW_NORMAL`. This needs nobody's permission. The threads are
  named in D6: the prerender, its reader, the copies, the jobs, the warmers, the posters.
- **Every outcome is said.** The trace records what each thread asked and what it got, or why it was refused. The performance
  panel shows one line "Audio priority". `KT_THREAD_PRIORITY=off` turns all of it off, for comparison and as a way out.
- **The rest stays as it is:** the sched pool, the media workers, the prefetch, the compose and the UI keep their priority (D6
  says why for each).
- **The measurement** runs on a host with no steal (D8) before the default is decided. kt-cli applies the same priorities, so
  `kt-cli preview` measures the product.

## Impact

- **New crate `kt-prio`:** libc on unix, windows-sys on Windows. Its D-Bus client of one call is written in-crate (D4), so no
  libdbus and no zbus.
- **kt-time:** `prio` is a hook table installed by the app, a no-op by default, so kt-time stays dependency-free and the tests
  run unchanged.
- **The players and the output:**
  - kt-engine: the render thread's spawn and the background threads' spawns call the hook.
  - kt-app `audio_out.rs`: the first callback writes its tid into an atomic. The output thread asks for it (D2), so the
    callback itself makes no call.
- **Windows:** `avrt.dll` is loaded at run time, because the PE guard's `av*.dll` pattern (`release-build.sh:125`) refuses
  it as an import (D5).
- **Format, OTIO:** nothing.
- **Idle:** one call per thread at its start; nothing at rest.
