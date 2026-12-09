# Review: fx-graph-outputs D13 and D14, design only (d31005ea, from orch cfd4d569)

Read against the tree at d31005ea: `plugins/fx-video-camera/src/lib.rs` (the uniforms around 690–850),
`plugins/fx-video-codec/src/{mosh.rs,codec.rs}`, and `kt-fx/src/plan.rs` (`Lowered`, `ChainPlan`).

Verdict: **the direction is right for both. Build after E1–E3 are written into the design.**

## D13, camera_isp

The shape is right. Each stage output is an `Out` with the View pass's own `u`, and it leaves `Prev` alone, so with
nothing wired the line and the stored-frame cycles stay as they are. A bypassed stage's output is its input. The
View row keeps its picture through `Save(n)`/`Saved(n)` when a later stage is wired.

**E1 — luma and chroma without YUV are taken at the wrong place.** D13.3 puts `LUMA_OF_RGB`/`CHROMA_OF_RGB` after
LENS_CORRECT. But the YUV pass (`p4`) does not run only when `yuv` is on. It also runs for luma noise reduction,
chroma reduction, sharpen, false-colour suppression and purple fringing (`p4 = yuv || luma_sigma > 0 || chroma_amt >
0 || sharpen > 0 || fcs > 0 || purple > 0`). With `yuv` off and any of those on, the line's last RGB is p4's, not
LENS_CORRECT's.

So "the two forms agree within one code value" (t4307l) holds only when all five are at 0. Otherwise the output
misses the sharpening and the noise reduction the person sees in the line.

Fix: take the `_OF_RGB` view after the line's last RGB pass (p4 when it runs, else LENS_CORRECT). t4307l then also
runs with sharpen and luma NR on.

**E2 — say which chroma samples "chroma" shows.** `p5` (the CHROMA pass: the subsampling choice `chroma` and the
decode back) runs only when `yuv && !luma_view`. A View of luma or chroma turns p5 off. So:
- the View's chroma is the YUV pass's Cb/Cr before the subsampling;
- an output "after YUV" is that too.

The equality in t4307k holds only for that point. The design must say that the output does not show the 4:2:0 or
4:1:1 loss, which is what a person may expect from a stage named "chroma". If the loss is wanted, it is an eighth
output after p5, with `MAX_OUTPUTS` = 8 then full. Either way, name the point in the View list's words, so the dot's
name and the View row agree.

Not findings:
- Running the passes to the furthest wired stage costs only when such a stage is wired.
- `Out` at frame size from a sensor-grid stage uses the View's own sensor-grid flag.
- The paired sound is untouched, and right to be: the outputs are reads of the picture's run, not new device state.

## D14, datamosh

The vectors are the applied ones, and that is right: the picture moves by them. The block picture is drawn without
smoothing. The stream contract grows by one method with an empty default. The line is unwired byte for byte.

**E3 — the vector the output shows must be the one the carrier applies, computed the same way.** The carrier already
turns a codec vector into layer pels with `carry_scale(v, vis, codec)`, rounded half away from zero, and maps a
pixel to its block with the integer formula `x·codec / (vis·bs)` (`codec.rs` 515–545). D14.2 says "scaled from the
coded grid" and "integers, no rounding". After scaling they are not integers until rounded.

Fix: name `carry_scale` on the luma plane (shift 0) and the same block map. Then the output equals what moved the
picture, exactly, and the displacement pin reads the same integers. With the history at preview size the coded grid
differs between the preview and an export. The output then follows the picture's own rule: the two agree within one
codec pel scaled to the layer. D14 says so.

**(a) The clamp at ±127.** It will be hit, and not rarely:
- the search goes up to 64 codec pels (`mosh.rs:78`);
- the vector edit scales them up to ×16 (`MV_SCALE`, `mosh.rs:86`);
- `vis/codec` multiplies again when the history is smaller than the layer.

A silent clamp gives a vector that does not exist, which D14.2 itself forbids for a blurred edge. Answer: keep 8 bits
and layer pels for the displacement pin, and mark what was clamped:
- B = 255 for intra;
- B = 128 for an inter block whose vector was clamped;
- B = 0 for an exact one.

D14 names the range where clamping cannot happen: search × |scale| × vis/codec ≤ 127. The defaults (16 × 1 at the
same size) are well inside it. t4307m adds a block with scale 16 that reads B = 128.

A wider format (16-bit or float) would break the displacement pin's 8-bit reading and the stored frames' format. A
unit as a parameter is one more control for a case the mark already makes visible. I would not take either.

**(b) Where `preheld` belongs: both, as `ins` does.**
- `Lowered` is the pure lowering of the wiring, and it allocates the registers, so it computes `preheld:
  Vec<(slot, out, reg)>` beside `ins`.
- `ChainPlan` is what an executor reads (`ops`, `ins`, `regs`), so it carries the list out as it carries `ins`.
- An executor never looks into `Lowered`, so a field there alone would not reach the GPU path. A field in
  `ChainPlan` alone would put register allocation outside the lowering.

**E4 — no readback on the device path.** D14.3 reads the vectors back, a few KB a frame, only when wired, and the
executor then uploads a picture of them. That is a device-to-host wait inside the composite on every frame of a
play, followed by an upload of what the device already had. Instead, a small compute pass draws the block picture
from `DevClean.mv` straight into the preheld register's texture, using the same `carry_scale` and block map as the
`carry.wgsl` port. The CPU path draws bytes. The two forms then agree byte for byte (integers), the t4307m count
becomes "no pass when unwired", and nothing waits.

Not findings:
- The stream stage stands at the trunk's head by construction (it renders the layer's pre-FX frame), so `preheld` is
  filled before the first op. A reader of it is a cut through `ins`/`merges` already.
- `datamosh_sound` shares no vectors, so it is untouched.

## Summary for the tasks

- 3.2a: E1 (the RGB point is the last RGB pass), E2 (name the chroma point; an eighth output only if the loss is wanted).
- 3.2b:
  - E3 (`carry_scale` and the carrier's block map);
  - (a) the clamp marked with B = 128, plus the range where it cannot happen;
  - (b) `preheld` in `Lowered` and carried by `ChainPlan`;
  - E4 (a compute pass instead of a readback).

## Re-review: 240de1b6

Verdict: **merge-ok for the design. E1–E4, (a) and (b) are written in as reviewed.** One arithmetic point for t4307m:

- t4307m says "a block under `mv_scale` 16 is clamped and has B = 128". With the test's pan of (+4, −2) and the
  history at the layer's size, ×16 gives (64, −32). That is inside ±127, so the block reads B = 0. For the clamp case
  the test needs a vector whose scaled length passes 127: a pan of at least 8 pels at ×16 (8·16 = 128), or a history
  smaller than the layer that brings `vis/codec` in. State that scene in the test's line, or the test checks a clamp
  that does not happen.

## D14.4 as mapped (6ebccac0): the vectors take the held picture's road

Verdict: **agreed; build it in the two steps proposed** (A: the contract, the plan's `preheld`, the engine and kt-gpu,
proved on the byte path; B: Datamosh's compute pass and the memo).

- **The same road as the main picture**, `compute::Held` → `HeldLayer` → kt-gpu's buffer-to-texture pass, is right.
  It is better than a route of its own. The fallback readback exists only where the main picture is already read
  back (a compute host that does not share the preview's device), so E4's point holds: the vectors add no readback.
- **No compute host gives exact zeros (128, 128, 0).** That is true and not a placeholder: Datamosh then passes the
  source through and moves nothing, so the picture moved by zero.
- **The content key holds the bits read.** A wired layer and an unwired one therefore do not share cached frames.
  That costs a miss on wiring, and is correct.
- One line for the memo: the vectors' picture of a shown frame is kept beside the held picture, under its own key.
  Say that it counts in the same bound and the same memory ledger as the held picture, so wiring the vectors cannot
  grow a memo past its cap.
