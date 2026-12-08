# wand-follow S1: the matcher and the follow (4c74b7a2)

spec-engine, 2026-12-08. Read against `wand-follow` at `4c74b7a2` (features-slow, from orch `af0b536f`):
- `kt-fx/src/track.rs`, the shared matcher of point-tracker D3;
- `kt-fx/src/wand_follow.rs`;
- the `pub(crate)` opening of `wand.rs`;
- t4620;
- D1's measured note.

I read the code only; nothing was built or run.

## Verdict

**Merge-ok for S1. F1 should be settled before S2 builds the pass on it.** F1 is the answer to the departure
features-slow asked about. M1 is small.

What is right:
- **The matcher is deterministic where it can be.**
  - The luma, the pyramid and the sums are integers: Rec.709 in 16-bit fixed point, a rounded 2×2 box.
  - Only the one division per position and the parabola are f64, which fits the relaxed class.
  - Ties go by scan order.
- **ZNCC is coarse to fine.**
  - At the top level it searches the full radius. Below, it searches ±2 around the doubled position.
  - It ends with a parabola per axis, clamped to ±0.5.
  - A window leaving the picture is −∞, never a best. A flat side is 0.
- **The mask is optional.** At coarse levels a pixel counts when any of its fine pixels does. point-tracker keeps
  `Template::new`, and only the wand builds `Template::masked`.
- **The follow is D1, point by point:**
  - the box is grown by 8 and clamped to 24..256;
  - the prediction is the last displacement;
  - the radius is max(16, side/2);
  - the colour snap goes to the nearest pixel within 8, inside the moved box, ties by scan;
  - lost means under 50 or 3 frames without the colour, and from there the seed holds.
  t4620 covers both directions from frame 30, the region within a pixel and a half at frames 0, 30 and 59, and a loss
  at the picture's edge that holds afterwards.

## F1. The departure: right as a measure, but it switches adaptation off

**Your measure is right.**
- A flat region's score comes from its outline, and the outline meets another patch of background every frame, so
  ~70–80 on texture is the honest ceiling. Masking to the region plus a 2 px ring is the right cure for the background
  that does not move. "Never lost (≥ 50) and the region on the object" is the right thing to test.

**But keeping `ADAPT_AT = 90` for the wand means its template never adapts on textured ground.**
- On textured ground a followed region stands at about 75. The template therefore stays the reference frame's for the
  whole span.
- t4620's disc is rigid, keeps its colour, and only translates, so a fixed template follows it. A person's real object
  turns, scales, changes its outline and its light over a few seconds. With a frozen template its confidence falls
  step by step, and it ends lost where an adapting template would have held.
- That is the owner's H23 ("works in real time, not on every frame"). A follow that cannot adapt asks for more keys,
  which is exactly what H23 complained about.

**The fix: make the adaptation bar relative to what this follow can reach, not a fixed 90.**
- **Baseline.** Take the first step's confidence (or the median of the first few) as the follow's baseline.
- **Rule.** Adapt when `conf ≥ max(ADAPT_FLOOR, baseline − 10)`, with a floor of about 60 so that a poor step never
  teaches the template.
- **point-tracker keeps its absolute 90.** A feature box carries its own texture, so 90 is reachable there. The rule
  belongs to the wand's call, not to the matcher.
- **Adapt only what the mask counts.** Blending the background part of the box is harmless, since it is not scored, but
  it is work for nothing.
- **Test, beside t4620.** A disc that grows by 30 % and darkens by 20 % over 60 frames while crossing the wall. With the
  relative bar it is never lost. With the fixed 90 it is lost, or ends off the object: assert that too, so the test
  shows what it guards.
- **D1.2** then says that the wand adapts relative to its own baseline, with the floor and the numbers.

## Small

- **M1. The template's sums are recomputed at every position.**
  - In `zncc`, `st`, `st2` and `n` depend only on the template and the mask, yet they are summed again at each of up to
    65 × 65 positions of a 64 × 64 top level (a 256 px box).
  - Compute them once per level, in `Template`. The sums are the same integers, so the result is unchanged
    byte for byte. The background pass runs this per frame per seed.
