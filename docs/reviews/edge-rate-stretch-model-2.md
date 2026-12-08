# edge-rate-stretch, section 1 re-review (9330de8d)

spec-engine, 2026-12-08. Read against `edge-rate-stretch` at `9330de8d` (features-slow): the follow-ups of
`edge-rate-stretch-model.md`, which are `stretch.rs`, `Command::StretchClip` in `model.rs`, and t4459, t4460c and t4465.
Sections 2–3 (`9654f0ba`, the gesture and the texts) were not asked and are not reviewed here. I read the code only;
nothing was built or run.

## Verdict

**Changes, one small: S1b.** S1 holds for partners without holds.
- M1, M2 and M4 are closed.
- D2.3 is closed.
- The reversed keys are right.
- N1 is a one-line fix beside S1b. N2 is a note.

## What holds

- **S1.**
  - One `k` comes from the named event (`ratio`), and every member is checked at it (`check_member`).
  - A partner's edges map about the named event's fixed edge (`member_span`).
  - t4460c shows an L-cut's tail (1 → 2 s) and a J-cut's lead (1 → 2 s) scaling, with both speeds at 0.5 and
    `source_in` unchanged. That is sync.
- **The reversed keys.**
  - `a' = si + (a − si)·k + (k − 1)·fs` follows from the reversed reading `si + d − fs − u`, with `d' = k·d` and
    `u' = k·u`.
  - t4459's reversed case checks it.
- **M1.** `is_frozen` asks the curve's keys when a curve exists, and the base otherwise.
- **M2.** `TwoTimeWarps` carries the plugin id.
- **M4 and D2.3.** The design text is corrected: the slot goes at the trunk's end; the holds' map is exact.

## S1b. A partner with holds is mis-scaled

- `member_span` maps BOTH edges of a partner by `t ↦ E + k·(t − E)` on timeline time, so the partner's whole length,
  holds included, scales by `k`.
- The named event takes `span_after`, whose played length scales by `k` while its holds keep their `len`.
- Take an aligned linked pair where both halves carry a 1 s hold. A ×2 stretch of the end:
  - gives the video `k·d_u + H`;
  - gives the audio `k·(d_u + H)`, that is 1 s longer.
  So the audio ends after the video and plays 1 s more material at the new speed.
- A partner's holds are its own: `AddHold` edits one event. Whether the app adds the pair's hold to both halves or not,
  any partner with a hold meets this.
- **The rule.** Map on each member's time without holds, as in the first review:
  - an edge of the member lies at `E + k·(unheld distance from E) + (the member's hold time between E and that edge)`;
  - the holds keep their `len`.
  For a partner without holds this is `member_span` as it is.
- **Test, beside t4460c.** An aligned pair, each half with a 1 s hold at the same place, stretched ×2 at the end. Assert:
  - the two ends are equal;
  - the two speeds are equal;
  - the holds are still 1 s each.

## N1. A reversed event's holds take the frame step they must not

- `apply_member` maps `Hold.at` with the same `map` as the keys, so it adds `(k − 1)·fs` on a reversed event.
- A hold's place on a reversed event is `hold_offset = d_u − (at − si)`, with no frame step (`project.rs`
  `hold_offset`, `hold_at`). So `at' − si = k·(at − si)` exactly.
- The keys take the step and the holds do not: map the holds with the plain `si + (a − si)·k`.
- Add a reversed hold to t4459's reversed case.

## N2. M3 also separates keys that were meant to meet

- The squeeze guard moves any key at or before its predecessor one tick on.
- A curve that held two keys at one tick on purpose (a step) is turned into a one-tick ramp by every stretch, even one
  that widens.
- Separate only the keys whose ORIGINAL times differed, or say in the doc that a step becomes a one-tick ramp.
  Either is fine; the first keeps a stretch-and-back exact.

## Summary

| # | Where | What | When |
|---|---|---|---|
| S1b | `stretch::member_span`, `Command::StretchClip`; test beside t4460c | a partner's edges map on its time without holds, its holds keep their `len` | before archive |
| N1 | `apply_member` (holds); t4459 | the holds take the plain map, without the reversed frame step | with S1b |
| N2 | `apply_member` (M3) | separate only keys that were apart before | any time |
