# Design: fx-graph-outputs

> DESIGN ONLY (2026-11-29), base `d51c7e21`.

## Context

- fx-graph-dag: `SlotInputs { main, second, matte }` of `FxIn::{Prev, Source, Slot(n)}` (`src/libs/kt-model/src/fx_graph.rs`);
  branches are held frames (MAX_HELD); the lowered program reads `Input(k)` for reads of another time.
- An audio node is `AudioState::process(buf, pos, key)`: one buffer, in place (`src/libs/kt-plugin-api/src/lib.rs`).
- A barrier's GPU graph ends at one `Prev` (`barrier::check_graph`).

## D1. Outputs are declared, numbered, named

`OutputDecl { name_key, kind }`; output 0 is the node's line output and always exists. The registry refuses a sound kind
with a picture output, more than 8 outputs, and a matte output on a sound kind. `FxIn::Slot(n)` becomes `Slot(n, out)`
with `out` omitted at 0 in the file.

## D2. An output is computed only when something reads it

The planner walks back from Out: an extra output enters the plan only when a wire reads it; then the node's kernel is asked
for it in the SAME pass (a picture pass writes a second target, a sound kernel fills a second buffer). A node whose only
readers are its extra outputs still runs. Nothing changes for a graph with no extra wires (the same plan, the same bytes).

## D3. Sound: buffers per output, one state

`AudioState::process_split(buf, pos, key, outs: &mut [&mut [f32]])` with a default that copies `buf` into output 0 only;
a kernel with outputs implements it and keeps ONE state (invariants 2, 3: a band's filter memory is the node's). Merge Sum
with N inputs sums them; latency: every output of a node has the node's latency, so parallel paths stay aligned (PDC
across branches is fx-graph-dag's rule).

## D4. The class walk — effects that have parts

| Effect | Parts it computes | Outputs offered | Note |
|---|---|---|---|
| `band_split` (new) | 2–4 bands | each band | LR4 sums flat; linear phase sums exact with latency |
| `eq` | bands' shelf/peak contributions | none: an EQ's band is not a separable signal (its sum is not the input) | listed, refused with the reason |
| `filter` | the filtered and the rest | "pass" and "reject" (input − pass) | sums exactly by construction |
| `compressor`, `gate`, `limiter` | the gain reduction | "gain" (as a sound of the gain curve, 0..1) to drive another node by its Key | a key output, not a picture |
| `slowed_reverb`, `delay` | dry, wet | "dry", "wet" | the wet alone is the tail to process apart |
| `stereo_width` | mid, side | "mid", "side" | sum back by the inverse matrix |
| `greenscreen` | matte, despilled picture, spill amount | "matte" (Matte), "spill" (Matte) | the pro keyer's outputs follow the same rule; the spill is NOT premultiplied with the keyed alpha: it is the excess of the picture as it came in, opaque where the screen is keyed out too |
| a channel split (new `channels`) | R, G, B, A or Y, Cb, Cr | each as a grey picture | a channel join (`channels_merge`) puts them back |
| `vhs_tape` | luma, chroma after the tape | "luma", "chroma" | a simulation's internals as real signals |
| `camera_isp` | stage pictures (its View) | each stage as an output | the View stays the in-node preview |
| `datamosh` | the motion field | "vectors" (a picture of the field) | could feed a displacement (F-CMP-006's source pin) |
| `edges`, `glow` | the edge map, the bloom | "edges", "bloom" | to combine by a blend mode |
| `vignette`, masks | the mask itself | "mask" (Matte) | |
| geometry, warps | — | none: a warp has no parts | listed |
| transitions, generators | — | none here (generators' alpha is already the picture's) | out of scope |

## D5. The interface

A node shows its extra outputs as dots on its right edge under the main one, each with its name on hover; a wire from one is
coloured by its kind (picture, matte, sound). Pull an output to empty space: the picker opens, as from the main output.
The crossover's form has a band view with the frequencies dragged on the spectrum (the EQ graph's widget).
Built (4.1, 2026-12-08, `band_graph.rs`): a strip of the bands tinted on the EQ graph's log axis (`hz_to_u`), a line at
each crossover the bands count shows, at the frequencies the kernel PLAYS (`fx_audio_tone::band_freqs`, shared with
`set_freqs`: the stored rows may overlap or stand out of order); a line follows the pointer within its row's range and
stops 5 % short of its neighbour, and with no room it stays (found-defects 940, t4308f), so the bands keep their order; it writes where the number field writes (`eq_graph::write`, the base or the
selected key). A line is grabbed by the PRESS, not where egui calls it a drag (past its threshold): the first cut missed
its 6-point grab by that, and the EQ graph's points took the same fix (t4308e, live `node_graph_outputs` step
"crossover").

## D6. Format and OTIO

`Slot(n, out)` with `out != 0`, and the new kinds' ids, by content; a file without them is the same text.

## D13. `camera_isp`'s stages as outputs (DESIGN, for spec-engine; 3.2a)

What is there (plugins/fx-video-camera `lib.rs`): `gpu_values` builds `Plan::new` and emits one pass per stage:
- UNPROCESS (scene, linear, packed);
- OPTICS and PIXEL (the well, 16-bit, on the sensor grid);
- READOUT (ADC numbers);
- RAW_FRONT, RAW_NR, RAW_CORRECT (normalised raw);
- DEMOSAIC and LENS_CORRECT (RGB8);
- YUV, then CHROMA (Y'CbCr, decoded back).

The View row (`view`) does two things. It cuts the line after the viewed stage and appends the VIEW pass
(`s11_view.wgsl`), which turns that stage's format into an RGBA picture. For luma and chroma it also turns YUV on
upstream (`luma_view` forces `yuv` and drops CHROMA).

**The rule from D12 holds here too: reading an output never changes the line.** A stage output is therefore not
the View row:

1. **The outputs.** Seven declared outputs, under `MAX_OUTPUTS` = 8, each a stage a person names in the View list:
   - "scene" after UNPROCESS;
   - "sensor" after PIXEL (the well, before the ADC);
   - "readout" after READOUT;
   - "raw" after RAW_CORRECT (linear, white-balanced);
   - "demosaic" after DEMOSAIC;
   - "luma" and "chroma": Y'CbCr as the YUV pass writes it, BEFORE CHROMA's subsampling. A luma or chroma View
     turns CHROMA off, so this is the View list's "luma" and "chroma" point. The 4:2:0 loss, if a person wants it as
     a signal, is an eighth output after CHROMA, not one of these (spec-engine's E2 on d31005ea).

   The other View stages stay preview-only. Their pictures differ from a neighbour's only by a filter the person
   sees in the form.
2. **The mechanism is the existing one.** After the stage's pass, with the output's bit in `GpuCtx.outputs`, the
   graph adds `Node::Out { out, shader: VIEW, inputs: [Prev, Src, None], u }`. Its `u` is the View pass's for that
   stage: the format and the sensor-grid flag (`uniforms_fl`'s default arm). `Out` renders at the frame size and
   leaves `Prev` as it was, so the line is the unwired one byte for byte. With nothing wired the graph is today's,
   and the stored-frame cycles (t1052, t329) see no change. That is unlike D12: the kind is already a barrier.

   A bypassed stage's output is its input, as the View shows it.
3. **Luma and chroma without YUV in the line.** With the `yuv` row on, the outputs are `Out`s after YUV,
   reading the true Y'CbCr. With it off, the line must not get YUV, so the `Out` is a new view format
   `LUMA_OF_RGB` / `CHROMA_OF_RGB`. It is s11 applying the YUV pass's own matrix and offset (the `matrix` row) to the
   LAST RGB pass the line's run makes. That is P4, not LENS_CORRECT, whenever P4 runs for another reason: luma
   noise reduction, chroma amount, sharpen, false-colour suppression, purple fringing (`Plan::new`, spec-engine's E1).
   The two forms agree within one code value of Y' and of Cb Cr (two in the chroma picture, which scales Cb Cr by
   2(1 − Kb) ≈ 1.86 at mid-grey), where the line's RGB did not clip. YUV's rounding through RGB bytes is the
   difference, and a clipped pixel's Y'CbCr is no longer in the RGB the line carries (built, t4307l).
4. **The View row with an output wired.** The View row truncates the line after its stage, so an output of a
   later stage would have no pass to follow. Rule:
   - with any output wired, the passes run to the furthest of the viewed stage and the wired stages;
   - the viewed stage is kept by `Save(n)` at its place;
   - the VIEW pass at the end reads `Saved(n)` instead of `Prev`, so the line is still the View's picture.

   With nothing wired the truncation is today's.
5. **K and the sensor grid** (spec-engine's K1, K3 on 03b557db and 03af1554; found-defects 945). A read output's
   hold is a graph position, and the plan keeps graph positions at 1×. In the cut plan, a camera behind a K× chain
   therefore fell from K 2 to K 1 as soon as its luma was read: a different line, which is D12's defect again. The line
   now keeps K 2 and the output is made beside it (`plan::outputs_beside`, generalised from D12's windows to every slot
   whose read output changes the plan before its op), at the K the slot has where the output is held. The frame with
   the luma read is the unread frame byte for byte (t4307k2).
   - **The cost.** A camera with a stage read behind a K× chain runs twice a frame: at K 1 beside the line, at K 2 in
     it. Camera ISP is one of the heavy effects (`kt-cli showcase --heavy`). Reading an output where the plans do not
     part costs nothing more. The same second run stands wherever `outputs_beside` makes an output beside (a window, a run too); saying it on
     the output's dot needs the plan to tell the effect graph that fact: task 4.3, built as `plan::reads_beside` (the
     chain planned with a reader of the output appended, `ChainPlan::beside`), asked by the dot's hint on hover only.
   - The executor gives the extra outputs only to the op its hold follows, keyed by the op's place in the plan, not by
     the slot, because the slot stands twice.
   - The camera's graph asked at K > 1 with an output takes the frame-grid form: no pass on the sensor grid, the same
     bytes (t2310).
   - A View with no format of its own (demosaic, lens correction) with a later stage read is kept and shown through
     the RGB copy, its line byte for byte (t4307k).
6. **The paired sound** (`camera_isp_sound`, the mic) is untouched: the outputs are the picture's stages, and the
   device state they come from is the picture's own run.

Tests (3.2a):
- t4307k: each stage output equals the line with the View row on that stage, byte for byte (the same s11 pass over
  the same stage). The line with outputs wired equals the unwired line byte for byte, View on Output and View on an
  earlier stage alike.
- t4307l: luma and chroma with the `yuv` row off equal those with it on within one code value of Y' and Cb Cr. With
  the YUV pass's filters off this holds everywhere. With sharpen and the noise reduction on (P4 runs for them, E1) it
  holds where the line's RGB did not clip.

## D14. `datamosh`'s vectors as an output (DESIGN, for spec-engine; 3.2b)

What is there: Datamosh is a stream stage (`StreamKernel`, kt-plugin-api `stream.rs`). It runs on the CPU in the
plan's common code, once per frame, walks its history from the GOP anchor, and hands ONE picture: `render` (bytes)
or `render_held` (three planes on the device), the layer's pre-FX frame. The executors' plan treats the slot as
transparent (kt-fx `plan.rs`), and outputs are lowered only through `PlanOp::Barrier`.

The motion field exists: integer-pel vectors, one per `block` (16 or 8) on the coded grid (`Packet.mv`, on the
device `DevClean.mv`). The decoder applies them after the mosh's transform, swap, loss or the second source
(`mosh::inter_packet`, `walk.rs`). No picture of the field exists. Nothing in the stream contract can hand a second
frame.

1. **Which vectors.** The ones the broken decoder APPLIES at that frame, because the picture moves by those, not
   the encoder's clean ones. Intra blocks have no vector.
2. **The picture.** Each block is an area of the layer's size, block edges kept (nearest, never bilinear: a
   blurred edge is a vector that does not exist). The vector and its block are taken as the carrier takes them
   (`codec.rs` 515–545, spec-engine's E3): `carry_scale(v, vis, codec)` on the luma plane, and the block map
   x·codec/(vis·bs). So the output is what moved the picture; with the history at the preview's size it matches the
   export to one codec pel.
   - R = 128 + dx and G = 128 + dy, in the LAYER's pels, clamped to ±127. A = 255. (dx, dy) is the decoder's vector:
     where in the reference the block is taken FROM, the picture's motion's opposite (a pan right by 4 reads dx = −4;
     t4307m). A displacement node that fetches by it repeats what the decoder did.
   - B says what R and G are: 255 an intra block (no vector), 128 an inter block whose vector was clamped, 0 an exact
     vector. The codec's own vector edit holds the applied vectors to ±127 codec pels, so a clamp happens only where
     a codec pel is more than one layer pel: the history smaller than the layer (vis/codec > 1, a history at the
     preview's size). There 127 codec pels can reach past 127 layer pels, and B says so (t4307m).
   - A displacement node (F-CMP-006's source pin) reads R and G back exactly where B = 0: integers, no rounding.
   - The output's kind is Picture.
   - **Built (step B)**: the walk keeps the applied `mv` buffer of the frame asked where it lies (`Back::Vectors`,
     memo key `mosh::vectors_key`, its bytes in the memo's bound); an intra or a still frame records that. `render`
     does not know whether a wire reads them, so every walked frame keeps its few KB on the device, and the block
     picture is drawn only when read (`render_outputs`, one compute pass, kept on the device when held). A host that
     keeps no buffers would read them back every frame, wired or not: there they are not kept and the output is
     transparent. In the program the compute host is kt-gpu's, and it keeps buffers, so a person never meets that
     transparent output; such a host is a test's or a future one's (spec-engine's S2 on b2cfa296).
3. **The contract.** Add to `StreamKernel`:

   ```rust
   fn outputs(&self, p: &[f64], n: i64, memo: &StreamMemo, wanted: u8) -> Vec<(u8, StreamOut, Vec<u8>)>
   ```

   - The default is empty.
   - It is called after `render` for the same frame, with the output bits a wire reads. Nothing is computed for
     an unread output.
   - No readback (spec-engine's E4). On the device path a small compute pass draws the block picture from
     `DevClean.mv`, with the same `carry_scale`, straight into the preheld register. A readback would make every
     played frame wait on the device, then upload again what was already there. The CPU path (no compute host)
     writes the bytes.
4. **The plan.** The stream stage stands at the trunk's head, so its extra frames exist before the first op.
   - `preheld: Vec<(reg, out)>` lives in both places, as `ins` does (spec-engine's (b)). `Lowered` computes it, since
     the registers are given out there: `lower` treats `Slot(stream, out)` as a value held at the head. `ChainPlan`
     carries it out to the executor, which fills those registers from the stage's extra frames before the ops run.
   - **The route, as the code stands** (mapped 2026-12-09). Frames move between steps as TEXTURES; a read is a whole
     layer encoded first; the stream's picture already travels as a `compute::Held` buffer on the compute host
     (`HeldStreamOut` → `LayerInput::Held(HeldLayer)` → kt-gpu `held_src`/`convert_held`, a fullscreen pass over the
     buffers when the compute host shares the preview's device, `held_frame`'s readback when it does not). The
     vectors take the same road:
     - the kernel: `StreamKernel::render_held` hands, beside the three planes, `outputs: Vec<(u8, Held, w, h)>` for
       the bits it is asked (`render_outputs(.., wanted)` on the processor path, bytes);
     - kt-engine: `HeldLayer` and the frame path carry `extra: Vec<(u8, HeldPicture)>`, keyed into the layer's
       content key with the bits read;
     - kt-gpu: each extra is turned into a texture by one pass (a buffer of RGBA8 rows, the same arena as
       `convert_held`) and stands in its `preheld` register before the ops; not shared, `held_frame`'s fallback
       reads it back as it does the main picture (the same cost class, and the case where the main picture is read
       back anyway);
     - no compute host: Datamosh passes the source through and moves nothing, so its vectors picture is exact zero
       everywhere (128, 128, 0), which says so.
   - **The memo.** A frame served from the memo is not walked again, so the vectors picture of a shown frame is kept
     with it (its own memo key: the frame's, the bits read), as `walk.rs` keeps the shown picture held
     (`hold && k == n`). It counts in the same bound and the same memory account as the held picture, so a wire never
     grows the memo past its limit (spec-engine on 6ebccac0).
   - The line is the unwired one byte for byte: the main frame is untouched.
5. **Determinism and cost.** The vectors are integers from the walk that already makes the picture, so the same
   bytes run to run (invariant 11, exact). An unread output costs no readback and no picture.
6. **The paired sound** (`datamosh_sound`) recompiles the picture's schedule; it shares no vectors and is
   untouched.

Tests (3.2b):
- t4307m: a synthetic pan by (+4, −2) pels through Datamosh at default settings. Every inter block's vector reads
  the decoder's (−4, +2): (124, 130) with B = 0, and intra blocks have B = 255. A second scene has the history at
  half the layer and pans by (+8, 0) layer pels under `mv_scale` 16: 4 codec pels × 16 = −64 codec pels, ×2 =
  −128 layer pels, past 127, so its inter blocks are clamped to −127 and have B = 128. At the layer's own size the
  codec's edit already holds the vectors to ±127, and nothing is clamped. With the vectors unwired no compute pass
  runs and the line's bytes are the same.
- t4307n: wired into a Merge at mix 0, the frame is the unwired chain's byte for byte.

Settled with spec-engine (review db861a5b): (a) 8 bits with the clamp flagged in B; (b) `preheld` in `Lowered` and
`ChainPlan`, as `ins`.

## Rejected

- **A "multiband compressor" kind** — the owner's line is about the BUILD of effects: a crossover with outputs makes any
  effect multiband.
- **Duplicating a node to get a part** (After Effects' way) — two computations drift apart.

## D7. What the first stage decided (2026-12-01)

- **The address**: in the file `FxIn::Slot(n)` stays output 0 (every file keeps its text) and `FxIn::Out(n, k)`, written
  `{"out": [n, k]}`, is an extra output; in memory `Node::Slot(slot, out)` carries the output everywhere, so every
  site that reads a slot address had to decide: renumbering keeps the output (remove, insert, splice, derive, the
  strip's settle), liveness and ancestry take any output, a new line wire is output 0. Removing a slot re-routes the
  readers of its extra outputs to its main input, as those of its line output; moving it keeps them.
- **The checks**: the registry refuses a picture or matte output on a sound kind, a sound output on a picture kind,
  more than `MAX_OUTPUTS` (8); the model refuses a wire from an output the kind does not declare (`NoSuchOutput`).
  A file with such a wire is project format 16 by content (15 went to program-loudness-levels, merged first), the OTIO envelope v21.
- **Sound** (D3): a value of the plan is `(slot, output)`; a step whose extra outputs a later step (or the Output) reads
  gets a register per output and writes them in its own call (`AudioState::process_split`, default: `process` and
  silence), with the step's latency. A step read only through an extra output still runs.
- **`band_split`**: Linkwitz–Riley 4th order; a lower band passes the higher crossovers' all-pass, so the bands sum to
  `AP1·AP2·AP3` — flat in magnitude. The low band is the line output, so the node alone is a low-pass; the linear-phase
  choice is not in yet.
- **Not yet**: the picture planner's extra outputs (1.2, 3.1: a second target), Merge of N (two Sums merge three bands
  today), the dots in the graph (4.1).

## D8. The picture's outputs (2026-12-06)

- **The planner** (`kt_fx::plan::lower_with`): a value is `(slot, output)`; an extra output is never the current
  frame, so a wire from it always holds it, right after its slot (`GraphStep::Hold { out }` →
  `PlanOp::Hold { reg, at, out }`, among the holds before the next live slot). With no such wire every value is a
  line output and the program is today's op for op (t4305). Every graph position is already a stop, so the producing
  slot runs as its own barrier op.
- **The second target**: a barrier's graph gives an extra output by `Node::Out { out, shader, inputs, … }`, a pass at
  the frame size whose target is the output, `Prev` untouched. `GpuCtx.outputs` names the outputs a wire reads (bit
  `k − 1`): the graph emits `Out` for those only, and `check_graph` refuses an `Out` nobody reads and a read output
  the graph does not give. kt-gpu's `chain_ops` learns the bits from the `Hold { out }` ops after the slot's barrier
  op and attaches each register to that op (`FxOp::PluginBarrier.keep`); the executor puts the output's texture in
  the register as a `Hold` keeps the current frame. A picture kind's output on a kind with no barrier graph is
  refused at registration (t4304).
- **The greenscreen's matte**: output 1, `Matte`, the keyed picture's alpha in every channel (`matte_out.wgsl`), so a
  Merge's Matte reads it by luma or by alpha alike (t4307: by luma equals the key's own alpha).
- **Not yet**: the spill amount (a second key output), `channels`/`channels_merge` — a join of R, G and B needs three
  picture inputs, and a node has a main input, a second and a matte; the join waits for an input list (a node with N
  inputs, which Merge of N for the sound also wants).

## D9. A node's further inputs (2026-12-06)

- **The list**: `SlotInputs.more` — up to `MAX_MORE` (3) inputs past the second, packed from the first, written as a
  list `"more"` and absent when empty (every file without one keeps its text; a file with one is format 16 by
  content, the OTIO envelope v21). A fixed array, not a `Vec`: `SlotInputs` stays `Copy`, and five inputs (four bands
  and a dry, or R, G, B, A) are the most a node of the D4 walk needs. Every rule that maps wires goes through
  `SlotInputs::map`, so a renumbering, a removal, a splice, a derivation and the lead's insertion carry them as they
  carry the other sockets (`Socket::More(k)`).
- **Who takes them**: `FxInstance::more_inputs` — a sound Sum takes `MAX_MORE`; a crossfade and a picture blend have
  two sides and take none (`SocketOnPlain`). The channel join (3.1) is the next kind to declare them.
- **Sound**: a Sum adds Background, Foreground × gain, then each further input × gain in its order (invariant 11);
  every input is aligned to the latest path's look-ahead, as a second input is (t4306d: one Sum of four bands, a
  limiter on one, is the cascade of three Sums sample for sample).
- **Interface**: a Sum shows its wired further inputs and, once its Foreground is wired, one free socket ("Input
  N"); a wire let go on the node goes to the first free socket; one dragged off takes it off and the later ones move
  up. A crossover picked fresh is joined back by ONE Sum (t4308).
- **Found on the way** (the class walk of D5's join): the fresh pick joined EVERY sound kind with outputs back to its
  line — a filter's reject undid the filter, an echo's and a reverb's dry and wet doubled the sound, a compressor's
  gain curve was summed as sound. Only a kind whose line and outputs are parts of its input joins back
  (`Decl.joins_back`, the crossover); t4308b picks the others and finds no Sum.

## D10. The linear-phase crossover (2026-12-06)

- **A choice row `phase`** (`minimum` / `linear`), structural, omitted at its default: a file of a minimum-phase
  crossover keeps its text. The window draws it as the pitch's echo row (a combo, the trade in the status line hint);
  the node shows its caption.
- **The bands are complementary FIRs**: Kaiser-windowed sinc lowpasses (β 6.5, 4095 taps, DC gain exactly 1)
  `h1 < h2 < h3`; the bands are `h1`, `h2 − h1`, `h3 − h2` and `δ − h_last`, designed in f64. They sum to `δ` shifted by
  the half length by construction, so a Sum of them is the input up to rounding (t4306e: < 1e-4 at every tested
  frequency, three and four bands) and no band shifts another's phase. The low crossover's transition is about 50 Hz
  wide at 40 Hz — the price of a delay under the pre-roll; the sum stays exact whatever the slopes.
- **Convolution by FFT, overlap-add**: blocks of 2048 frames, an FFT of 8192, all buffers made at build (a chunk
  allocates nothing; invariant 6 is the callback's, this is the render thread's, but the same discipline). The delay
  is the half length plus one block, `LIN_LATENCY` = 4095 frames (85 ms), under `MIN_PREROLL_FRAMES` (100 ms) — the
  registry refuses a look-ahead that reaches it. The node reports it as its look-ahead (`Decl.lookahead`, the state's
  `lookahead()` the same number), so the host aligns the other paths as for the limiter (PDC, R.48).
- **A moving frequency** re-designs the kernels at the next chunk when a bit moved (as the minimum phase re-tunes);
  the blocks already convolved keep their kernels, so the sum stays exact through a change, the bands' edges step.
- **At rest it costs nothing**: the node runs only when the sound is rendered. Its cost in the debug build: the
  fourteen 0.85 s renders of t4306e take 0.11 s together.

## D11. A picture node's named inputs; the channel split and join (2026-12-06)

- **The contract**: `Decl.inputs` names the picture inputs a barrier kind takes past its main one (`main_input` names
  the main one); the first is the slot's second socket, the rest its further ones (`SlotInputs.more`, D9). The graph
  reads them as `barrier::Slot::In(k)`, and only those `GpuCtx.inputs` says are wired (`check_graph` refuses another).
  The registry refuses inputs on a kind with no picture barrier graph, and more than the model's `MAX_MORE` + 1.
- **The plan**: the lowering holds every value a named input reads and gives the slot its registers
  (`Lowered::ins`, by `Slot::In(k)`); `ChainPlan.ins` carries them to the executor, which binds each register's
  texture (fitted to the frame as a Merge's Foreground is) to the barrier's graph. No new plan op: the barrier op is
  the slot's, its inputs a side table by slot.
- **`channels`**: the line output is the picture as it came (no pass); red, green and blue are outputs as opaque grey
  pictures, the alpha a matte (its value in every channel). A pass per output a wire reads (D2). The registry's
  "an empty graph" refusal spares a splitter with nothing read (its line is its input) and checks it with its outputs
  read.
- **`channels_merge`**: red from the main input, green, blue and alpha from the named ones, each read from its red (a
  split's grey picture holds it there); an unwired colour is 0, an unwired alpha opaque; the alpha is a second pass
  when wired. A split joined back is the picture byte for byte (t4307b).
- **Order**: the further inputs are a packed list, so the join's alpha is offered only after its blue is wired — the
  editor grows a named kind's sockets as it grows a Sum's (t4308d). A join of red, green and alpha without blue is not
  expressible; a black blue (a generator) stands in.
- **The Y, Cb, Cr split and join** (2026-12-08): kinds of their own, `channels_ycc` and `channels_ycc_merge`, on the
  same passes with a mode bit, not a choice row of the split: an output's name is the kind's declaration, and a row
  would have left the dots saying Red over a luma. BT.709, full range, Cb and Cr centred on 128; the join's unwired Cb
  or Cr is 128 (no colour), so luma alone joins to the picture's grey. Two 8-bit conversions round: joined back
  within two code values (t4307d), not byte for byte as RGB.
- **The greenscreen's spill** (2026-12-08): output 2, a matte of the key colour's excess in the picture as it came
  into the key (`key_spill`, the same excess the despill takes from at full strength), read from the barrier's
  `Slot::Src`, so it is the spill before the despill and whatever the Spill slider says; 0 in the neutral branch
  (a key colour with no leading channel has nothing to despill). Not premultiplied with the keyed alpha (spec-features'
  A2): where the key takes the screen away the spill matte is still the screen's excess, so a grade limited by it
  reaches the keyed-out area too, which the key's own alpha then hides. t4307c, for a green key at the auto balance
  and a blue one at 0.3 (A1).
- **The registry-wide cycles** (found-defects 938): t1052 and t329 hold every barrier kind to the deleted CPU
  composite's stored frames in the registry's order; the split and join kinds (`kt_plugins_builtin::CHANNEL_ROUTING`)
  are routing and stand out of them, held by t4307b and t4307d.
- **3.2, first part (2026-12-08)**: `edges` gives its map as a matte (the line strength past the threshold,
  uncoloured, in every channel; its own pass in a matte mode over the barrier's input; t4307e: it is the strength the
  line output draws in white); `glow` gives its bloom as an opaque picture (the light it adds, truncated as the sum
  is; the upscaled mip kept by `Save(0)`; t4307f: the picture plus the bloom by an Add merge is the glow within one
  code value, and a glow of strength 0 with the wire read gives black).
- **3.2, second part (2026-12-08)**: `vhs_tape` gives the played-back signal's halves, the luma after the playback
  filter and the chroma after its stage, each through the frame pass in a mode (`u1.w`: 1 the luma with no colour,
  2 the chroma on a mid grey); the chroma is kept (`Save(5)`) only when a wire reads a half. t4307g: the luma output
  is grey and is the line output's BT.601 luma within two code values where the line did not clip; the chroma's luma
  stands near 128.
- **Not yet, with why**:
  - `camera_isp`'s stage pictures: the View row does not only pick a stage, it changes the pipeline (a luma or chroma
    view turns YUV on upstream, `Plan::new`), so a stage as an output is not a signal the line's own run holds. It
    needs, per wired stage, a `Save` where the line's run passes it and a view pass in the stage's own format, and
    for the views that change the pipeline a decision (offer only the stages the line's run passes through). A
    design question of the device, not 3.2's mechanics.
  - `datamosh`'s vectors: Datamosh is a stream stage (datamosh-codec-path D4): it runs on the CPU in the plan's common
    code and hands both executors its bytes as the layer's pre-FX frame; outputs exist on barrier graphs and taps
    only. A vectors output needs the stream stage to hand a second frame (the motion field it already computes), a
    change of the stream contract.
  - the vignette's mask: BUILT in D12's form B (the slot stays a fused tap and runs its barrier only while a wire reads
    the mask; t4307h).

## D12. An output's barrier inside the stored-frame cycles (found-defects 938's class)

The vignette is a positioned tap: it has no barrier graph, and outputs live on barrier graphs. Giving it a barrier
for its mask puts a NEW barrier kind into t1052's loop ("every registered barrier under a strength") and changes what
t329 runs for it, and both hold every kind to the deleted CPU composite's frames, stored in the registry's order: a
new barrier takes the next kind's frame (938). The same holds for any tap kind that gains an output.

**Decision (the orchestrator, 2026-12-08, on spec-engine's N1): B**, built:
- `Decl::barrier_for_outputs` (kt-plugin-api), refused by the registry on a kind that is not a tap with a barrier and
  outputs. Such a kind still fuses in point-wise runs (`fuses_in_runs`) and geometry windows: its line is its tap's.
- The host runs its barrier graph only while a wire reads an output (kt-gpu's barrier arm); a slot whose extra output
  a wire reads is a cut of the lowered graph (`Lowered::cuts`), so no run or window takes it in and loses the output.
- The stored-frame cycles leave such kinds (t1052's loop; t329 sees the tap, as always).
- Its own test holds the barrier's line to the tap's byte for byte and checks the output (t4307h for the vignette's
  mask: `255·(1 − strength·smoothstep)` within one code value).
- **The choice is in the key** (spec-engine's check on 947ddc1c): tap or barrier follows only whether a wire reads an
  output, that is the slot's wiring, and a clip's wiring joins its layer key (`kt-engine` `video.rs`, "the wiring joins
  the key only when present"): a wire added or removed is another key, so a composite kept in the tap's form is never
  handed out for the barrier's, nor back.
- **Reading an output changes nothing in the picture** (the orchestrator, 2026-12-09, on found-defects 941; fix (b),
  task 3.3). Outside a geometry window the barrier's line is the tap's byte for byte (t4307h). Inside one, the
  first form cut the window round the wired slot, so the picture was resampled twice. Inside the frame that stayed
  within `FrameTol::BILINEAR`. A shrunk picture's own edge in the frame moved: at 64×36, geometry 0.8 → wired
  vignette → geometry 1.15, |Δ| up to 109 along the 1–2 px alpha edge, 5.8 % of the pixels above 2.
  Now the plan makes the output BESIDE the window (`plan::outputs_beside`; since D13.5 any slot whose read output
  changes the plan before its op, a K× stretch included):
  - The window and the point-wise run stay the unwired chain's.
  - A side program in front of the window makes the output. It holds the window's input in one more register
    (`ChainPlan::regs`), then runs the cut plan's own ops from the window's start through the slot's barrier.
  - The outputs are held, and the input is loaded back.
  - So the output is the cut form's byte for byte, counted in the coordinates the slot counts in (spec-engine's note
    on 2fe7a384). The picture is the unwired chain's byte for byte, both zooms cropping and the edge scene alike
    (t4307i, red on the cut form). The mask stands where the vignette darkens: with no geometry after it, the bare
    picture times the mask is the vignetted one (t4307i).
  - The plan decides; kt-gpu runs the ops (invariant 7, t4307j: the program behind a geometry node and behind a
    point-wise run).
  - Taken only where exact: one such slot in the chain, every op at 1×, a register to spare under `MAX_HELD`, and the
    cut plan's ops up to the window the same as the whole plan's. Elsewhere the cut form stands. That is a chain at
    a decode step or K× supersampling, or two such slots, and there the edge case of 941 remains.
  - `Lowered::cuts` keeps its line for the cut form: without it a point-wise run in front takes the slot in, and
    the plan holds an output nothing makes.
  - Class walk: every other picture output belongs to a barrier kind (greenscreen, edges, glow, the tape, the
    channel splits), which never fuses into a window, so reading it cuts nothing. The sound outputs leave the line's
    bytes as they were (`process_split`, t4306).
- **The rule for every future output on a tap kind**: this form, never a barrier that runs always.

The options weighed:
- **A. Store its frames.** Not possible as the cycles stand: the frames are the deleted CPU composite's, there is
  nothing to re-store them from; a GPU frame stored as the reference is a reference of the code under test.
- **B. The barrier runs only for its outputs** (recommended). A `Decl` flag (`barrier_for_outputs`) says the kind's
  line is its tap's and its barrier exists for the outputs; the planner runs the barrier only when a wire reads an
  output, and the stored-frame cycles leave such kinds, as `CHANNEL_ROUTING` leaves the routing ones (938). Its own
  test holds the barrier's line output to the tap's byte for byte (the same `tap_vignette` text in both) and the
  mask to `1 − strength·ww` at known points. Nothing stored moves; one flag, one test per kind.
- **C. Outputs on taps.** A tap writes a second target in the fused pass. The fused pass's register budget and its
  K× supersampling (an output at K× must be resolved like the line) make it a change of the geometry series, not
  of outputs.
