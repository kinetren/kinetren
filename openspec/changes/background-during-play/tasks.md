# Tasks: background-during-play

> DESIGN (spec-engine, 2026-12-08). Tests t4532–t4539 (t4539 spare). Areas: kt-time `sched` (reasons, the lowered
> pool), kt-engine `player` (the pressure vote), kt-app (the bar, Diagnostics' line, the lanes' walk), live scenarios.
> Read: design D1–D7, one-scheduler D1–D3, disk-cache-during-play D1, deadline-thread-priority, kt-time and kt-app
> `CLAUDE.md`.

## 1. The scheduler

- [x] 1.1 `why::PRESSED`; `pausing()` drops `PLAYING` and takes `PRESSED` for `visible` and `background`; t4533 (t2231's
      play case rewritten by this request)
- [x] 1.2 The lowered pool `sched-low-<i>` (a quarter of the cores, 1 to 3): lowered CPU and idle I/O at each worker's
      start, leaves; `visible` and `background` run there; t4532

## 2. The pressure vote

- [x] 2.1 The player raises `PRESSED` on a starved ring, a skipped frame or a slow pass, held `PRESS_HOLD` after the last;
      read where each is already known; t4534
- [x] 2.2 (`sched::note_play_lock` from `kt_gpu::holds::lock` for the window's and the preview's device records any play-path lock a `sched-low` worker takes; t4535 runs the effect cells of a heavy event while playing and finds none; t4535b the control. Walked: the lanes render on the offline engine (headless role, no play-path lock); the copies' lowered `make` holds its own state, a constant-time read of `raised`, its own source, encoder and file, and the cache folder's lock only tried) The inversion walk of D6 in code: every lane's job reaches a play-path lock only through an aside or the arbiter;
      t4535
- [x] 2.3 Checkpoints at most ~50 ms of work apart in every pausable lane's job (the poster's passes, a thumbnail's
      packets, an analysis' blocks, a strip's frames, a copy's frames; found-defects 1183); t4538
      (done: `sched::checkpoint_here`, counted per lane (`Lane::checkpoints`: a count per class took the neighbours' jobs, the class of found-defects 1022); the decoders between packets, a thumbnail between its open, decode and encode, the offline render between frames and blocks (strips, posters), an analysis between chunks through `BgCtl::should_stop`; copies held by pressure, each make on a lowered leaf. t4538 at the scheduler (stops within a step), t4538b a real thumbnail's decode (hundreds of checkpoints), t4538c the program's loudness (one per chunk). The step with none inside: the open of an FFmpeg source, ~40 ms in debug)

## 3. What is said

- [x] 3.1 Diagnostics' scheduler line names `PRESSED` and since when
- [x] 3.2 The analysis bar: moves while playing, says it waits only under `PRESSED`; `ui-classes-12-05`'s bar requirement
      edited in place (or MODIFIED here if archived first); t3756 rewritten, t4536
- [x] 3.3 t2238 and t2495 rewritten by this request (D4)

## 4. Measured

- [x] 4.1 Live `sched_pause` rewritten (D4): filling during play, the test seam's pressure stops it; no underrun
- [x] 4.2 D5's three cases ×3 on the heavy showcase (release, `/dev/shm`): V-fps, V-skipped, underruns, CPU, jobs run
      during play, the share of `PRESSED`; written into D5 with the verdict; t4537
- [x] 4.3 Live `idle` at rest unchanged; What's new ("Thumbnails, waveforms and analyses keep going while you play")
      (done: 4.1 on the plain showcase looped, see the spec scenario's note; 4.2 the tables and the verdict in D5,
      `src/scripts/bg-play-measure.py`; 4.3 live `idle` green on this tree, the What's new line in kt26.12)
