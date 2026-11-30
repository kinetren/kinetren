## ADDED Requirements

### Requirement: The audio render thread stands above the program's background work
At its start, the audio render thread SHALL ask for a raised priority, but not a real-time one:
- Linux: nice −10 through rtkit, or the granted minimum;
- Windows: MMCSS "Pro Audio", loaded at run time, or `THREAD_PRIORITY_HIGHEST` when MMCSS is absent.

Every thread that does no deadline work for its whole life SHALL lower itself at its start, which needs no permission:
- Linux: nice +10;
- Windows: `THREAD_PRIORITY_BELOW_NORMAL`.

These threads are the prerender, its reader, the copies, the background jobs, the warmers, the posters and the trace writer.

Threads that serve playback and background alike SHALL keep their priority: the media workers, the scheduler's pool, the
prefetch and the compose.

Why: found-defects 933.
- The render waited for a processor past the ring.
- A real-time render would be killed with the program by `RLIMIT_RTTIME` on a long pass.
- A thread cannot be lowered and raised again per request without privilege.

#### Scenario: A background thread is lowered and the render raised
- **WHEN** a player starts with the priority hooks installed on Linux
- **THEN** the `render-cache` thread reads nice 10 from `/proc/self/task/<tid>/stat`, the media workers and `prefetch` read the process's nice, and the `audio-render` thread reads −10 or the reason it was refused in the trace
- **TEST** t4176 (`src/libs/kt-prio/tests/levels.rs`)
