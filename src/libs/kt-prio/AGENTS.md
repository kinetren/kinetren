# kt-prio

> The crate's contracts — `openspec/specs/{transport,audio-render}/spec.md` (deadline-thread-priority); the reasons —
> `openspec/changes/deadline-thread-priority/design.md` (D1–D9) until it is archived, then the specs' `design.md`.

The host side of `kt_time::prio`: what a thread that keeps a deadline gets from the system, and what a background thread
gives up. Only kt-app and kt-cli call `install()`, at their start; every other crate's tests see no host and change no
thread.

## Invariants

- **Every grant is read back** (`getpriority`, `sched_getscheduler`/`sched_getparam`, `GetThreadPriority`), never taken
  from the call's result; a mismatch is a refusal with both numbers.
- **The kernel first, the bus second.** `sched_setscheduler`/`setpriority` cost nothing and need no bus where an audio
  group's limits allow them; else rtkit on the system bus, or the Realtime portal inside Flatpak (`/.flatpak-info`, the
  `…WithPID` calls). The levels are read from the bus (`MaxRealtimePriority`, `MinNiceLevel`, `RTTimeUSecMax`).
- **`RLIMIT_RTTIME` is set to rtkit's cap before a real-time grant**: rtkit refuses an uncapped process, and the cap kills a
  real-time thread that runs 200 ms without blocking. So only the device callback (a bounded copy, invariant 6) is ever
  real time; the render is raised (nice), never real time on Linux.
- **One D-Bus call of our own** (`dbus.rs`): a Unix socket, `AUTH EXTERNAL`, `Hello`, the call marshalled by hand, a 500 ms
  timeout per step. No libdbus (a new NEEDED library of the release binary), no zbus (an async runtime). t4175 holds the
  bytes against the specification written out field by field.
- **Windows: a real handle** (`OpenThread`) for another thread — cpal's own call passed a thread id as a handle and failed
  (design D3). The device's thread `TIME_CRITICAL`, the render's `HIGHEST` below it; no MMCSS: "Pro Audio" lifts the
  calling thread above `TIME_CRITICAL`, so the render would outrank the callback it feeds (the review of 73b25c86, L1).
- **Only a LEAF is lowered**: a new thread inherits its creator's nice, so a lowered thread must start no shared thread,
  directly or by waking a lazy one, and nothing the preview waits on runs on it (the disk tier's reader is not a leaf);
  `install` starts the scheduler's pool on the main thread (B1, B2, R1; t3636).
- **`RLIMIT_RTTIME`'s soft limit a quarter under the hard one**: SIGXCPU (reported by kt-crash) before SIGKILL.
- `KT_THREAD_PRIORITY=off` installs nothing; `=nice` gives the device thread the render's raise instead of real time.

## Tests

- t4175 (`dbus.rs`): the marshalled call, a property's variant, an error reply's header fields.
- t4176 (`lib.rs`): a background thread lowered by ten, read back; the asking thread untouched.
- t4177 (`lib.rs`, Windows only — the CI runner): another thread `TIME_CRITICAL` through a real handle, read back.
- `on_this_machine::ask_the_bus_here` (ignored): asks this machine's bus, for a person to read.
