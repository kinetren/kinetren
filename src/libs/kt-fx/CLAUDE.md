# kt-fx

> The crate's contracts and mandatory tests — `openspec/specs/{audio-fx,video-fx,video-plan}/spec.md`; the reasons for the decisions — `design.md` next to it.

Audio FX: slowed (rubato varispeed) + reverb (freeverb) + gain. Without FFmpeg/audio hardware.

Video (`video.rs` + `geom.rs` + `plan.rs`): no kernel lives here any more
(compute-kernels-render). The GPU is the one executor (kt-gpu and the plugins' WGSL); this crate
keeps the planner, the geometry program, the mask rasterizer, `fit_into` (a bilinear for a stream
stage's output and thumbnail bases), the frozen `test_pattern` and the common parametrics
(`pan_frame`/`cam_at`/`noise_seed`). If you edit the program or the planner, edit the
SHADER in kt-gpu in the same commit. Noise is a counter-based hash (R.29).

**The chain plan (R.45, `plan.rs`, items 311–314)**: `plan_chain` is
the SINGLE place of chain decisions (segmentation of windows, legacy/fused,
absorption of point-wise effects, K× barriers); the GPU (chain_ops)
EXECUTES the ready plan. The internal Greenscreen/Noise are absorbed into runs by
tap ops (item 312, applied to the value of the sub-tap; the grain is nailed to the grid of
its own step); the barriers Blur/Glow/Edges/VHS are executed at K× when
"compression above + zoom below" (item 314: K = ss_taps(min(zoom of the tail, compression)),
the ceiling MAX_INTER_DIM=4096 — a project constant). The barrier kernels accept
an internal `res_scale` (pixel geometry ×K; at K=1 — literally the former
code); geo runs are rendered into the K×-target by CONJUGATION (two edge
affines; the arithmetic of the steps remains 1×). If you edit plan.rs/geom.rs, edit
`geom_fused.wgsl` in THE SAME COMMIT (t181).

**Point-wise runs (fused-pointwise-runs)**: two or more consecutive stages for which
`plan::fuses_in_runs` holds (the plugin contract's `kt_plugin_api::fuses_in_runs`: point-wise, a
`tap_<id>`, no barrier kernel) at a barrier position are ONE `PlanOp::PointRun { i, j, res_scale }`;
audio, stream and identity-Geometry slots between them are transparent; an active geometry step, a
barrier, noise/greenscreen (their barrier kernel), a strength slot and every stop end it; a lone stage
stays `Barrier`. The run's K is its first stage's K as a barrier (phase C treats it as one). Stages
between two geometry steps stay absorbed in the series. `run_shapes(fx)` is the frame-free form the
player prewarms. t2191.

**Decode scale step (R.46, item 317)**: `plan_chain` accepts `in_scale` —
the frame arrived at S× the logical size (decoding is larger than Quality). Phase A
is built on the logic of `in/in_scale`, phase C seeds the compression accumulator with
the step (the squeeze-cap existed precisely for this), and the leading barriers — up to
the first geo run — are executed at S× FORCIBLY (the frame under them is physically large; the benefit formula does not vote there); the byte fast-path
remains only when `S==1 && all K==1`. How much step a chain needs is
computed by `chain_head_zoom` (the accumulator of phase B at position 0 = the net zoom
of the prefix up to the first stop) — kt-engine uses it, deciding the clip's
step. A lone `Mirror` goes to `Legacy` ONLY when `k_in == k_out`: a pixel permutation is correct at any uniform scale, but not on
a change of scale (t308b — before R.46 this was a latent debug crash).

**Merging of geometry series (R.44, `geom.rs`, items 307–309)**: consecutive
Pan/CamMotion/Mirror/EventGrid/Pan3d — ONE pass of the inverse mappings;
`geom.rs` is the single place of decisions (segmentation `geo_run_end`,
`build_geom_exec`, the supersampling taps `ss_taps`); the executor MUST ask it, and not decide
for itself. If you edit `geom.rs`, edit
`kt-gpu/src/shaders/geom_fused.wgsl` IN THE SAME COMMIT (t181, the geo cases).
The byte rules: a series of length 1 Pan/CamMotion/Mirror WITHOUT minification —
the old kernels byte for byte (t297); a lone EventGrid — in a merged pass,
but the tile-local phase reproduces the old kernel literally (the golden t26
stands without regeneration — at ×2 box-2 supersampling is arithmetically
equal to the old bilinear at the half phase). **Pan3d is a `Proj` of this program**
(the inverse f64 homography `pan3d_forward` in `fx-video-distort/src/pan3d.rs`, the semantics of the
world are frozen by the format, identity at the defaults — t298); the camera arrives
through `VideoFxCtx.cam3d`, without it Pan3d is a passthrough. Audio FX inside
a geo series are transparent; barriers (Blur/Glow/Edges/VHS/Noise/Greenscreen) and
the snapshot points of LayerMix break the series.

**One tile, copied (morpher-event-grid-cost)**: `GeomProgram::tile` is decided by `grid_tile` in
`geom.rs` and ONLY there; kt-gpu runs `tile_program()` + its `grid_tile.wgsl`. The gate is exactness
(the grid last in the series, k_out = 1, 1/2/4 taps per axis) — widening it (3 taps, a step after
the grid) moves bytes, and t944 catches it. A change to how the fused pass computes sub-sample
positions or the Fold must be checked against the tile in the same commit (t944: the GPU tile and
the GPU full pass).

## Effect thumbnails (R.54, item 428)

- **One entry for thumbnails** (the kind's icon, the variant cell, a library preset): `render_job` in
  kt-app's `fx_thumbs.rs`, "`fit_into` + the chain on `kt_gpu::offline_engine`",
  and not a line of one's own arithmetic. Introducing a second path into the UI is not allowed —
  the picture in the picker MUST coincide with what comes out after a click (invariant No. 7 in spirit: one code, the size is a parameter of execution).
- **`in_scale` of a thumbnail is always 1.** The decode scale step (R.46) says "the frame arrived LARGER than the logical size", while for a thumbnail it is the reverse; confusing these two things means asking the chain plan for a non-existent margin of detail.
- **"A preview of the kind, not of the strength".** Some parameters are set in PIXELS
  (`Pixelate.size` up to 128, `Halftone.size`, the radii of blurs,
  `Vhs.rgb_shift`), therefore one chain at 96×54 and at 1080p shows a
  different STRENGTH. It must be computed at a REFERENCE size (for us — the thumbnail's size,
  320×180) and the result shrunk by `fit_into`, rather than computed straight at the cell's size.
- **`test_pattern` is frozen by the golden t544** — it is the reference by which the icons of all kinds
  look at once, and not a decoration. Its properties are chosen for the classes of effects and are checked by t544b: asymmetry along both axes
  (`Mirror`), a green plate (`Greenscreen`), bands and a ramp (colour), a fine grid and hard edges (`Blur`/`Sharpen`/`Edges`/`Pixelate`/
  `Halftone`). There are two variants — an opaque one and one with TRANSPARENT margins: on an opaque frame `DropShadow` is identical by construction (the shadow falls from under the alpha), and the icon of shadow effects needs an alpha variant (t544d).
- **Identical templates.** For `Pan`/`Pan 3D`/`Color Grade`/`Corner Pin`/
  `Drop Shadow` the defaults are identity,
  therefore the icon of such a kind is the FIRST variant from the kt-app registry, and
  not the template. t544c holds both halves of the rule: the identity remained
  an identity, and the variant with zoom shows something.
- The grain of `noise`/`vhs` is nailed to `burst_index`: with a motionless cursor
  the cell MUST be one and the same picture, otherwise the strip flickers on
  every frame of the interface.

## SIMD (R.32): audio only

- The video kernels left for the GPU (compute-kernels-render); `simd.rs` picks the level of the audio
  kernels. `KT_SIMD=0` — forced scalar.
- **A SIMD kernel is within its kind's class of the scalar one, and each repeats its bytes on its machine**
  (invariant 11, determinism-relaxed). FMA and a new order of sums are allowed.
- Any new division/rounding trick is closed by an EXHAUSTIVE micro-test: `/255` is the magic
  `(x*0x8080_8081)>>39` (the common `(t+(t>>8))>>8` is wrong at 255³!).

## API
- `ClipProcessor` — a stateful processor of one clip: warp (rubato `SincFixedOut`) + freeverb + the static gain of the chain. It is read strictly sequentially (`read(local, out, pull)`). There are TWO discontinuities, and they must not be confused (item 166): after `reset()` (a real seek — the player performs it) — `hard_seek` with pre-roll `max(tail, 100 ms)`; a position break during CONTINUOUS output (the loop region wrapping around, a clip shifted with the mouse during playback) — `seam`: the source is repositioned, the reverb and sinc live on. The pre-roll on every lap of the loop warmed the processor and grew into underruns — now it is not there.
- `PullKind` in the signature of `pull` (item 167): `Warmup` — a call from the pre-roll (frames go to waste), `Output` — to the output. A Warmup miss is not an underrun; the counter of the caller is split by this attribute.
- `chain_fingerprint(fx)` — the fingerprint of the STRUCTURE of the chain (kinds of FX, not values): if it matches, the state is reused (kt-engine::FxStateStore), and the parameters arrive smoothly via `apply_params`.
- `chain_tail(fx)` / `chain_rate(fx)` — static properties of the chain without creating a state (the graph extends the clip window by the tail before building the processor).

## Automation domain — EVENT TIME (R.37)

> **The warp map has moved to kt-model (R.39)** — `libs/kt-model/src/warp.rs`.
> It must be called by `clip_slice` (the clip-slice rule), and kt-model cannot depend on kt-fx. Only a re-export remains here: `kt_fx::warp_material_ticks` and the other names work as before; the formula still has one home.
> Everything below about it is true — read it in `warp.rs`.

- **The curve of any parameter is a function of the OUTPUT progress `tau`**, not of the consumed material. The keyframe is still stored in MATERIAL ticks (trimming/Split/reverse work as in R.33), but the axis is linear: the speed does not compress it. The user's requirement verbatim: "t — the time interval cut by the current event, WITHOUT accounting for slowing-speeding up".
- Why: the domain by material made the axis of the `rate` curve depend ON the `rate` curve itself, made an early speed keyframe shift the firing moment of the late keyframes of OTHER parameters, and left the right part of the graph unreachable (one could only get as far as `duration·avg_rate`).
- Map: `S(tau) = ∫₀^tau rate` — piecewise QUADRATIC (trapezoid), `T(s) = S⁻¹` — the root of the quadratic equation in the citardauq form (`2·ds/(r0+√(r0²+2·b·ds))`): stable and does NOT require a branch for `b ≈ 0`. Neither `ln` nor `expm1` — the map became bit-portable between platforms.
- **`source_progress` NO LONGER participates in sampling parameters** — only where the CONSUMPTION of the source is concerned: `chain_source_window_ext` (prefetch), `source_offset` (seam/hard_seek), `chain_avg_rate`. In `produce` the target of a chunk is taken directly by `tau`, and the midpoint rule became EXACT: the integrand is linear, and the midpoint of the trapezoid is its exact mean.
- The `rate` PROFILE stays piecewise linear (the closed form rests on it), but the CURVE takes every shape since slowed-reverb-is-an-event: kt-model's `rate_profile_keys` samples it into straight points before it reaches this crate. A sampled profile is long — a per-chunk walk over it is a cost bug (kt-model CLAUDE.md, "Speed takes every shape").
- **The value of a `rate` keyframe is clamped at the input of the profile** (`from_curves`): `segments` clamps the ends BEFORE interpolation, and `eff_rate` — AFTER, and on a keyframe outside `RATE_CLAMP` they diverged. Such a keyframe cannot be set from the UI, but `migrate_legacy_slowed` copies the legacy number as is, and a divergence of the map from the DSP is a prefetch miss and silence (item 13/t17).
- **Signed speed (R.57, item 454): the MODULE goes into the resampler.** Rubato consumes a virtual stream at speed |rate| and does not know the direction; the sign lives in the ADDRESS (`chain_addr_knots` → runs of constant direction, inside a run the address moves ±1 per virtual frame). The positions of the runs accumulate as INTEGERS — otherwise at a joint there would be a skipped or doubled frame, that is, a click exactly at the turning point.
- **Hold is not "slow" but silence without consumption.** |rate| below `RATE_AUDIO_FLOOR` (0.01): the cursor stands still, the output is zero, the nodes keep working (the reverb rings out on zeros). The decision is made PER CHUNK by the same midpoint rule as the other automation targets; it cannot be made per frame — the resampler cursor would not survive it.
- **`has_warp` looks at the MODULE.** A constant −1 of stretch does not give one, so it stays on the FLAT path — and "minus one" turns out to be an EXACT mirror (t616 checks the bytes), not an approximation.
- **A rubato refusal in a change of ratio is COUNTED** (`Warp::rejected`). Previously it was swallowed by `let _ =`, and a curve wider than the window ±32 around the anchor silently stuck to the previous ratio. A curve going below 0.25 builds the resampler in extended mode: anchor ≤ 2×, the window computed by the span.
- `pull(src_frame, buf)` — the source is fed by the caller (kt-engine); the media crate itself does not read.

## Alpha rule (R.53, item 417) — read before editing ANY video step

Each step of the chain relates to alpha in exactly one of three ways, and this
must be named explicitly:

- **Produces** — the step may CREATE transparency where there was none:
  `Pan3d` (outside the quad), `Greenscreen` (by key). It declares
  `has_alpha_known = true, has_alpha = true`.
- **Destroys** — the step GUARANTEES an opaque output (fills the alpha).
  It declares `known = true, alpha = false`. Today this is `Edges`.
- **Preserves** — the alpha of the input passes through. It stays silent: the fold
  does not touch it. ALL geometry belongs here, including `EventGrid`.

The fold is "the last one to declare wins" AMONG Produces and Destroys.
This is exactly why Preserves MUST stay silent: `EventGrid` declared itself
Destroys (a tile is a resampled input, the alpha of the input lives in it;
only the field OUTSIDE the grid is filled with black), and by this it erased the Produces of a
neighbour higher up the chain — a title or the output of a greenscreen landed in the composite as an
opaque rectangle. `known = false` means "nobody has spoken" — the alpha of the SOURCE is taken.
Tests: t519 (the fold), t520 (pixels), t521 (the composite, independently of kt-fx).

## Invariants (regressions for the hiccups of the old engine, defects a–f)
- Input/output only f32 48kHz/2ch interleaved; FX do not see the sample rate of the source (a).
- The warp consumes the source strictly sequentially through the internal cursor of rubato — no skips, no duplicates, no "stitching of seams" (a, c, d).
- `apply_params` NEVER resets the buffers: wet — one-pole ~20 ms (`SmoothedParam`); the buffers are zeroed only in `reset()` (e). Exception: a change of reverb_delay > 0.5 ms — a structural change of the geometry of the lines.
- `tail()` is honest (t60 over the maximal comb line); the graph relies on it (f).
- Send, not Sync — one thread owns the state (b).

## Tests (kt-engine/tests/fx.rs)
- 4: FFT purity of the warp (440→220 Hz, spurs < −60 dB outside ±16 bins) + consumption of the source exactly rate·duration (without accumulated drift).
- 5: a step of mix → no click (the jump ≤ 1.5× the natural slope of the sine).
- 6: the tail rings out beyond the clip boundary and decays −60 dB within tail(); rebuilding the graph in the middle of sounding gives a BYTE-IDENTICAL output (the state survived the rebuild).

## Subtleties
- The skirt threshold in test 4: the Hann window smears a non-bin-centred tone to ~−59 dB over ±7 bins — hence the exclusion of ±16 bins; the artifacts of the old engine (±47 Hz = ±64 bins) are still caught.
- The sinc resampler has a group delay of ~3k source frames — accounted for in the tolerance of the consumption test.
- rubato ratio = 1/rate (rate 0.5 → the output is twice the input, the pitch drops — the desired slowed aesthetic).
- **The warp's sinc interpolator is ours for its shared table** (`audio/sinc.rs`): rubato's own interpolators build
  the 128×128 table at every construction, and a warp is built at every seek, fresh entry and lap entry
  (local-cost-queue). `WarpSinc` is rubato's `make_sincs` built once per (length, oversampling, cutoff), with an AVX
  `fmadd` product and a portable multiply-add; since determinism-relaxed the two agree within CLOSE (the frozen math
  and t1067's bit-equality went). rubato itself still does the ratio, the buffering and the linear blend of two sincs.

## New effect parameters (R.33 C5, item 228)

- **The default of a new parameter = the previous behaviour BYTE-FOR-BYTE.** All
  golden files (t26, GOLDEN_VIDEO, GOLDEN_AUDIO) rest exactly on it, and none of them
  was regenerated in C5. Practice: the kernel has an explicit `plain` branch (the defaults) — it repeats the previous code verbatim; everything else is computed separately.
- **Integers instead of round() in a number that crosses into WGSL.** `round()` in
  WGSL rounds halves to EVEN, in Rust — AWAY FROM ZERO. The jitter of VHS
  lines drifted by a pixel because of this. The parameter is quantized once (×1024) and
  from then on is computed in integers.
- **A kernel that edits the frame IN PLACE does not touch all channels.** VHS does not write
  green outside the scan line — on a line shift it stayed from the old
  pixel. A new parameter MUST be checked on
  ALL channels, not only on those the kernel wrote before.
- The constructors `FxInstance::blur/edges/noise/vhs/glow/greenscreen/gain`
  set the defaults of the added fields — literals in the tests and in the calling
  code go through them, so the next parameter does not touch fifty places.

## Node audio chain (R.47, items 324-326)

Audio lives in `src/audio/{mod,nodes,primitives,warp}.rs`; the public surface is re-exported from lib.rs (the paths `kt_fx::…` did not change).
The primitives themselves (`SmoothedParam`, `Biquad`, `DelayLine`, `EnvFollower`, `lfo_phase`,
the freeverb comb/allpass) live in `kt_plugin_api::dsp` since plugin-api-stage1 (D2a), and
`audio/primitives.rs` only re-exports them: the core nodes and the audio plugins share one text.
They are called ACROSS a crate boundary now, and the release profile has no LTO — a small function
on a per-frame path needs `#[inline]` there, or it stops being inlined.
`ClipProcessor` holds a `Vec<(slot, AudioNode)>` — processing goes IN
THE ORDER OF THE SLOTS (the owner's decision of R.47; the former fixed pipeline
"the volume always after the reverb" is removed). The warp is NOT a node (a monopoly on
consumption of the source, `chain_source_*`); LayerMix is a marker node, the snapshot
of the dry side is taken by `produce()` before the first node with a slot >= from.

Rules of a node (see the doc in nodes.rs): the state survives `seam`; the targets
of Smooth parameters are set in `set_targets` once per chunk (the gate "only when
auto is non-empty" preserves the bytes of old chains — `apply` sets the bases);
the phase of the LFO is a FUNCTION OF POSITION (`lfo_phase` = the integral of the frequency curve,
`param_integral` in kt-model), not a counter; an effect with memory MUST live in
BOTH formulas of the tail — `AudioNode::tail()` and the static `chain_tail`
(their agreement is guarded by t322f); on zero input in the tail the node rings out.

Checklist "add an audio effect" (plugin-api-stage1, stage 3 — every user audio kind is a plugin;
the core keeps only `layer_mix`; Slowed+Reverb moved in 3b.2 — a time effect declares
`Decl.time_warp` and the warp machinery finds it by that; the compressor moved in 3b.1; its sidechain key is
the slot's SOUND source since second-source-input (`Decl.sources`, the engine routes by it) — a new effect with a key
input declares a `SourceKind::Sound` source and gets the key signal in `process` with no host code): in its family crate under `src/plugins/fx-audio-*` — a `Manifest` (id = the file's
`kind`, `Media::AudioFx`, the passport in FILE order with a `RowDecl` per row: `F32`/`U32`/…, a
`Choice`/`Bool` store for an enum/bool field with `ParamSpec::choice_row`/`flag_row`,
`omit_default` where the file leaves the row out at its default; `Decl.tail`/`lookahead` formulas
when the state has memory or reads ahead — the ONE home of each, `chain_tail`/`chain_lookahead`
read them) + an `AudioKernel` that builds a `Box<dyn AudioState>` (`apply` the row-cast values,
`bind` copies what `process` reads from the slot's curves, `set_targets` per chunk only with
automation, `process` with the sidechain key, `lookahead`/`tail` agreeing with the manifest,
`reset`) + its id in `BUILTIN_IDS` (kt-plugins-builtin, in family order) + a constructor in kt-model
if callers build it (`FxInstance::plugin(id)`) + the kt-app registry entry + `param_label`/
catalogues ×5 (+ `unit_suffix` for new units); a choice or flag row draws the kind's own control
(the numeric grid skips it). Nothing in `AudioNode`, `chain_tail` or `chain_lookahead` names the
kind. The primitives are `kt_plugin_api::dsp` — a family has no kt-time or kt-model; a small
per-frame helper there needs `#[inline]` (no LTO). The t322 frame runs the newcomer automatically;
t973c holds every audio kind's sound against a table printed before it moved (a NEW kind gets its
row printed with `KT_PRINT_GOLDEN=1` once), t973 its file form — do not write a copy-paste for each
effect.


**What an effect costs** (audio-fx-cost): `audio::cost` is the one measurement — the node chain's
share of real time and its ratio to a reference kernel run alternately (`chain_cost`), the heavy
settings per kind (`heavy`), the output digests (`digest`, `switched_output`). `kt-cli fx-cost` prints
it on a release build (`--project P --clip ID` for a person's chain), t1980 bounds it, t1981 holds the
bytes. Judge a cost by the ratio, never by milliseconds on a busy machine.

**The clip's seat on the timeline** (sim-audio-pairs): `ClipProcessor::set_origin(start)` and
`ChainOpts.fps` reach every node as `AudioState::place` — at build and on every sync, without a
reset. The audio half of a simulated device reads its device at the timeline time the picture reads
(a tape's field, a stream's frame); `pos` alone is clip-local. t1467.

## Chain lookahead (R.48, items 337-339)

An effect with an analysis window (a limiter, pitch) reads the source FORWARD, while its output is delivered aligned:
`produce` keeps two positions of the chunk — the output `q` and the
input `p = q + La` (the source, the warp and the tail gate live in the INPUT
domain); the node of slot k gets `pos = q + ahead[k]`, and each
lookahead node "consumes" its window with its own ring. At `La = 0`
everything is arithmetically identical to the PDC version — GOLDEN_AUDIO stands on this.

Rules of a lookahead node:
- **it lives in BOTH formulas** — `AudioNode::lookahead()` and the static
  `chain_lookahead`; their agreement is guarded by t322g. The formula is kept in ONE
  home (`limiter_la_frames` is called by both sides);
- **lookahead is not a tail**: it enters the pre-roll of `hard_seek` and the window
  `chain_source_window_ext`, but NOT `chain_tail` (otherwise the event sounds
  after its own end);
- **La < MIN_PREROLL_FRAMES (4800)** — otherwise the seek pre-roll would not be enough,
  and the first frames after a seek would come from an empty ring;
- **a change of La is structural**: `FxStateStore` checks
  `lookahead_frames()` against the static formula and REBUILDS the processor
  (the same for `ChainOpts`: the pitch engine is a project setting);
- **the neutral must be byte-for-byte**: zero parameters — an early
  exit without touching the buffer, and `La = 0` (t337);
- **the grids are absolute**: the grain/hop are computed from the STREAM position, not from
  the call counter, otherwise the slicing of the buffers changes the sound (t338; the
  OLA accumulator MUST hold the processor chunk of 1024 PLUS the full synthesis window);
- **the rings are stream-keyed and survive every seam** (pitch-loop-silence, D1): the stream
  position is set from the clip position at a real seek and then only advances; a seam (a loop
  wrap, a clip moved during playback) keeps the ring, the accumulator and the grid, and the curves
  are read at the grain's CLIP position through the `(stream, clip − stream)` list. A node that
  restarts on a seam synthesizes its whole look-ahead from zeros — the pitch node did, and a loop
  had 96 ms of silence after every wrap and a short loop none at all (t906/t907);
- **at an armed loop wrap the INPUT wraps first** (D2): `set_loop_span` gives the processor the
  region in clip frames, `produce` folds the input and every node's content position into it
  (splitting the chunk at the fold points) and re-seats the source there; `read` then takes the
  output's jump to the region start as expected, not as a seam. Without it the last `la` frames
  of a lap read material PAST the region end — the limiter played them after the wrap (t909). The
  renderer sets the span for an event that covers the region end and folds a track stage's input
  window the same way (t911). With `la = 0` or no span nothing is split or folded.
- **a window that reads around its moment reads ACROSS THE EVENT'S EDGES** (pitch-event-edges D1,
  D2): such a kind declares `Decl.reads_across_edges` (pitch does, the limiter does NOT — it limits
  what the event outputs, and that is cut). `chain_context` (the one home; the processor's `ctx` and
  the window functions' `read_material` ask it) is true with such a node at a live look-ahead and a
  warp, if any, moving forward at the event's start. The nodes BEFORE it process the material too
  and their tail ends with the event (pitch-context-whole-chain: excluding them left the owner's
  morpher pitch after Slowed+Reverb at 3 % at every join). Then `hard_seek` reads the pre-roll before the
  in-point, the input gate stands at `gate_end + la`, and the CONTENT GATE right after the last such
  node (and on a dry side still waiting for its marker) cuts everything outside
  `[−head_ext, clip_len + tail_ext)`: "the material pitched, then cut". Cut first, the grains at the
  edges were half silence — fifteen short pitched events tore (t1105–t1107);
- **a split is one stream** (D3): `hand_on` rebases a processor that has just played its event to
  the end so the next piece of the same material continues it (the engine decides who, D3 in
  kt-engine); `fresh_entry` (D4) — a tail-less context chain entered at its first frame or after it
  ended is a seek, not a seam: its ring holds where it stopped. `lap_entry` (loop-pitch-tail-dip) — the
  same re-entry of a chain WITH a tail is a seek too: the engine keeps what still rings of the previous
  lap in that lap's own processor (`FxStateStore::start_lap`), never by a seam. `before_material`
  silences only a FOLDED input; an unfolded one before the material is the context pre-roll.
- **the echo before the pitch: cut or rings on** (pitch-tail-choice): the edge-reader's declared
  `Decl.echo_row` (pitch's `echo_before`) on and a ringing node before it make `ring`. Everything up to
  the out-point is the cut path byte for byte; where the INPUT reaches the out-point nodes `0..=ctx`
  are FORKED into a twin fed silence (`AudioState::fork`; a kind that cannot fork leaves the end cut),
  the gate merges main before `gate_end` and twin from it, and once the gate's content is past
  `gate_end` the twin REPLACES nodes `0..=ctx` (`ringing`: the input stops at the out-point, the gate
  does not cut on the right). Main and twin run ONE per-node code, `Pass::run` — never two copies. The
  engine's `set_ring_end` turns it off for a piece the next piece of a split continues. Restarting the
  nodes before the pitch at the in-point was tried and dropped: the vocoder fell to 0.29 at every start.

## Video effects of R.47 (items 332-335): classes and checklist

Three classes of video effect; the class determines ALL the placement of the code:
- **Geo** (`geom::is_geo`): a reversible map "output pixel → input point" — a step of the merged pass, concatenated. Linear ones — affine/Proj;
  non-linear (R.47) — `GeomPrim::Warp` (lens/twirl/ripple/kaleidoscope/
  cylinder): the input and the output of the primitive are the NORMALIZED centred
  space (the pre/post-affines are built by the builder; magnitudes ~1 — this
  holds the GPU's f32 precision); the precomputable part — f64 in the plan into the uniform
  once; neutral parameters — a SKIP of the step (identity bytes);
  PerPixel supersampling (the condition `Proj|Warp`). Since plugin-api-stage1 (D11.2) every
  warp is a GEOMETRY PLUGIN (`src/plugins/fx-video-distort`): its `GeoKernel::steps` gives the
  cooked numbers and the unit (`WarpNorm`), its `warp` is the f64 map the plan reads (`probe_program_lens`),
  and its `warp_<id>` WGSL function is what kt-gpu pastes into both
  loops — edited in THE SAME COMMIT as the f64 text (t993, t329). corner_pin (`GeoStep::Proj`),
  mirror (`GeoStep::Mirror`, the exact lone path through `GeoKernel::lone` → `plugin_lone`, t994)
  and event_grid (`GeoStep::Grid`, the host keeps `grid_tile`) are geometry plugins too, and so is
  pan3d (a `Proj` from the camera the engine resolves, `GeoCtx::camera`; its `pan3d_forward` lives in
  `fx-video-distort/src/pan3d.rs`); the core keeps the Geometry node and CamMotion.
- **Pointwise** (`geom::is_pointwise`): the colour of a pixel without neighbours.
  The formula is ONE WGSL tap function `tap_<id>`, placed in two spots — its own pass (the barrier
  position) and the tap arm of geom_fused; the t329 cycles catch a broken one. Vignette measures the coordinate of ITS OWN STAGE
  (rec[ti]/stage_w/h — a precedent from Noise).
- **Barriers** (the remainder; PLUGINS since plugin-api-barriers, `src/plugins/fx-video-{blur,stylize}`
  and greenscreen in `fx-video-color`): a `BarrierKernel` — the GPU pass graph and `Decl.alpha`. Noise and
  greenscreen are POINT-WISE plugins with a barrier kernel: their tap inside a series, the kernel at a
  series edge. They break the geo series; the K×-rule of item 313 applies to each on its own
  (Sharpen/DropShadow — mip ×K and 3 GPU passes; Pixelate — cell ×K,
  EXACT; Halftone — the pattern in LOGICAL coordinates l=p/K; RadialBlur —
  fractions of the frame + EXACTLY 16 taps as a constant; ChromaAb — fractions of the frame).
  DropShadow: an input without alpha — passthrough; the formula at
  alpha 255 degenerates into an identity (the early exit is an optimization).

Checklist "add a video effect" (plugin-api-stage1 and plugin-api-barriers: a picked effect is a
PLUGIN, the barriers included): in its family crate under `src/plugins/fx-video-*` —
a `Manifest` (id = the file's `kind`, `Media::VideoFx`, the passport in FILE order with a `RowDecl`
per row, `omit_default` where the file leaves the row out) with its `Decl.video_class`:
- **point-wise** — a `VideoKernel` (`cook`, or `cook_at` with `Decl.positioned`, and `gpu_params`)
  and its WGSL `tap_<id>` in `Gpu::Wgsl` (kt-gpu pastes it into the fused arms and builds its own
  pass; t974 holds the assembled text);
- **geometry** — a `GeoKernel` whose `steps` give the host's vocabulary (`Warp` with a
  `warp_<id>` WGSL in `Gpu::Warp`, `Proj`, `Mirror`, `Grid`; an exact lone path through `lone`),
  neutral values give no steps;
- **barrier** — a `BarrierKernel`: `cook` (clamps once per frame), `shaders`
  and `gpu` (the pass graph; the registry checks it on the defaults and the top at K 1 and 4,
  t1054), with `Gpu::Barrier` and `Decl.alpha`. The kernel scales its pixel geometry by
  the `res_scale` of `GpuCtx` and never decides K. A test plugin that names no host code runs on the
  executor (t1052);
then `UiDecl` (the display name, the category and keyword key paths, the picker `variants` and,
when the useful first click differs from the file's default, a `template`), its id in
`BUILTIN_IDS` (kt-plugins-builtin, in family order), its place in kt-app's `VIDEO_ORDER`, a
constructor in kt-model if callers build it, `param_label` + catalogues ×5 (+ subset-fonts for new
glyphs). A tolerance class in t329 (the completeness lock) and t973's
frozen form follow from `FxInstance::all()`; the semantic test — in geo_fuse (t330/t333).

## Shape masks (shape-masks)

- `mask.rs` is the ONE rasterizer: an ordered mask list + `MaskSpace` (reference px → raster px,
  `MaskSpace::placed` over a Geometry node's `Placement`) → an 8-bit `Coverage`. The coverage repeats its
  bytes on one machine and holds its stored reference within BILINEAR (t1269). A wide band is sampled on a coarser grid
  (the distance field is 1-Lipschitz) — keep the cost O(perimeter).
- **One mask px** is a project pixel of the reference frame's height on the raster (`px_of`) — not a
  raster or a native pixel: the interface and the engine use different reference sizes and must
  feather alike.
- The coverage is uploaded; `kt-gpu` applies it in integers (`mask.wgsl`, the coverage branch of
  `layer_mix.wgsl`). `MaskOp`/`mask_space`/`mask_stops` are the plan's door. The memo is keyed by the full Debug text, bounded to 16.

## Effect graphs in the plan (fx-graph-dag D3)

- **`lower(fx, fx_in)` is the one lowering**: a value read by anything but the previous LIVE slot's
  next main input is held right after it is made; a slot whose main input is not the current frame
  loads it; a register is free after its last reader; a slot that reaches no Output is skipped; a
  Merge with no Foreground passes its Background. A line (canonical: the empty list) lowers to
  `None`, and `plan_graph_in(.., None, ..)` is `plan_chain_in` op for op.
- **Every graph position is a stop** (`Lowered::cuts`): geometry series, point-wise runs and K×
  barriers fuse only between them, the K accumulators zero there, a merge runs at 1×. Phases A and D
  track a register's SIZE: a `Load` makes it current again. t3203.
- **Reading an output changes nothing in the picture** (fx-graph-outputs D12, D13.5; found-defects 941, 945). A slot
  whose read output changes the plan before its op (a window or run its tap fuses into, a K× stretch round a barrier)
  has its output made BESIDE the line: `outputs_beside` puts a side program in front of where the plans part, built
  from the cut plan's own ops. The window stays the unwired chain's, and
  `ChainPlan::regs` counts the extra register for the window's input; the executor sizes its registers by it, not by
  the lowering. With a decode step, or two such slots, the cut form stands. t4307i, t4307j, t4307k2.

## Sound graphs (fx-graph-dag D4)

- **`audio/graph.rs` is the one plan**: `GraphPlan::new` decides once per chain revision which value
  is SPILLED into a register (read again later) right before the working buffer is overwritten,
  which step LOADS its input, the alignment delay of each input of a Merge or a keyed node (the
  side with less look-ahead waits), and the Output path's look-ahead. The pass only follows it;
  `ClipProcessor` and `TrackProcessor` run the same plan. A line (empty `ChainGraph`) keeps the
  former pass byte for byte; t3212 holds the graph pass equal to it.
- **`sound_split` decides what a processor runs**: a read's time kind, the slots only it needs and
  dangling slots are `Missing("graph-skip")` placeholders in the main chain, so `chain_tail`,
  `chain_context`, the warp and the windows are those of what runs; `chain_lookahead_in` and
  `chain_fingerprint_in` take the graph (a rewire is structural). A new static formula over a
  chain either works on the main chain of a split or takes the graph.
- **A read's slot is `AudioNode::Input(k)`**: its samples come from `Feed::input(k, local, ..)` at
  the content position of a zero-latency value (the chain input's); the caller reads the read's
  own line processor there. A Merge is `AudioNode::Merge`; with no Foreground it passes its
  Background, so a line holding a Merge sounds as before. Tests t3213–t3215.
- **The program stage's kernel is `audio::program`** (loudness-norms): its detector is the METER's
  interpolator (`loudness::tp_table`), so the limiter holds what the report measures; a change of the
  table changes both and their tests (t2174, t4201). A frame is taken alone (the slicing changes
  nothing), a signal under the inner ceiling passes to the bit, no allocation after `new`. The R.48
  limiter effect is a SAMPLE-peak limiter: it holds no dBTP ceiling.
