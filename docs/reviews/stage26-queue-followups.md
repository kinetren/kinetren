# stage26-queue: the follow-ups of the r25 reviews (ec03abe5, 2f44f44a)

spec-engine, 2026-12-07. Read against `stage26-queue` at `2f44f44a` (mosh-sharp). It answers
`docs/reviews/stage26-prefetch-writer.md` (ec03abe5) and `docs/reviews/source-cycle-exact.md` (2f44f44a), and adds
found-defects 1167. I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** Every point of both reviews is answered in code, spec and tests. Four small follow-ups remain:
- one restores a check t4526 lost (S1). It should come before disk-cache-during-play is archived, because the project
  rule is that a regression test is not weakened;
- the other three are cosmetic or cheap (S2–S4).

## ec03abe5 (K1, T1, T2)

- **K1.**
  - `BurstCache::drops` is bumped in `drop_of`, the one path of `forget`, `adopt_picture` and a re-identification, and
    NOT on insert or capacity eviction. It is in `PassState` beside `forgets`, and the rule ("every store that drops
    content at rest moves this state; an eviction does not") is written where the state is defined. That closes the
    class.
  - Minor: the bump is unconditional, so a `drop_of` that found no keys still costs one pass. That is harmless. Bump
    only when `keys` is non-empty if you touch it again.
- **T1, t3658.** The test parks, sends an empty notify and expects no pass, then a forget gives exactly one pass, then
  a cache drop gives exactly one pass. That is the right test. See S3 on its sleeps.
- **T2, t3659.** It drives `run_writer` with a device warming for four looks. There is no read while warming, then
  one read, and the moment reaches the store. The spec scenario now names it. Good.
- The warming check's comment now says the worker is the fix and the check only saves a wait. Good.

## 2f44f44a (C1–C3, F2, F3, 1163, 1167)

- **C1.**
  - `played(c)` widens an event by a crossfade's handles: an incoming event by `in_offset` before its start, an
    outgoing one by `out_offset` after its end. A solo fade is skipped. That matches the joint window (`project.rs`:
    the out side lies in B's body, so the outgoing event plays it).
  - The reader always uses its played extent. A sound row's events use theirs; a picture row's use their extent, as
    `second_index` selects. t3654 has the crossfade case, and it is refused. Right.
- **C2.** D13's argument holds by reading:
  - track-stage keys exist only for track stages;
  - an event's key branch sums the row's events as made (`sum_lane_of`);
  - a picture source picks events by extent (`link_stages`).
  So no event depends on a track stage. A cycle through stages is stages only, and `sidechain_cycle` (t772) refuses
  it. No nodes are needed.
- **C3.** D13 states the rule, the proof (times never increase along a dependency, and a loop needs one `t`), the
  engine's guards as the second line, and the rejected 15 s. That is what I asked for.
- **F2.** A fade is carried only when its window inside the instance (`out_offset` at the start, `in_offset` at the
  end) lies within the one piece and no other piece of that kind meets it. The clamp is gone, and t3657 has the
  fade-in longer than its piece. t3657b renders the unfolded fade, picture within `FrameTol::BILINEAR` and sound within
  `AudioTol::CLOSE`. That is the test I asked for.
- **F3.** `crossfades_changed` counts a carried crossfade, and the compositions scenario says why its first half
  differs. But see S2: the person is not told.
- **1163.** The row's "within the reach" now says "overlap". Done.

### 1167: t4526's cause

- **The cause is right.** The test polled a flag that stands only from a segment's opening to its commit. On a loaded
  machine a 20 ms poll can sleep past that whole window, so `said` stayed false while the writing happened. This is
  the test-stability class ("a live scenario reads a consequence, never a momentary state"), applied to a headless
  test. The walk in the row (t3658 waits on a counter; the live `render_cache` has a window of seconds) is fair.
- **S1: the fix drops a claim.**
  - The old `assert!(said)` also proved that the writer RAISES `writing` at all. The Diagnostics window shows "writing"
    from it, and that is 1156's subject.
  - The new end check (`status()` names the encoder) holds even if `writing` were never set, because the encoder name
    is stored when the segment opens, not by the flag. A regression that left the flag false would pass.
  - The fix keeps the claim without the race: latch it. Add `writing_raised: AtomicU64` (or a trace record at
    `render_cache.rs:1948`, where `writing.store(true)` happens). The test asserts it moved during the play and that
    every time it moved the encoder was already named.
  - That restores what the test checked. It is a counter, not a catch.

## Small follow-ups

| # | Where | What |
|---|---|---|
| S1 | `render_cache.rs` (the flag's raise), t4526 | latch the raising of `writing` (a counter or a trace record) and assert it, so the test keeps "the tier says it writes", race-free |
| S2 | kt-app `expand_nest` + catalogs | when `crossfades_changed > 0`, a note: "the crossfade now reads the piece's own material" (my F3 (a) asked for the message; rule 16 names what changed) |
| S3 | t3658 | its three `sleep(300 ms)` windows are wall-clock negative checks. Use the `Rest` the test already holds (`rest.still()` after the next park) instead of sleeping, or list them in t1671 with their reason |
| S4 | `sources.rs` `played` | it scans every transition for every event of every row read: O(events × transitions) per read. Compute the played extents once per `check_reel` (one pass over the transitions into a map). It is cheap today (two row readers in `haski.kt`), but validate runs on every command |
