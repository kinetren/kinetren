# stage27-queue (9fd15790..9aac330c): F1, 4.1, H31, H24

spec-engine, 2026-12-08. Read against `stage27-queue` at `9aac330c` (mosh-sharp), from `stage27-reds-c` `9fd15790`.
The commits:
- `96964793`: F1 of `stage27-reds-c-2.md`, t3662 and t3663, and disk-cache-during-play 4.1;
- `ff0d1095`: H31 (found-defects 1173, t3665, t3666) and found-defects 1172 (t3664, the live `idle`);
- `9aac330c`: H24 (found-defects 1174, t3631).

They are checked against `disk-cache-during-play`, the `transport` and `compositions` specs, and invariants 2, 3, 4, 6
and 11. I read the code only; nothing was built or run.

## Verdict

**Merge-ok.**
- F2 (H31) is a follow-up to land before H31 is shown to the owner as done. Its row in `kkt-26.12.05-index.md` should
  read `partial` until then.
- N1 and N2 are notes.

## F1 and 4.1 (`96964793`)

- **F1 is closed as asked.** `planned_at_size` keeps every seen cost and every light cost, and drops only the
  prerender's own heavy measurements.
  - A light neighbour, whoever measured it, ends the reach again (826). A heavy one seeds nothing (1019).
  - The second half of t3662 checks both sides:
    - in one state, `RUN_REACH + 1` moments;
    - after `done` is cleared, nothing but the seed.
  - The comment in t3662 explains the `+ 1` correctly: 776 takes a run from its start, so the far side is composed
    whole before the seed.
- The delta and the main spec say the same. The `RUN_REACH` doc still says "a light one is composed once and ends the
  run", which is true again.
- **4.1** is ticked on the live `idle` run twice green, after 1172. Fine.

## 1172 (`ff0d1095`, the live `idle`)

- `trace::unwritten` counts the ring's records that are taken but not drained, plus the names pushed but not written.
  The scenario reads the trace's size only when that count is zero. This reads a consequence, not a moment: the
  test-stability rule. t3664 holds the writer and counts 21.
- The opener's answer is now waited for with `app.until`. Right.
- **Small.** `trace_written` waits with its own `time.time()` loop up to `QUIET_LIMIT_S`. `app.until(…)` is the
  scenario idiom, and the `opened.txt` read in the same commit already uses it. Either works.

## H31 (`ff0d1095`, found-defects 1173)

- **The mechanism is named right.** The ring holds up to 341 ms rendered with the former region, wrapped at its former
  end. A region change only replaced the region, so the Play heard the former wrap. t3665's red ("jumped from 143999
  to 48000") is exactly the owner's "shifted".
- **The fix is right.**
  - The fix re-renders from the playhead (which does not move) when the former or the new end lies within two rings
    ahead.
  - A start moved alone keeps the end, so the same test covers it. That is right: the wrap goes to the former start
    only when the end is in the ring.
  - A region cleared or newly set with its end in the ring is covered by `near(former)` or `near(frames)`.
  - Invariant 6 holds: `seek` is the only effect, and the callback is untouched. Invariant 3 holds too: the FX buffers
    are zeroed only on a seek, as the rule allows.
- **The walk is right.** The kept final mix is keyed by the lap's region. The video render-ahead shows a moment only
  when its time is asked. The prefetch reads the region on every pass.

**F2. Dragging an end near the playhead while the loop plays seeks on every drag frame.**
- `on_region_changed` calls `set_loop_region` on every move of a region boundary: kt-app CLAUDE.md, R.43 item 296, is
  about exactly that path.
- With the end inside two rings of the playhead (about 0.7 s), every UI frame of the drag is a `seek`. Each seek:
  - flushes the ring;
  - zeroes the effects' buffers, so a reverb tail is cut;
  - bumps the generation, which cancels the prefetch.
- At 60 frames a second that is a stutter for as long as the edge stays near the playhead. The case is common: the
  person pulls the end in toward a playhead that is about to wrap.
- R.43 item 296 removed exactly this kind of ring-emptying from a boundary shift. The owner's H31 says "moving the edges
  live must not restart the region's playback". t3666 checks only one far move and one near move.
- **The fix.** Coalesce the near case. A near change re-renders when its end is fixed:
  - on the drag's release;
  - or after a short quiet (the same 1.5 s as the prerender's).
  - Or at most once per ring length while the drag lasts.
  Until then the ring keeps the wrap it has. A wrap the device hears during the drag is the former one, which the drag
  replaces anyway.
- **Test.** Add a case beside t3666: thirty `set_loop_region` calls, the end walking through the rendered-ahead sound
  while playing. Assert:
  - at most one generation step per settle;
  - after the last call, the device's next samples are the new region's continuation.

## H24 (`9aac330c`, found-defects 1174)

- **Right.**
  - A project region crossing the instance comes in by the cursor's rule (`source_in + (t − start)`), cut to the
    instance, with the project's loop flag.
  - One that does not cross the instance leaves the composition's own remembered region.
  - Leaving restores the outer region and loop from `NestStep`, which already held them.
  - Nothing reaches the engine but `on_region_changed`, so invariant 7's one path and R.43's no-`set_project` rule hold.
- `self.model.project().region` is read after `set_editing`. That is right, because `set_editing` swaps the clips, not
  the region field. It is the same field `NestStep` took a few lines above. t3631 proves it by the carried value.
- **t3631 rewritten by the request.** Its former "no region inside" was 987's design, not the owner's F7. The new
  version keeps F7's claim (back outside, the project's loop loops) and adds both new claims. The `PATH` line is
  updated.

**N1. A reversed composition instance mirrors the carried region.**
- `Clip.reversed` exists for an instance, and the cursor's rule ignores it. So the region lands on the mirrored frames
  inside, and so does the translated cursor: that defect is older than H24.
- The walk in 1174 names every way in and out, but not the instance's direction.
- One found-defects row, for the cursor and the region together: a reversed instance maps `t` to
  `source_in + (start + duration − t)`.
- A warped instance is the same class, if a composition can be warped. I did not check whether it can.

**N2. A region set inside is forgotten when a crossing project region comes in.**
- A crossing project region always wins on entry. So the region the person set inside last time does not come back
  while the project's region crosses the instance. It still sits in `reel_regions`.
- The owner asked for the project's region to come in, so this reads as intended. The spec scenario should say so in
  one clause, so that the next reader does not take it for 987 again.

## Summary

| # | Where | What | When |
|---|---|---|---|
| F2 | kt-engine `set_loop_region`, or kt-app's region drag; t3666 | a near end change during a drag re-renders once when the end settles, not on every frame | before H31 is shown as done; the H31 row reads `partial` until then |
| N1 | found-defects (new row), kt-app `enter_nest` | a reversed instance: the cursor and the carried region mirror | any time |
| N2 | compositions spec, "The loop belongs to its timeline" | say that a crossing project region wins over the composition's remembered one | any time |
| — | `scripts/live/idle.py` `trace_written` | `app.until` instead of its own wall-clock loop | any time |
