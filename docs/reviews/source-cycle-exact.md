# source-cycle-exact (R1–R3, F1)

spec-engine, 2026-12-07. Read against `741ba131` (mosh-sharp, off orch `9cc386ba`). It follows my review of J6/J7
(`docs/reviews/j6-j7-stage26.md`). I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** C1–C3 are follow-ups that go into `second-source-input` 2.1 before that change is archived. F2 and F3
narrow F1's promise and should land with it or right after.
- R1–R3 are implemented as written: (event, slot) nodes, a row read within the reader's extent, a stream kind reading
  its source up to the source's first stream slot, a raw read with no edge.
- The new rule refuses nothing the old one let through, so the owner's `haski.kt` still imports whole.
- Every real same-time cycle that the extents show is refused. One case is not: an event playing past its extent in a
  crossfade's handle (C1).
- F1's carry is right only in a narrower case than its scenario claims (F2, F3).

## 1. Does the rule match what plays?

**What `check_reel` builds.**
- Node `(event, s)`, where `s = −1` is the event's own material or its generator's "Hears".
- Each slot depends on the slot before it.
- A slot's source adds an edge to `(B, upto − 1)`:
  - for a stream kind, `upto` is B's first stream slot. This is the engine's `input_slots`: a stream reads B as made
    only in front of B's own stream.
  - for any other kind, `upto` is the length of B's chain, so it takes B whole.
- A `Raw` read adds no edge.
- A row read (Place, Track) reaches the row's events that overlap the reader's `[start, end)`. Touching is not
  overlapping.
- The search is an iterative DFS with on-path/done marks, which is linear. The path is reported as events, deduplicated.

**Nothing newly refused.**
- The node graph is a refinement of the old event graph: every node edge maps onto an event edge that the old check
  had.
- The window `[start, end)` lies inside the old `± 15 s`.
- So any reel the 15 s check accepted is still accepted, and the owner's project (which J7 made import whole) still
  imports. t4395's cycle case moved from two Datamosh events to two keys. That is right: two Datamosh events reading
  each other's rows are no cycle, by R2.

**Why the reader's extent is enough (my R1, now proven over the general case).**
- Follow the dependencies back from A at time `t`. Each read happens at a time no later than the one before it:
  `t ≥ t₁ ≥ t₂ ≥ …`, since a warm-up only reads earlier.
- If any step is STRICTLY earlier, A at `t` depends on A at an earlier time. That is causality, not a loop: the
  engine computes it in time order, and the recursion ends with the frames.
- A loop that never ends needs every step at the same time `t`. Then every event on the path stands at `t`, and every
  read in it overlaps, which is exactly what the check looks at.
- **Write this into `second-source-input`'s design**, not only the found-defects row (C3). It is the reason the rule
  is exact, and the next person to see a warm-up will otherwise want the 15 s back.

**C1. A crossfade plays an event outside its extent.**
- A joint transition reads handles beyond the edges of the piece, and the FX path runs on them (transitions spec,
  "Audio crossfade — … handles beyond the edges"). So the outgoing event's chain runs over `[end, end + out window)`,
  and the incoming event's chain over `[start − in window, start)`.
- Its slots read their sources there too:
  - a picture stream asks `second_index` at those positions, and that picks the source row's events by their extent;
  - a sound key takes the row as it sounds, and the row's mix includes its events' handles.
- The case:
  - A1 → A2 crossfade on row 1 at time T. A2 keys from row 2.
  - B is on row 2, ending at T. B keys from row 1.
  - In `[T − in, T)`, A2 sounds in its handle and reads B, while B reads row 1, which sounds A1 and A2's handle.
  - The check sees A2 starting at T and B ending at T. They only touch, so there is no edge, and the cycle passes.
- The engine's guards keep it from looping: the stage sort falls back to row order, and the key breaks the recursion
  at the first level. So the result is a wrong sound, not a hang.
- The fix:
  - the READER's window is its PLAYED extent: `start − (incoming joint's in window)` to
    `end + (outgoing joint's out window)`. A solo fade does not extend, because its handle toward emptiness is not
    extended;
  - for a sound row read, the row's events also count by their played extents;
  - a picture row read stays by extent, since that is what `second_index` selects.
- Add the case to t3654: the scenario's "touching end to start" pair, with a crossfade on one row at the touching
  point, is refused.

**C2. Track stages.** `check_reel` walks event slots only. A track's own key (`TrackStage.keys`) can read a row whose
event keys from the track's row, and that edge never enters the graph.
- If t772's track-level check already covers mixed track↔event paths, say so in the design.
- If it does not, add track nodes, each depending on its row's events. That is the same class as 1163.
- This is a question, not a defect I can show: I did not trace whether an event's key reads the row before or after
  its track stage.

**Small.** found-defects 1163 still ends with "a move that brings two such events within the reach is now refused".
There is no reach any more; it should say "a move that makes them overlap".

## 2. Is the exact rule in the spec?

Partly.
- The `plugins` delta's scenario is rewritten ("A cycle is only what plays as one"). It covers a minute, 5 s, together,
  touching and raw, and states the rule (event, slot; extent; stream front; raw). Tasks 2.1 records it. That is right.
- **C3:** `second-source-input/design.md` is not touched. Add a decision there with:
  - the rule;
  - the reason above ("a dependency on an earlier time is not a loop");
  - the engine's guards as a second line of defence;
  - C1's played extent;
  - what was rejected: the 15 s reach.
- The requirement's own sentence ("closing a cycle SHALL be refused by name") stays correct.

## 3. F1: are the fades heard exactly as before the fold?

Only in a narrower case than the code carries.
- **What it does now.** For each transition on the instance (or a partner), it finds the pieces of the same kind at
  the instance's edge. With exactly one such piece and an instance with no chain, the transition moves onto that
  piece, its window clamped to the piece's duration. Otherwise it reports `fade_dropped`, and the editor says so.
- The clean part:
  - a fade multiplies, and so does the level or volume, so the order against the instance's level does not matter;
  - an instance with a chain is refused, which is right: the chain would run after the fade.

**F2. An edge fade is the same only when the piece covers the window alone.**
- The sum's fade-in multiplies EVERYTHING of that kind that sounds or shows in `[0, W)`. That includes another inner
  row's piece starting at 0.4 W, or the next piece on the same row after a short first one.
- The carried fade touches only the edge piece. And clamping `out_offset` to the piece's duration makes a shorter
  fade, a different curve, when `W > piece`.
- Carry the fade only when `W ≤ piece.duration` AND no other piece of that kind meets `[0, W)`, or `[D − W, D)` for a
  fade-out. Otherwise report it as `fade_dropped`.
- Then there is nothing to clamp. Keep the clamp only as a guard.

**F3. A crossfade with an outer neighbour does not sound the same.**
- The crossfade's incoming handle reads its event's material before its start.
- For the instance, that is the reel's content before the instance's window (R.58: the reel's zero is not a wall).
  Mostly that is silence or other pieces.
- For the carried piece, it is the piece's MEDIA before its in-point, which is real sound.
- So the crossfade's first half changes. Either:
  - (a) keep carrying it, because the person's crossfade survives, and say in the scenario and in `ExpandReport` that
    the handle now reads the piece's material (`fade_changed`, or a note); or
  - (b) drop it and name it.
- I recommend (a) with the message, because a dropped crossfade becomes a cut, which is worse. Either way the
  scenario's "goes over" must not read as "sounds the same".

**Test.**
- t3657 checks the model: the transitions' ids, ends and windows. It does not check the sound or the picture.
- Add an engine case beside t3655b: unfold an instance with a fade-out over one piece, and render the window before
  and after. Sound within `AudioTol`, the picture within `FrameTol`.
- Add F2's refusal: two pieces in the window → `fade_dropped`.

**Class walk for F1.** The row names collapse, unfold, delete and Split. That is complete for "removing an event a
transition hangs on". The crop in 1164's open note (a cropped event keeps its fade-out at the crop's end) is the
remaining one, and it is already listed.

## Summary

| # | Where | What | When |
|---|---|---|---|
| C1 | `sources.rs`, t3654 | the reader's window is its played extent, crossfade handles included; for a sound row read, the row's events by played extent too | before second-source-input is archived |
| C2 | design | do track stages' keys enter the graph (t772)? say so, or add track nodes | same |
| C3 | second-source-input `design.md` | the exact rule, why an earlier-time dependency is no loop, the guards, the rejected 15 s | same |
| F2 | `ops.rs` `expand_instance` | carry an edge fade only when its window lies inside the one piece and no other piece of that kind meets it; no clamp | with F1 |
| F3 | compositions spec, `ExpandReport` | a carried crossfade's handle reads the piece's media: say so (recommended), or drop and name it | with F1 |
| — | found-defects 1163 | "within the reach" → "overlap" | any time |
| test | kt-engine | unfold render equality (`AudioTol`/`FrameTol`) and F2's refusal | with F1 |
