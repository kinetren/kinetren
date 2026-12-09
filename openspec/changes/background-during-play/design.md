# Design: background-during-play

> DESIGN ONLY (spec-engine, 2026-12-08, orch `a8ad42f3`). Read before building:
> - one-scheduler D1–D3 (archived `2026-11-09-one-scheduler`);
> - disk-cache-during-play D1 (a lowered writer, the device's background class, found-defects 1165);
> - deadline-thread-priority (`kt_time::prio`: a lowered thread is a leaf);
> - `kt_time::sched` (`why::pausing`, `Vote`, `checkpoint`);
> - kt-app's lanes listed in D6.

## Context

`kt_time::sched::why::pausing(class)` names the reasons that hold a class:
- `visible`: `PLAYING | EXPORT | HELD | CLOSING`;
- `background`: `PLAYING | EXPORT | HELD`;
- the other classes are never paused.

A `Player` holds a `PLAYING` vote from `play` to `pause`. A held job waits at its next `checkpoint`, and a pump returns
`More` between items. Every worker is one of `sched-<i>`, a pool of a quarter of the cores (3 to 6) at normal priority.
A job runs under its lane's class (`with_class`), so a GPU job reaches the arbiter as `visible` or `background`.

## D1. A play does not pause; pressure does

- `why::PLAYING` stays as a reason a `Player` holds, which the trace and the bar read. It is removed from `pausing()`.
- **A new reason, `why::PRESSED`**, takes its place in `pausing()` for `visible` and `background`.
- The player raises it while the play is short of time, on any of three signs. Each is read where it is already known,
  so there is no new clock and no polling:
  1. **The ring.** The audio render's fill of the output ring falls below a third of its target at a pass. The render
     thread sees it.
  2. **The picture.** The compose queue skips a preview frame. That is the same event V-skipped counts.
  3. **The render's slack.** An audio pass takes more than 75 % of the time its bursts cover. The render loop already
     measures its pass (the probe's `--time` figure).
- **It holds a second after the last sign** (`PRESS_HOLD = 1 s`), so the background stops for a while instead of
  flapping. While it holds, the gate works exactly as the playing vote worked: a running job waits at its next
  checkpoint, and nothing new starts.
- The pressure vote drops at a pause like the playing one. An export holds `EXPORT` as before.
- **A vote is only as fast as the jobs' checkpoints** (found-defects 1183, added 2026-12-08). Under the stage-28 finish a
  playing `loop` waited 124 s for a frame while six workers ran background jobs: a poster ran 43 s and a thumbnail 16 s,
  each with no checkpoint inside, so the playing vote of today never reached them. The pressure vote would not either.
  - Every job of a pausable lane SHALL reach a checkpoint at most about 50 ms of its own work apart. That means the
    poster's render between its passes, a thumbnail's decode between its packets, an analysis between its blocks, a strip
    between its frames, and a proxy copy between its frames.
  - The walk of D6 names each lane's checkpoint places. t4538 holds the bound: under a raised pressure vote, every lane's
    running job stops within a bound (its slowest step, measured), not at its end.

**Why pressure and not a cap.** A fixed share (say one worker while playing) is a guess that fits one machine. The
owner's H13 rule is "no tuning to one machine". Pressure is what the play itself says when it runs out of time.

## D2. The pausable classes run on a lowered pool

- **The workers.** `kt_time::sched` starts a second, small pool: `sched-low-<i>`, a quarter of the cores, 1 to 3.
- **Each worker lowers itself first.** `prio::ask(Want::Background)` gives the CPU priority. On Linux, `ioprio_set` gives
  the idle I/O class. On Windows, `THREAD_MODE_BACKGROUND_BEGIN` does both.
- **The workers are leaves.** A lowered thread must create no thread: it would inherit the nice, and it cannot raise it
  back (deadline-thread-priority).
- **The lowered pool takes `visible` and `background`, always.** The normal pool takes `now`, `answer`, `near` and
  `offline`.
  - At rest nothing contends, so a lowered worker runs as fast as a normal one: no rest-time throughput is lost. The
    measurement in D5 checks it.
  - "One worker always free for the person's answers" now holds by construction, since answers have their own pool. The
    `capped` rule of D1 of one-scheduler applies to the lowered pool's own size.
- **The device.** A job's GPU work already runs at its lane's class through `with_class`, so the arbiter puts the
  preview's work first. Nothing new is needed.
- **The rule against inversion (found-defects 1165's class).** A job on the lowered pool SHALL NOT hold a lock, a gate or
  a device queue that the play path takes:
  - the engine's lock;
  - the GL gate;
  - the burst cache's insert lock;
  - the ledger's lock beyond a constant-time update.
  - Where a job must touch one of them, it does so through a normal-priority aside, as `read_kept_aside` does, or
    through the arbiter, which holds no lock across a wait.
  - D6's walk names, for each lane, what it touches.
  - t4535 guards the rule at the taker: `kt_time::sched::note_play_lock`, called by `kt_gpu::holds::lock` for the
    window's and the preview's device (the engine, the GL gate, the frame state), records any such lock a `sched-low`
    worker takes, and a play with the lanes working must record none (t4535b is the detector's control).
  - Outside that check, on purpose: the burst cache's insert lock and the ledger's lock, because a lowered worker holds
    them for a constant time only (a map insert, a counter). Whoever puts longer work under either of them moves it
    under `holds::lock`'s check first, or the render will wait behind a thread the system runs last.

## D3. What is said

- **The analysis bar** shows its percentage while playing, as at rest.
  - While `PRESSED` holds, it adds that the analysis waits while the play needs the machine, and goes on after.
  - The words of t3756 ("waits while the project plays") go: the play alone no longer holds it.
- **The filmstrips, waveforms and thumbnails** fill in during play, as their jobs land (`wake::soon`, on 1177's cadence).
- **Diagnostics' scheduler line** gains the pressure: whether `PRESSED` is up, and since when. Its counters by class
  already exist.

## D4. Contracts rewritten by this request

| Test | Before | After |
|---|---|---|
| t2231 | a playing vote pauses `visible` and `background` | a `PLAYING` vote pauses nothing; a `PRESSED` vote pauses them as before; `EXPORT`, `HELD` and `CLOSING` unchanged |
| t2238 | a thumbnail asked while playing is made after | it is made while playing, on a `sched-low` worker; under `PRESSED` it waits and is made when the vote drops |
| t2495 | the insurance autosave is taken while a playback holds the Background lane | the same while a `PRESSED` vote holds it; with only `PLAYING` up, the regular autosave writes |
| t3756 | playing, the bar says the analysis waits while the project plays | playing, the bar moves; under `PRESSED` it says it waits while the play needs the machine |
| live `sched_pause` | Space stops the strips and waveforms filling in | see below |

**The live `sched_pause`, rewritten.**
- The plain showcase, looped over the whole edit, has just opened: files are being indexed and strips ordered. Space
  plays, and the timeline zooms so new thumbnails are ordered.
  - Not the heavy one: on the live stand (llvmpipe) it plays at a few frames a second. Every skipped frame raises the
    pressure, so its background rightly waits the whole play (D5's heavy table), and the step would prove nothing.
- Visible and background jobs start while it plays (the load watch's scheduler counters).
- Then the scenario raises pressure through the bench's `press 1` seam (a forced `PRESSED` vote) and zooms again.
  - Nothing pausable starts.
  - The work is held: a running job stands at its checkpoint (started, not done), and a pump's new requests wait in
    its own queue, not in the scheduler's.
- `press 0`: jobs start again and the pending work drains while the play goes on.
- No callback underrun is counted, and a stop after it draws no frame.
- V-skipped is not a live step: one run on a shared llvmpipe stand has no spread, and a bound of 0 goes red under load.
  D5's measurement holds it.

## D5. The measurement, judged (task 4)

Heavy showcase, a release build, the footage in `/dev/shm`, the live stand. Each case is run three times:
- **A.** Background during play off (`KT_BG_DURING_PLAY=0`, a measurement switch, read once, the `KT_FULL_PAINT`
  precedent; not a setting).
- **B.** On, with the project just opened (index, strips and thumbnails pending).
- **C.** On, with a loudness analysis of the program started before Space.

Recorded for each:
- V-fps and V-skipped over 20 s of play;
- callback underruns;
- process CPU;
- the background jobs run during play, and the share of time `PRESSED` was up;
- the time to finish the pending work.

**The verdict, written into this section:**
- B and C hold V-skipped and underruns within A's spread.
- The pending work finishes during the play, not after it.
- Live `idle` at rest is unchanged, because the lowered pool parks without a clock as the old one did.

If B or C break the spread, the signs of D1 are too late: tighten them (a ring below a half, a pass over 60 %) before
anything else. The design's claim is that the play yields; a measurement that says otherwise is a defect of the signs.

**Measured (2026-12-09, `src/scripts/bg-play-measure.py`, release build, the live stand: Xvfb with llvmpipe, footage
and project in `/dev/shm`, a fresh data folder and no project cache folder per run, 20 s of play from Space pressed at
the window's first answer).** Columns: V-fps, V-skipped, callback underruns, process CPU (% of a core), the
scheduler's visible and background jobs done during the play, the share of the play `PRESSED` was up, and when the
pending work was over (seconds from Space; ~20.4 is the play's end).

The plain showcase (a play that keeps up on this stand):

| case | V-fps | V-skipped | underruns | CPU | jobs in play | `PRESSED` | work over |
|---|---|---|---|---|---|---|---|
| A ×3 | 24.9–25.0 | 0, 0, 0 | 0, 0, 0 | 441–471 | 0, 0, 0 | 0 | 20.3–20.4 |
| B ×3 | 24.8–24.9 | 0, 0, 0 | 0, 0, 0 | 438–445 | 1, 1, 1 | 0 | 0.8 |
| C ×3 | 24.9–25.0 | 0, 0, 0 | 0, 0, 0 | 442–458 | 2, 2, 2 | 0 | 0.5–0.8 |

The heavy showcase (`--heavy`; on llvmpipe it plays at a few frames a second, with the rasterizer on ~20 cores).
"Lowered CPU" is what the background really ran during the play: the processor time of the lowered workers'
threads (`sched-low-*`, `copy-make`) from the load watch's per-thread ticks (10 ms each). An FFmpeg decoder's own
frame threads, started by a lowered job, count under the `av:*` group with the play's and are not in it; a
thumbnail's decode here is one frame's worth.

| case | V-fps | V-skipped | underruns | CPU | jobs in play | lowered CPU, ms | `PRESSED` | work over |
|---|---|---|---|---|---|---|---|---|
| A ×3 | 3.5, 3.8, 3.7 | 36, 29, 53 | 0, 0, 0 | 1854–2107 | 0, 0, 0 | 0, 0, 0 | 0.72–0.94 | 20.7–20.9 |
| B ×3 | 3.5, 3.2, 3.0 | 53, 57, 48 | 0, 0, 0 | 1866–2023 | 1, 1, 1 | 0, 0, 0 | 0.89–0.91 | 20.4–20.6 |
| C ×3 | 3.6, 3.1, 3.5 | 27, 58, 43 | 0, 0, 0 | 1825–2176 | 2, 1, 2 | 770, 460, 770 | 0.71–0.98 | 20.6–20.9 |

An earlier heavy set, without the column, gave the same picture: V-skipped A 22–43, B 29–64, C 32–55, and no
underrun.

**Verdict.**
- A play that keeps up: B and C equal A in V-fps, V-skipped (none) and underruns (none), and the pending work
  ends 0.5–0.8 s into the play instead of at its end. The claim holds.
- A play short of time (the heavy showcase here): the pressure is up 71–98 % of the play, and B's and C's work
  ends with the play, as A's does. That is the yield working.
  - No run counts an underrun, and V-fps matches A's.
  - V-skipped is above A's spread (29–53) in two runs (B 57, C 58), so by this section's own rule the signs would be
    tightened. The lowered CPU column says the background is not the cause. B ran no measurable processor time
    (0 ms) and still skipped 48–57. Its one job in the play is the `media-watch` lane's pump (class Background):
    the play's start pokes it, and it runs a few `exists()` calls over the project's files. A rerun of B with the
    per-class counts and every thread group's time showed background 1 queued, 1 started, 1 done, with no lowered
    tick. A lane has no thread of its own (its pump runs on a pool worker), so the job ran under one 10 ms tick and the
    column saw everything there was. C's background ran 460–770 ms over ~20 s: 2–4 % of one core against the
    process's ~2000 %. Its most active runs (770 ms) skipped 27 and 43. Under `PRESSED` the lowered thread stands at
    its checkpoint, and running it has nice +10 against llvmpipe's ~20 threads at nice 0.
  - So the excess is the rasterizer's own noise, and the signs are not tightened on it. A play where the background
    did run measurably and V-skipped moved with it would be a defect of the signs.
  - A first measurement kept the project's `render-cache` folder between runs and gave V-fps from 3 to 25 within one
    case. That is why the folder is cleared per run.
- The pending work of our fixtures is small: one index or strip job, plus the program's loudness in C. A project
  with hours of footage pends more; t4537 holds the same claim headless with 60 jobs (all done during the play, no
  underrun; with `KT_BG_DURING_PLAY=0` they wait to its end).
  - t4537's "no underrun" runs beside a whole `cargo test`, the class of found-defects 1185. If it goes red under
    load, look for the neighbours first, not the lowered pool.
- Live `idle` at rest: see task 4.3.

## D6. The class walk: every job that waits for rest or for the end of play today

| Job (lane, class) | During play after this change | What it touches that the play path also takes | Note |
|---|---|---|---|
| file thumbnails (`thumbs`, visible) | runs, lowered | its own short-lived source (invariant 5's offline path), the sidecar's connection (its own), the picture cache's insert | the cache's insert is constant time; no decoder is shared |
| effect cells (`fx-thumbs`, visible) | runs, lowered | the GPU at class `visible` through the arbiter | the arbiter puts the preview first |
| composition strips (`reel-preview`, visible) | runs, lowered | an offline render of a composition: its own sources, the GPU at class `visible` | the heaviest; the first that pressure stops, with the others |
| the index (`index`, background) | runs, lowered | its own source, the sidecar | peaks of new media appear during play |
| listen series (`listen`, background) | runs, lowered | its own source, the folder | |
| the media watch (`media-watch`, background) | runs, lowered | file stats | |
| posters (`posters`, background) | runs, lowered | the GPU at class `background` | runs on save or close only |
| analyses (`analysis`, background): loudness, program, clips, tracks, reading, key | run, lowered | their own sources | the program loudness keeps "a clean play stands in for the pass" (program-loudness-levels D5): a play over the whole program finishes it at once |
| the regular autosave (`autosave`, background) | runs, lowered | the project's text (a snapshot), the disk | the insurance autosave keeps its own unpaused lane (durability) |
| proxy copies (`copies.rs`, background) | runs; each copy's make on a lowered leaf (`copy-make`, the encoder's threads inherit it), held by pressure between frames; the copies' own thread keeps its priority for the swap, which starts a media worker | its own source and encoder | 1171's clear generation applies; the review's C1 on 63926330 |
| the disk prerender's COMPOSING (`render-cache`, its own thread; quiet and not playing) | unchanged: composes new moments only at rest | the device at full rate | disk-cache-during-play D4: composing competes with the preview for the device; what the play keeps is written during play already |
| the kept mix's disk writer | unchanged: writes during play (disk-cache-during-play D3) | | |
| the wand follow pass (`wand-follow` D4, the player's `wand-follow` thread, device class background) | runs during play, lowered (its thread asks `prio::ask(Want::Background)` at its start and is a leaf of the program's; FFmpeg's own decoder threads inherit the lowered priority, which is right), yields to `PRESSED` between frames; spans nearest the playhead first | its own source at the analysis size, the cache folder (`cache_folder::job`), the shared `WandPaths` (constant-time put) | added 2026-12-08 (spec-engine's review of wand-follow S3): its D4 waited for the end of play while the plan starved the masked layer until its path was known, so a seed added during a region loop showed Loading for the whole loop — the owner's 2026-12-06 rule. The plan's starve stays (no-partial-picture); the pass is what must not wait |
| an export's vote (`EXPORT`) | unchanged: it still pauses `visible` and `background` | | an export wants the machine; whether background work runs during an export is a separate question for the owner, not taken here |
| the close (`CLOSING`) | unchanged | | found-defects 1150 |

Nothing else waits for the end of play. The walk is the list of lanes in `Lane::open` and `Lane::service` with a
pausable class, plus the threads that read `is_playing()` to hold work (the prerender, the mix writer).

## D7. Invariants

- **5.** Unchanged: each lane's job opens its own short-lived source, shares it with nobody, promises no tempo, and its
  job is finite and cancellable.
- **6.** The callback is untouched. The ring sign of D1 is read on the render thread, never in the callback.
- **11.** No job's result depends on when it ran: a thumbnail made during play has the same bytes as one made at rest.
- **12.** The jobs wake the UI through `wake::soon` and `wake::now`, on the play's cadence (1177).
- **The program at rest costs nothing.** The lowered pool parks on a condvar, as the normal pool does. Live `idle` is
  unchanged.

## Rejected

- **Keep pausing.** It contradicts the owner's rule of 2026-12-06: in a region loop the work never ends.
- **A fixed cap while playing (one worker, normal priority).** There is no CPU priority under it, so it competes with the
  render thread as an equal. And a cap is a guess for one machine (H13).
- **Lowering the normal pool's workers while playing.** An unprivileged thread cannot raise its priority back, so the
  pool would stay lowered for the person's answers too.
- **Pausing only the GPU lanes.** The arbiter already orders the device. The CPU and the disk are what the play loses to
  a decode, and those are what the lowered pool and the pressure vote answer.

## Tests (reserved t4532–t4539)

- **t4532.** The lowered pool runs a `background` job on a `sched-low` worker. A `now` or `answer` job never lands
  there. The worker's priority is lowered at its start, and it creates no thread.
- **t4533.** `PLAYING` pauses nothing. `PRESSED` pauses `visible` and `background` at their checkpoints and holds
  `PRESS_HOLD` after its last raise. This replaces t2231's play case.
- **t4534.** The player raises `PRESSED` on each of the three signs (a starved ring, a skipped frame, a slow pass), and on
  none of them in a play that keeps up.
- **t4535.** The inversion guard. While a `sched-low` worker runs a job, no play-path lock (the engine's, the GL gate,
  the cache's insert) is waited on behind it. The trace's lock-wait records name no `sched-low` holder over a play with
  every lane busy.
- **t4536.** The analysis bar moves while playing, and says it waits only under `PRESSED` (the UI half of t3756's
  rewrite).
- **t4537.** The measurement's headless half: a play with background work pending, through the real player against a
  wall-clock output, counts no underrun and finishes the pending work during the play.
- **t4538.** The checkpoints' bound (found-defects 1183). A pressure vote is raised while each pausable lane runs a long job
  (a poster, a thumbnail of a large file, an analysis, a strip). Each stops at a checkpoint within its slowest step,
  never at its end.
- t4539: spare.
