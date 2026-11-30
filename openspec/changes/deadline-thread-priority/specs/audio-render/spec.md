## ADDED Requirements

### Requirement: The audio render thread stands above the program's background work
At its start, the audio render thread SHALL ask for a raised priority, but not a real-time one:
- Linux: nice −10 through rtkit, or the granted minimum;
- Windows: `THREAD_PRIORITY_HIGHEST`, below the device thread's `TIME_CRITICAL` (no MMCSS: "Pro Audio" would lift the render
  above the callback it feeds).

A thread with no deadline SHALL lower itself at its start (Linux nice +10, Windows `THREAD_PRIORITY_BELOW_NORMAL`; it needs
no permission) only when it is a LEAF: it starts no thread that serves playback or the preview, directly or by waking a lazy
one, and nothing the preview waits on runs on it. On Linux a new thread inherits its creator's nice, so a lowered creator
lowers what it starts for the session. These leaves are the trace writer, the fonts' load, the posters' load and the
render's drop thread. The host SHALL start the scheduler's pool on the main thread, so no lowered thread starts it lazily.

Threads that serve playback, the preview and background alike SHALL keep their priority: the media workers, the
scheduler's pool, the prefetch, the compose, the prerender (it wakes the pool and the compute host), the disk tier's reader
(the preview's restored moments are decoded on it) and the source copies (a swap starts a media worker).

Why: found-defects 933.
- The render waited for a processor past the ring.
- A real-time render would be killed with the program by `RLIMIT_RTTIME` on a long pass.
- A thread cannot be lowered and raised again per request without privilege.
- A lowered prerender or copier left the shared threads it started lowered (the review of 73b25c86, B1, B2), and a lowered
  disk reader made every restored moment wait on a lowered decode (the second reading, R1).

#### Scenario: A player's shared threads keep the process's priority
- **WHEN** a player with the host's priorities installed plays, composes and prerenders a moment to disk (Linux)
- **THEN** reading every thread's nice from `/proc/self/task/<tid>/stat`, no thread is above the process's nice except the named leaves (and a library's own self-lowered queue, Mesa's `disk$N`); the media workers, the scheduler's pool, `prefetch`, `render-cache` and `render-cache-read` are at the process's nice, and `audio-render` at it or below
- **TEST** t3636 (`src/libs/kt-engine/tests/thread_priority.rs`)

#### Scenario: A leaf lowers itself and reads it back
- **WHEN** a thread asks to be lowered
- **THEN** its nice is the process's plus ten, read back from the system; the asking thread's is untouched
- **TEST** t4176 (`src/libs/kt-prio/src/lib.rs`)
