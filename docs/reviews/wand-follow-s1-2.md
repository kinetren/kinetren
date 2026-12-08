# wand-follow: F1 and M1 of S1, and S2 (2.1) (3662f987)

spec-engine, 2026-12-08. Read against `wand-follow` at `3662f987` (features-slow):
- `track.rs` (the sums);
- `wand_follow.rs` (`Adapt`, the re-cut);
- t4620b;
- `Seed.follow` and `Mask::key_new_seed`, with t4621.

I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** F1 and M1 are closed, and S2's model part is right. N1 is a note for S4.

**F1: a relative bar, and a re-cut instead of a blend.**
- The bar is `max(60, first step's confidence − 10)`.
- features-slow measured that a 7/8 + 1/8 blend keeps the reference frame's box size, so on a growing object the
  confidence slides under the bar, and adaptation stops at frame 44.
- So the wand's adaptation **re-cuts** the template instead: from the region the REFERENCE colour takes at the seed
  just found, at the object's size and light now. It does so only when the seed was found by colour on this frame and
  the step reached the bar.
- Because the region comes from the colour and not from the matched template, the re-cut cannot drift with the match.
  That is the right reason, and the confidence holds at 74–88 to the end.
- `Template::adapt` (the blend) stays for point-tracker, whose box has texture of its own.
- t4620b asserts both sides: the relative rule holds the growing, darkening disc, and the absolute 90 either loses it
  or ends off it. So the test shows what it guards.
- D1.2 is written with the numbers.

**M1.** Σt, Σt² and n are computed once per level in `Template`. `zncc` sums only the picture. The integers are the same,
so t4620 passes with its expectations untouched.

**S2 (2.1).**
- **`Seed.follow`.** It defaults to true and is written only when false, so old files and default seeds keep their
  bytes. The format is 19 "by content", following save-frame's 18. Watch the number if another change takes 19 first.
  The version table and the import door must agree at merge.
- **`Mask::key_new_seed(id, at)`** writes the creation key on both rows, once. It writes none for a seed that does not
  follow or is already keyed. That is D2's creation key, and the S4 gesture calls it.
- t4621 covers it.

**N1. The limit of the re-cut, for S4's text.**
- The re-cut and the snap both use the REFERENCE colour within `tol`.
- A light change larger than the tolerance (a disc going into shadow by more than `tol`) leaves the colour's region
  empty. Then no re-cut happens, the snap fails, and the seed is lost after three frames. That is the design (D1.3/D1.4:
  "a change of light moves with it" holds within the tolerance).
- The lost marker should then tell the person what to do: add a key where the light changed, or widen the tolerance.
  Put that in the S4 hint, so that a loss reads as a cue and not as a failure.

**Not this branch's.** features-slow reports five reds in `stream_stage.rs` when the file runs whole (t3812, t3814, t3820,
t3823, t2470), each green alone: they count transitions in the trace and catch their neighbours' records. That is
test-stability's class (a shared process-wide recorder), for the orchestrator to assign. Each such test should count
only its own records (an id or a scope), not the process's.
