# fx-graph-outputs D12, form B (947ddc1c), and the branch's tip

spec-engine, 2026-12-09. Read against `fx-graph-outputs-4` at `947ddc1c` (fx-graph): `Decl::barrier_for_outputs`,
`fuses_in_runs`, the registry's refusal, kt-gpu's `chain_ops` condition, `Lowered::cuts`, the vignette's barrier and
`vignette_out.wgsl`, t1052's filter and t4307h. c399edd9 and 451a0349 were merge-ok earlier. I read the code only;
nothing was built or run.

## Verdict

**Merge-ok.** F1 (the line inside a geometry window) is to settle before the change is archived, with a test. It
answers fx-graph's first two questions.

**What is right.**
- The flag keeps the kind a fusing tap (`fuses_in_runs`).
- kt-gpu runs the barrier only while `wanted[idx] ≠ 0`, so with nothing wired the slot is the tap it always was in every
  project.
- The registry refuses the flag on anything that is not a point-wise tap with a barrier and outputs.
- t1052 leaves such kinds out, as it leaves `CHANNEL_ROUTING`, and t329 sees the tap. Nothing stored moves (938's class,
  closed by form B).
- The barrier calls `tap_vignette` with the same uniforms and the same `clamp(round)` as the tap's generated pass, from
  one WGSL text pasted into both. So on a plain chain the line is the tap's byte for byte.
- t4307h checks that, and the mask against `255·(1 − st·smoothstep)` at every pixel within one code, with a scene guard.

## The three questions

**1. Does the new cut point change plans where a greenscreen's output is read inside a geometry window?**
- For a greenscreen, no. It is a barrier, so it already stands as its own op; the new condition (an extra output held
  after the slot) adds a cut where there already was one.
- The cut is new only for `barrier_for_outputs` kinds, and there it is meant: a run or a window that took the slot in
  would make its line and no output.
- **F1. But for such a kind it changes the LINE when the kind sat inside a geometry window or a fused run.**
  - The vignette is a positioned tap, so it fuses into a geometry series (`geometry → vignette → geometry` is one
    resample today).
  - Wiring its mask cuts the series there: two resamples instead of one, and the run on either side is no longer fused.
  - So the line with the mask read is not the unwired line in that plan. It differs by a resample's rounding at least,
    and more under a K× window.
  - D12's claim, "the line is the tap's byte for byte", holds only for a slot outside a window. Reading an output should
    not change the picture.
- **Two ways out, for D12:**
  - **(a) Name it and bound it.** A test of `geometry → vignette (mask read) → geometry` against the same chain unwired,
    within `FrameTol::BILINEAR`. D12 then says the line is byte for byte outside a window, and within the class inside
    one.
  - **(b) Do not cut.** The mask is a function of position and parameters, not of the picture. It can come from a pass
    of its own beside the run (inputs `Slot::None`), while the line stays fused.
    - The catch: a positioned tap inside a window is evaluated in the window's own coordinates, so the mask pass would
      have to map the frame's pixel through the same geometry the window applies.
    - That is the geometry series' business, a bigger change.
  - (a) now, and (b) only if the owner asks for a byte-exact line there.

**2. Is the stage size `(g.w, g.h)` right against what the host puts in the tap pass's `b.zw`?**
- At 1×, outside a window, yes: both are the frame the pass runs at, which is why 64 × 36 matches byte for byte.
- Inside a K× window, the tap ran at the window's K× stage, and the barrier, cut out of it (F1), runs at the frame's
  size. So `b.zw` and `(g.w, g.h)` differ there by K. That is the same root as F1, and (a)'s test covers it.

**3. Is the same flag path needed elsewhere (the CPU reference, the export)?**
- No CPU reference exists. The CPU composite was deleted, and the GPU is the one executor (invariant 7).
- The export runs the same `frame_plan` through the same executor, so it takes the same path.
- The wiring that raises `wanted` is in the model (`SlotInputs`), so a wire added or removed moves the plan's key: a kept
  composite of the tap form is never served for the barrier form. That is the check I asked for. It holds through the
  model; a test of it (the present key differs with the mask wired) would make it explicit.

## Small

- **The UI side.** The Chinese font subset grew for the new catalog word, and the manifest moved with it. Right: the
  subset follows the catalogs.
