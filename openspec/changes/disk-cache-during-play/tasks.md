# Tasks: disk-cache-during-play

> DESIGN (spec-engine, 2026-12-06). Tests t4526–t4531. Executor: mosh-sharp, after the H25 crash (the render-cache muxer). Areas:
> kt-engine (`render_cache.rs`, `mix_disk.rs`), kt-media (`segment.rs`), kt-prio. Read: design D1–D5, video-plan's prerender
> requirement and its design, durable-history-and-mix D11, deadline-thread-priority D6, kt-engine `CLAUDE.md`.

## 0. Notes first

- [x] 0.1 Proposal, design (with the class walk), deltas `video-plan` (renamed + modified), `audio-render`; the durable-mix
  delta edited in place; `--strict`
- [x] 0.2 Q92 moved to Answered in `docs/owner-checks.md`

## 1. The encoder

- [x] 1.1 The processor encoders in the cascade (D2); t4528, t2986 rewritten

## 2. The frames writer

- [x] 2.1 The writer thread, the offers, the skip-when-full rule, the background device class (D1); t4526, t4530
- [x] 2.2 The prerender only composes and offers (D4); t2984
- [x] 2.3 The measurement of D2 (release, heavy showcase, writer on/off) written into the design
- [x] 2.4 The trace's flag and `trace cache` (D5); the live `render_cache` rewritten (t2988)

## 3. The mix writer

- [x] 3.1 `mix_disk` on its own lowered thread, writing while playing (D3); t4527

## 4. Rest

- [x] 4.1 The writers end when drained; t4529, live `idle` on the heavy showcase; What's new; the guide's cache paragraph

## 5. Before archive (spec-engine's review of 112b0a93)

- [ ] 5.1 2.3 again with the cost apart from the gain: the first lap only, the cache emptied before each run, at least
  three runs writer off and on, V-skipped and V-fps each on its own; the run on a machine with a GPU as a row in
  `docs/owner-checks.md` (none here). If the cost holds, the design's next step: the writer waits while the display falls
  behind (V-skipped grows). The first measurement mixed them: run 1 cost (V-fps 1.8 against 2.4, V-skipped 90 against
  29), run 2's display already played restored moments. First try 2026-12-07 on the linear 0–20 s: the writer's own
  read held the device under a loaded machine and froze the preview (found-defects 1165, fixed: the read runs on a
  worker of normal priority, t3656); the measurement waits for a machine not loaded by other sessions. Row C24 of
  owner-checks asks for the run on a machine with a GPU.
- [x] 5.2 The live `render_cache` red whose output the next run overwrote: a found-defects row with that run's trace
  (`trace cache`, `trace loading`) and its cause named. Ten runs with their outputs kept: one red (found-defects
  1160, two reads of one moment at once, fixed with t3653); The whole run's other reds: t1521 (found-defects 935), t3902 (green after orch was merged, 22670b23). Ten more after the
  fix: 1161 (two reds from a disk under the folder's reserve) and 1162 (the opening's frame read again under another
  present key, durable-moment-key's class)
- [x] 5.3 found-defects 1155 (reopen_cache's first try: part of the sound after a late facts clear): the cause found; a
  green retry is not a fix. Found in the red first try's kept trace: a paused prefetch skipped its pass after the
  store was cleared (its pass state had not moved); the store's forget count is now part of it (1155, 1158)

## Built (mosh-sharp, stage26-first-tries, 2026-12-06)

- 1.1: the segment codec takes the export cascade's whole length: hardware H.264, libx264 at `Speed::Fastest`
  (`ultrafast`), then `mpeg4` with a fixed quantiser (`flags +qscale`, `global_quality` 2×118). MJPEG of D2 is replaced
  by mpeg4: it is the cascade's existing tail and, like MJPEG, built into every libavcodec. t2986 rewritten, t4528.
- 2.1 (after spec-engine's ruling, bbfae5dc): two threads. `render-cache` (normal priority) composes the rest's
  prerender and opens the segment readers; for every moment the display keeps it OFFERS (key, executor handle, state,
  store; no copy) into a bounded queue (two segments' worth; full — it parks until the writer drains half).
  `render-cache-write` is a lowered leaf: it reads each kept composite back at class `background` (`read_kept`) and feeds
  the segment's muxer; a gap, a new state, the segment's length or 1 s with no offer closes a segment; a composite gone
  before it is read goes back as lost. EVERY kept moment is written (the ruling's 4: the cap bounds it, not its cost;
  `pays` removed, `read_median` kept as a figure for cache-graphs). t4526, t4530 rewritten, t3647 back to "whatever it
  costs"; thread_priority and dist_guard list the thread as lowered.
- 2.2: composing stays gated by the quiet, Play, an export, the close; offering kept moments only by an export.
- 3.1: `mix-disk` is a lowered leaf thread of its own (no lane, no pause vote): a block goes to disk as soon as its 64
  bursts are handed, a part-filled one 3 s after its first burst or at once when the play stops. t4527, t4529.
- D5: the trace's `render_cache` kind 13 (`DURING_PLAY`) per segment, `MIX_WRITE` with `a` = playing; `trace cache`
  says "written while playing" and the mix bursts written while playing.
- 2.4 (re-verified on the two-thread writer: 24 written while playing, 25 restored; reopen_cache's picture check restored,
  2.0 of 2.0 s after the restart): live `render_cache` presses Play at once (the former scenario rested 106 s first and the rest's prerender wrote
  the whole loop before Play, so nothing was left to write while playing): 25 of the loop's 25 moments on disk while it
  plays, closed while playing, 25 restored after the restart; the trace names libx264 and the moments written while playing.
- 2.3: measured on a release build, writer on and off twice each (design D2's table): 0 callback underruns
  everywhere, V-fps within the spread, all kept moments written while playing.
- D5's "writing": the Persistent cache control says "Writing to disk (<encoder>)" while the writer has work (probe
  `diag.pcache.writing`).
- 4.1: the live `idle` on the heavy showcase green twice (2026-12-08), once its reads waited for the trace's writer and the opener (found-defects 1172).
