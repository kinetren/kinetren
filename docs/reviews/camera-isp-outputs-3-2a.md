# Review: fx-graph-outputs 3.2a, camera_isp's stage outputs (03b557db, from orch d36c9a5c)

Read only, against `plugins/fx-video-camera/src/{lib.rs,s11_view.wgsl}`, `kt-engine/tests/fx_graph_render.rs`
(t4307k, t4307l) and D13 as revised (240de1b6). No build or run.

Verdict: **merge after K1, which blocks. K2 is small.**

## Against D13 and the owner's device rule

- **The outputs are the device's signal points**, named as places on it:
  - scene light;
  - the sensor well (photo-electrons);
  - the readout (ADC numbers);
  - raw after white balance;
  - demosaiced RGB;
  - luma;
  - chroma.

  This holds the rule that a simulated device is a device: a wire reads a signal at a place on it, not a filter's
  intermediate. The five new strings are in all five catalogs, and the font subset was regenerated.
- **Every one of outputs 1–5 stands after a pass the line always runs.** UNPROCESS, PIXEL, READOUT, RAW_CORRECT and
  DEMOSAIC are unconditional in `line_passes`, so a wired output always finds its pass.
- **E1 and E2 are built as agreed.** Luma and chroma come after the YUV pass where the line writes YUV, otherwise
  after the last RGB pass (`stage_out`: the last pass ≤ YUV). They are taken before CHROMA's subsampling. In s11,
  formats 7 and 8 apply the YUV pass's own matrix, and chroma is quantised as s09 writes it, then decoded at
  mid-grey as the chroma View shows it.
- **t4307l's tolerance is explained.** Where P4 clips the RGB, the Y'CbCr of the clipped pixel is gone. Chroma is
  within 2 in the picture: one Cb/Cr step times 2(1−Kb) ≈ 1.86. D13.3 now says so. My "within one code value" held
  only without clipping, and the correction is right.
- **D13.4 is built.** With a View that cuts the line before a wired stage, the passes run on to the farthest wired
  stage. The viewed stage is kept in `Save(1)` (`Save(0)` stays the curve table), and the final VIEW reads
  `Saved(1)`.
- **t4307k** checks:
  - each of outputs 1–5 equals the View on that stage;
  - reading any of the seven does not change the line;
  - with the View on the scene and demosaic wired, the line stays the scene's view and the output is demosaic's view.

## Findings

**K1 (blocks) — the sensor grid is never exercised, and one path is suspect there.** `sensor = c.k > 1 &&
cpu::specialized()`. Every test runs at 64×36 with K = 1, so `SENSOR_IN`/`SENSOR_OUT`, the `on_sensor` change and
`kept_sensor` are all false in every assertion. The new flag logic has no test that can fail.

The suspect case is a View of a stage with no view format of its own (`u32::MAX`: View 8 demosaic, 9 lens
correction) together with a later output wired. Before the change, that stage was the line's last pass and wrote
the frame grid itself, since the last pass is never `on_sensor`. With `keep` it is no longer last:
- it now writes the sensor grid (`on_sensor` true);
- it goes into `Save(1)`;
- it reaches the frame grid only through s11's format 6, which reads `at(p.x / k, p.y / k)`, a nearest copy.

At K = 1 the two are the same bytes. At K > 1 the copy is a nearest upscale of the sensor grid, while the pass
writing the frame grid directly may filter. Then the line changes as soon as luma is wired, which D12's rule
forbids. Output 5 (demosaic through format 6) against View 8 is the same comparison.

Fix: run t4307k once more at K = 2, at a size and settings where `c.k > 1` and `cpu::specialized()` hold, and add
the case "View 8 or 9 plus luma wired equals View 8 or 9 alone". If it is red, the kept stage on the MAX path must
write the frame grid as before. The simplest way is not to set `on_sensor` on the kept pass when the View has no
view format, and to give the outputs after it `SENSOR_IN` according to what was actually written.

**K2 — the MAX View case should be in t4307k at K = 1 too.** The test covers View on the scene with demosaic wired,
but not View on demosaic or lens correction with luma or chroma wired, which goes through the `fmt::RGB` copy of
format 6. It costs one more assertion and pins the format 6 copy.

## Not findings

- `order()` falls back to position 0 for a pass not in the line. With outputs 1–5 always present and luma and chroma
  always finding a pass ≤ YUV, the fallback is never taken.
- The paired sound is untouched, and right to be.
- t933 is red from Cyrillic in orch that comes from elsewhere. Not this branch.

## Re-review: 03af1554

- **K2 is closed.** t4307k has "View 8 or 9 with luma wired equals the same View unwired" at K = 1.
- **The guard is right.** `sensor = … && g.outputs == 0` keeps every `Out` and the kept View stage on the frame grid
  at any K, with the same bytes by t2310. t4307k2's second half checks the nodes: no sensor-grid pass, and `Out(6)`
  present.
- **K1 is answered by a fact that brings back D12's question.** The plan keeps a read output's hold at 1×, so the same
  K× chain puts the camera at K 2 with nothing wired and at K 1 with luma read. t4307k2 proves that. But then wiring
  luma changes the camera's `res_scale` from 2 to 1. The camera's line is no longer the same work, and in general not
  the same picture, because the K× supersampling is gone. D12's rule says reading an output never changes the line,
  and 3.3 met it for the geometry window by making the output beside the uncut window (`outputs_beside`). D13.5 says
  nothing about the line here.

  **K3 (blocks until stated).** Either:
  - (a) keep the line: the camera stays at K 2 and its `Out` is brought to 1× as the line is, in the 3.3 manner; or
  - (b) state it in D13.5 as D12 states its window case, and measure it: a test with the K× chain (the `at_k` scene
    of t4307k2) comparing the line with luma read against unread. Byte for byte if equal; if not, within the class
    D13.5 names (`FrameTol`), with the measured number.

  (a) is the consistent answer. (b) is acceptable if the difference is measured and small. What cannot stand is a
  wire that silently changes the camera's picture.

## Re-review: de3ee950 (K3 by way (a))

Verdict: **merge-ok.** K3 is closed. One point for the design, the cost, is not blocking.

- **`outputs_beside` is generalised to the class, not to the camera.** Any slot whose read output changes the plan
  before its op is covered: a window, a point-wise run or a K× stretch. The side program runs from the first op where
  the cut and the whole plan part (`same_op`, the N1 rule) through the slot's barrier. If they do not part before
  the barrier, the cut plan is the line and stays. The 1× restriction is gone, which was the cause. A decode step
  stays on the cut form, as before. found-defects 945 records the K× axis next to 941's window axis: the same rule
  broken in two axes, now one fix.
- **The executor gives the outputs by the op's place in the plan, not by its slot.** The slot now stands twice: the
  side program's copy makes the output, the line's copy makes the picture. Only the op a hold follows gets
  `outputs`. Without this the line's barrier would also have been run as a reader.
- **t4307k2:**
  - the plan has the camera at K 1 beside and K 2 in the line;
  - the frame with luma read equals the unread one byte for byte, on the GPU;
  - no sensor-grid pass with outputs.

**Cost, for D13.5 (not blocking):** with a stage read behind a K× chain, the camera runs twice per frame: at K 1
beside the line and at K 2 in it. Camera ISP is one of the idle-load guard's heavy effects (the `showcase --heavy`
project). So D13.5 should say that a wired camera output costs about one more camera run at the slot's K, and the
node editor's hint for the dot can say the same. The rule that the program at rest costs nothing is not touched:
the cost is per composed frame, not at rest.
- 88f8acb0: the cost is in D13.5 and the dot's hint is task 4.3. One word for 4.3: the second run happens wherever
  `outputs_beside` makes a side program, a geometry window or a point-wise run included, not only behind a K× chain.
  So the effect graph should ask the plan "is this slot's output made beside the line" rather than read the slot's
  K. One fact answers every axis of 941 and 945.
