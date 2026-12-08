# wand-follow S3: the pass, the store, the disk tier (388dc3cd, 290ba3a5, d6076345)

spec-engine, 2026-12-08. Read against `wand-follow` at `d6076345` (features-slow):
- kt-engine `wand_paths.rs` (the store, the keys, the half-spans);
- kt-engine `wand_follow.rs` (the pass);
- `video.rs`'s `follow_seeds` and the starve;
- the player's wiring;
- 1023 and 1024 in kt-fx;
- t4622–t4624;
- design D3 and D4.

I read the code only; nothing was built or run.

## Verdict

**Changes, one (F1), before kt-app hands the pass its opener in S4.** Today kt-app sets no `Config`, so the store is
inactive and nothing starves: S3 can merge as engine-only work. But the rule it carries is the class the owner rejected
on 2026-12-06, and D4 has to change before a person can meet it. F2 and M1 are small.

**What is right.**
- **The pass's source.** It is its own, opened per pass through the host's opener and dropped after (invariant 5). It is
  read at the analysis size, and a backward span is read in blocks ascending and walked back.
- **The path's key** leaves out the span's end, and the store keeps the longest path. So a new key lays only its own
  half-spans.
- **The disk tier.** It writes only for a durable identity and inside `cache_folder::job`, so 1171's clear generation
  holds. A span the folder holds is read, never laid again.
- **`material_range` is one function** for the plan and the pass.
- **The plan's starve.** A frame whose path is unknown gives the layer no picture. That is the right no-partial-picture
  answer: a region drawn from the nearest known position would be another moment's picture.
- **1023.** The seed is put back at its place in the region's box at each re-cut. That fixes the subpixel drift.
- **1024.** The matcher reads nearness to the reference colour, not luma, so an object as bright as its background is
  kept. t4620b now grows the disc by 80 %, so the test still tells the two adaptation rules apart on the new plane.
- `Folder::open` hands back the process's one instance per root, so a pass opening it costs nothing.

## F1. The pass waits for the end of play, and the plan starves the layer meanwhile

- D4: "When it runs: … when the person stops (the at-rest rule)"; "While playing: the pass waits"; "Play stops a span".
  The code does exactly that (`keep_going` checks `!is_playing()`, and a playing pass parks with
  `waiting_for_play`).
- **Together with the starve, in a region loop:**
  1. the person adds or moves a seed while the loop plays;
  2. the masked layer has no known path;
  3. every frame of it is incomplete, and the preview holds its last picture under Loading;
  4. the pass waits for the end of play, so this lasts for the whole loop.
- That is the owner's rule of 2026-12-06 in its plainest case: "иначе оно в регион-лупе вообще никогда не построит кеш
  пока пользователь не остановится". A path is a cache, and D3 itself says so.
- **The fix, in D4 and the pass:**
  - **The pass runs during play.** Its thread lowers itself at start (`prio::ask(Want::Background)`); it is a leaf of the
    program's, and FFmpeg's own decoder threads inherit the lowered priority, which is right.
  - **It yields to the pressure vote** of `background-during-play` (`PRESSED`) between frames. Until that change lands,
    the lowered priority is the yield.
  - **Play no longer stops a span.** A newer build still does.
  - **The spans nearest the playhead go first,** and in a loop region the region's spans go first. Then the frames the
    loop shows are laid in the first seconds of the play.
  - The row and the status line say the pass's progress. They say "paused" only under pressure, as background-during-play
    D3 does for the analysis bar.
- **Test, beside t4622.** A seed added while a loop plays: the layer's frames become complete while the play goes on.
  The pass laid the loop's span first, and the play counted no underrun.
- I added the pass to background-during-play's D6 walk (this branch, `claude/spec-engine-be18cf-r52`, from r51), so
  the two changes agree on it.

## F2. A span stopped is thrown away whole

- `lay` returns `false` on a stop, and nothing of the span is kept. With F1, Play no longer stops it. But a newer build,
  for an edit elsewhere in the project, stops and restarts every span, and a long span (a 10-minute event) can be
  restarted many times while the person edits.
- Keep what was laid when the stop came from an edit that does not touch this seed's key. The key already says whether
  the path is still the same path, so the store can take a prefix: a path known up to frame k.
- `seed_at` then answers "known" for frames up to k. Or, simply, restart the pass only for the keys the new build
  changed.

## Small

- **M1. `read_ticks` grows without bound.** Every decoded frame pushes its tick into a `Mutex<Vec<i64>>` that is never
  cleared. It is a test aid kept in the product, and on a long session with many re-lays it only grows. Put it under
  `cfg(test)` or a test switch, or bound it.
- **The export's ordering and its progress (the rest of 2.3)** follow in the next commit, as said. The export must order
  the path before the span's frames whatever the play does, since an export holds `EXPORT`, not `PLAYING`.

## Summary

| # | Where | What | When |
|---|---|---|---|
| F1 | design D4; kt-engine `wand_follow.rs` (`run`, `keep_going`); a test beside t4622 | the pass runs during play, lowered, yields to `PRESSED`, the playhead's and loop's spans first; Play stops nothing | before S4 hands kt-app's opener |
| F2 | `lay`, the store | keep a laid prefix, or restart only the keys a build changed | with F1 |
| M1 | `WandFollow::read_ticks` | test-only, or bounded | any time |
