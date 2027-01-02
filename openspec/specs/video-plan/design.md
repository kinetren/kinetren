# Video composition — why it is this way

## Read first: passages later changes superseded (spec-health audit, 2026-11-20)

The sections below keep the reasons as they were written. These passages describe a state the code
no longer has; the spec's requirements and the code are what hold now.

- **The CPU executor is gone** (compute-kernels-render, owner 2026-11-04): "one frame plan, two
  executors", "CPU is the reference and the full fallback", an export's `TooLarge` re-run on the CPU,
  costs counted through `FxScratch`, `compose_from_cache*`, the SIMD files `video_simd.rs` (engine and
  kt-fx), the deferred AVX2 of the fused geometry pass, `kt-cli preview --cpu`, D4–D5 "the CPU path
  composes ahead" (`compose_ahead.rs`, `compose_export_with`, `may_hold`) and "the export refuses a
  software rasterizer in favour of CPU workers": none exists. The GPU is the one executor; `TooLarge`
  gives no picture; an export with no device refuses; an export composes on software adapters too.
- **Post-FX memoisation** (`postfx_key_hash`, a post-FX kind in the burst cache) is gone: the
  executor's readback and present memos keyed by `plan_key` hold composites.
- **"No compute on the GPU"** (samplers and a mask rasterizer rejected for lack of compute) holds for
  GL only: on Vulkan a compute host runs the stream stages.
- **gpu-arbiter / gpu-throughput**: "half a frame period", "at most three lower flights",
  `loop_fill::width`, `AHEAD_PIECES`/`RING_LOWER_PIECES` are superseded by render-ahead D5: the bound is
  one frame period, pieces are half of it, with no piece count.
- **render-cache-disk D2** ("lossless files") is superseded by render-cache-codec: hardware H.264
  segments.

## What hurt and for whom

Each video effect was a separate rasterization into a buffer of output size, with 8-bit quantization between steps; the source was also shrunk in Quality by the decoder. On the owner's chain "2×2 grid → 3D pan → 2×2 grid → 3D pan → zoom back", after the second grid only a quarter of the detail remained, and the zoom showed mush made of enlarged pixels. The complaint, word for word, came down to "there is essentially no compositing"; the owner's proposal was tessellation and UV mapping "from scale"; the intuition is right per pixel, not per vertex. The second thing that hurt: 3D was computed only on the GPU — the CPU reference had holes, and export without a GPU refused. The third: three callers (preview, prefetch, export) each glued Quality onto the request themselves and matched only because they read one variable; on export with large frames this already produced "a black render with rare surviving frames" when a chunk did not survive until composition.

## Decisions and why

- **One frame plan, two executors.** `VideoRenderer::frame_plan` builds the layers, weights, levels, frame mapping and the allowed curves; the CPU and the GPU only execute. Everything that can be computed before the executor (curves, blending of pairs, instance overrides, transition parameters) is computed before it — then backend parity holds automatically, and the shaders know nothing about the model.
- **GPU by default, CPU is the reference and the full fallback** (the owner's decision: "always gl/vk by default, and only if not — notice and CPU"). GPU determinism is "float + tolerances" against the CPU; byte-for-byte is required only on one device. Pan3d was moved to an inverse homography in f64 in the shared geometry pass, so that the reference becomes complete and the "needs GPU" refusal disappears.
- **Export does not mix backends.** Cross-backend bit-exactness is unreachable, so switching the backend in the middle of a file is a visible seam. A GPU error in export is an export error; `TooLarge` — only this plan on the CPU (it computes the same plan).
- **Concatenation of geometry series always, with no switch** (the owner's decision: "there is no question of 'when to enable'"). A series of length 1 without minification is byte-for-byte equal to the old pass, so there is nothing to choose; the old behavior was an implementation artifact, not a style; the second path would be permanent support.
- **Chain decisions live in one kt-fx planner.** Before it, the CPU and the GPU segmented the chain with two copies of one traversal. Now a segmentation mismatch is impossible by construction; the executors receive the ops Run/Barrier/Snapshot/Mix.
- **Barriers at K× and the decode scale step are decided by "how much detail is actually squeezed".** K = quantum of min(zoom of the tail, compression above); the scale step S is per CLIP (the maximum net zoom over the whole duration — the owner's decision: one cache key per clip, exact coverage bars, whole decoder spans; the cost is that a clip zooming only at the end is decoded large in full). The fractional margin of the native size is rounded UP ("any file margin works"). The ceiling `MAX_INTER_DIM = 4096` is a project constant: a device limit would make export depend on the machine.
- **Decode quality is part of the request.** The scale step makes the size a function of the clip, and the scheme "everyone glues Quality on themselves" would immediately diverge: prefetch would warm one thing, the composite would read another. Therefore the request carries `(media, pts, Quality)`, and the coverage bars, export chunks and prefetch all ask the same thing.
- **Memoization of post-FX — video only, preview only.** The video post-FX frame is a function without history, while the audio chain is a streaming automaton (its output cannot be cached). In export each t is composed once, and full-size post-FX frames were only evicting the pre-frames of neighboring tracks — hence the lost layers.
- **The camera — one rule per program**, moved out of a private function for the sake of a second consumer (the picker's thumbnails): a rewritten rule would silently diverge.
- **"Procedural" (no frame grid) and "shapeless" (no proportions) are two facts** (still-image-frame-rule, ktprompts 26.10.18 item 9). R.62 equated them — every procedural source of that day (generator, title, placeholder) drew its frame at the requested quality. R.67 then gave a single picture `fps: None` for its timing, the picture became "procedural", and the renderer silently dropped its view: every frame rule of a still turned into stretch, a square photo was squashed into 16:9. Three readers held their own copy of the decision — the renderer's lead (`else if procedural { None }`), the on-screen frame (`Player::source_view`) and `kt-cli probe` — and the last two kept the view, so the window drew a fit frame the render did not use. Now `SourceFacts::observe` decides both facts in one place (shapeless = no fps and not a still), and all three read `view_of`/`lead_view`.
- **"As is" counts the pixels of the composite's raster, not of the canvas being rendered** (same change, found by its live scenario). The preview renders at a fraction of the project, so "1:1 in canvas pixels" drew the picture twice as large at ½ as the file gets it. `LeadCtx.raster` carries the logical size (the project, or a reel's own raster); when the canvas is the raster the factor is not applied, and the goldens keep their bytes.
- **A strength slot at exactly 0 does not run its layer** (morpher-event-grid-cost, D3). The morpher's
  fades put the strength at 0 at the block's edges, and the layer was computed in full and mixed away.
  The executors skip the slice from the snapshot to its strength slot and still run the mix, on
  (dry, dry): `dissolve_into` at k = 0 takes nothing from the wet side, so the bytes are the full
  path's. Only where the wet frame could not have another size (the CPU: the dry frame already at
  the output raster; the GPU: the slice did not change the size) and the slice is whole (no other
  stop inside). Not a strip of the chain: dropping the slots would let neighbouring geometry runs fuse
  across the removed stop and move bytes. t945 (CPU), t945b (GPU).
- **The compose cost is counted by the executor that ran it** (`kt_fx::video::FrameCost`, D1): the CPU
  through `FxScratch`, the GPU from its op list (`VideoGpuExec::last_cost`), the player adds the
  backend and the wall-clock compose time (the preview path — invariant 11 forbids it only offline).
  Sub-samples are a pure function of the program (`GeomProgram::sample_cost`), so a test can hold the
  cost, and both backends report the same number. Before it, "the fps drops" could not be split
  between the grid, the strength slot, the readback and a CPU fallback.

## Rejected and why

- **Tessellation / vertex UV mapping** — all five geometric effects are analytically invertible (affines, tile-modulo, planar homography), and the inverse per-pixel mapping covers the same more simply and more precisely; compute and tessellation are unavailable under the downlevel limits of egui-wgpu on GL (GL only: llvmpipe on Vulkan runs compute, F-EXT-004).
- **A merge switch (UI or env flag)** — rejected by the owner: if the merged result is mathematically equal to the step-by-step result minus the losses, there is nothing to choose.
- **Build the geometry program straight into K·out** — breaks the integer geometry of the grid (10 px / 4 columns at K = 2 give a different cell layout). Instead, conjugation: the program is in 1× semantics, the scales are contributed by two affines at the edges, and at K = 1 both are exactly identical.
- **Hysteresis for "flapping K" and for the scale step** on the frame where the threshold is crossed — forbidden by determinism; the size of the jump is bounded by the tolerance of the kernels' invariance to K.
- **Fixed-function blending for the composite** — the integer alpha_over formula with the factor (1−sa)·da cannot be expressed in it; ping-pong of two accumulators in the shader.
- **Samplers and compute on the GPU** — the sub-texel filtering grid drifts across drivers, and compute is unavailable on GL downlevel; bilinear done by hand with 4 texelLoad calls.
- **A separate SSE tier of SIMD** — the f64 kernels need 4 lanes, and a bit-exact second implementation would have to be kept forever; the levels are only Scalar/Avx2.
- **Ad-hoc epsilon in GPU tests** — without a tolerance class every test would invent its own threshold, and "borderline" cases would be tweaked instead of investigated.
- **Post-FX cache of kt-cache on the GPU** — per-layer readback would eat up the whole gain; the GPU has its own memoization of the whole plan keyed by the key.
- **Scale step per frame, not per clip** — would break the decoder spans and give two cache keys for one clip; the coverage bars would start lying.

## Non-obvious details

- A series of length 1 of Pan/CamMotion/Mirror without minification goes through the OLD kernels (`GeomExec::Legacy`, `src/libs/kt-fx/src/geom.rs`); a single EventGrid goes through the fused pass, but the tile-local phase reproduces the old arithmetic verbatim; therefore the goldens of t26 stand without regeneration. A single Mirror goes to Legacy ONLY when the edge scales are equal (`k_in == k_out`): the pixel permutation is correct at a uniform scale, but not at a change of scale between K×-segments — this was a latent debug crash (`src/libs/kt-fx/src/plan.rs`).
- Supersampling by the Jacobian at exactly ×2 minification arithmetically coincided with the old bilinear filter in the half-texel phase — the sanctioned regeneration of goldens was not needed. For affine programs the taps are computed once in f64 and carried as a uniform; Proj series measure the Jacobian per pixel with the SAME formula `ss_taps` (`src/libs/kt-fx/src/geom.rs`), otherwise the backends at the threshold would choose different tap grids, and no FrameTol would cover that.
- The fused geometry pass must be edited in PAIRS: `src/libs/kt-fx/src/geom.rs`/`plan.rs` ↔ `src/libs/kt-gpu/src/shaders/geom_fused.wgsl` (both copies of the primitive loop). The coefficients are multiplied in f64 on the CPU and passed as f32 rounded once; `FxOp::slot_units()` (`src/libs/kt-gpu/src/engine.rs`) must predict the consumption of the arena exactly, as `passes()` does.
- The leading barrier (before the first geometry run) at scale step S is executed at S× FORCIBLY — the frame under it is physically large, and the benefit formula does not vote there; the byte fast-path remains only when `S == 1 && all K == 1` (`src/libs/kt-fx/src/plan.rs::plan_chain`). The layer strength slice receives `in_scale` only if its input matches the decode frame in size; after the first resample and on the stops — 1× (`src/libs/kt-engine/src/video.rs`).
- `chain_ops` returns the maximum of the INTERMEDIATE sizes, and `resolve_chain` checks it against the device limit → a clean `TooLarge` (`src/libs/kt-gpu/src/engine.rs`); otherwise `create_texture` of the K×-buffer would poison the device with validation.
- The scale step of a clip is computed from the natives of OPEN sources (they are not in the sidecar): `VideoRenderer::new` does not know the natives (the step ≡ 1 — all earlier tests stay alive); the player and export call `new_with_natives`/`new_with_facts` (`src/libs/kt-engine/src/video.rs`). `replace_media` bumps the project version, and the prefetch thread rebuilt its renderer, while the player's renderer lived until the model edit — therefore a change in the composition of sources rebuilds the player's renderer too (`src/libs/kt-engine/src/player.rs`).
- The logical base `head_zoom` is the size of the PROJECT, not Quality: the zoom barely depends on Quality, but the step must match between preview and export. The sampler is a grid of 33 points + both ends + all curve keys + the camera boundaries (`src/libs/kt-engine/src/video.rs::clip_decode_scale`, `src/libs/kt-fx/src/plan.rs::chain_head_zoom`).
- The REEL's scale step and the INSTANCE chain's input are two different numbers: an empty chain, the layer strength, the leading stop and the barriers without a resample of the step do not consume it, and nobody would return an S×-frame to Quality for them. If they diverge — `NestSrc::fit_to` (`src/libs/kt-engine/src/video_plan.rs`), CPU `kt_fx::video::fit_into`, GPU `FxOp::Resample`; the reel's step is in `postfx_key_hash` and `plan_key`.
- A layer of a foreign size → `complete = false`; for a reel there is additionally a `debug_assert`: its size is our arithmetic, not a message from the decoder. Before this the composite skipped the layer and declared the frame complete, and export wrote it as good (`src/libs/kt-engine/src/video.rs::compose_from_cache*`, mirror in `src/libs/kt-gpu/src/engine.rs`).
- The key of post-FX memoization (`src/libs/kt-engine/src/video.rs::postfx_key_hash`) includes the resolved camera: it is animated and selected per frame, and the static `fx_hash` does not see it. The GPU is protected from this by `put_cam3d` in `plan_key` (`src/libs/kt-gpu/src/engine.rs`). The input step is also in the key: one clip at one Quality from input 1× and 2× gives different bytes.
- `fx_chain_hash` hashes both `fx` and `auto`, so a change of speed/curves invalidates the post-FX memo by itself; the idx memo is the timeline tick (`src/libs/kt-engine/src/video.rs`).
- `LayerBlend` stays in the layer as METADATA (neighbor + weight): the key of the kt-gpu plan cache needs it — the same two frames with a different weight give a different picture. `max_concurrent_layers` counts a blending layer as TWO frames; otherwise the export chunk would evict the neighbor before composition, and the export bytes would depend on the timing of the cache (`src/libs/kt-engine/src/video.rs`).
- `u` (the progress of the event) and `burst_index` (the noise seed) follow the OUTPUT time even under warp: otherwise the Ken Burns motion would be squeezed into the first third of a slowed clip, and the grain would freeze on repeated frames (`src/libs/kt-engine/src/video.rs::layer_src`).
- Reverse + stretch is "warp, then mirror": a mirror before the warp would drive the speed curve backwards and desynchronize A/V. The mirror axis is the span of the material, not the "silence beyond" boundary with the resampler's margin (`src/libs/kt-model/src/warp.rs`, `src/libs/kt-engine/src/video.rs::clip_material_pos`).
- The floor on the frame grid is set only by the FILE sheet: for a procedural source the frame is a function of the tick, and a reel has no floor at all (`clip_inner_tick == clip_material_pos`); otherwise a slowed title went in steps of two frames (`src/libs/kt-engine/src/video.rs`).
- The end of a transition on a cut clip is found by `kt_model::same_clip` + a check of the boundary, not by `c.id == id` — otherwise it went to piece №0 and silently disappeared (`src/libs/kt-engine/src/video.rs`, `VideoRenderer::new`).
- "The one that started LATER is on top" — the composition key is `(Reverse(lane), start)` (`src/libs/kt-engine/src/video.rs`); the timeline lane draws in the same order.
- All GPU textures are `Rgba8Uint`: `textureLoad` returns raw bytes without unorm losses, so the integer kernels equal the CPU byte-for-byte. wgpu is STRICTLY pinned to the same major version as eframe (the workspace pin in `src/Cargo.toml`): the preview shares an `Arc<wgpu::Device>` with egui-wgpu.
- The crossfade does not go into the transition kernels — it remains the integer `dissolve_into` (GOLDEN_VIDEO rests on it); the ext of volumetric transitions is computed by one `trans_ext` (`src/libs/kt-engine/src/transitions.rs`), f64→f32 on the CPU, and is not part of the keys — the function is already hashed.
- In the SIMD kernels, FMA, reassociation, rcp/rsqrt, f32 instead of f64, and `_mm256_round_pd(NEAREST)` (half-to-even versus half-away) are forbidden; `/255` is the magic `(x*0x8080_8081)>>39`, the usual `(t+(t>>8))>>8` is wrong at 255³ (`src/libs/kt-engine/src/video_simd.rs`, `src/libs/kt-fx/src/video_simd.rs`).
- A test trap: a fresh `BurstCache` renumbers the content anew, and kt-gpu's `UploadCache` is keyed ONLY by a serial number — two caches for one engine give identical keys for different frames; in a test there is one cache for all moments (`src/libs/kt-gpu/src/engine.rs`).
- Tests t315 and t296/t302 are red-proof: they are copied into a worktree at the commit before the round, and it is confirmed that they are red there; sharpness cannot be measured on `SyntheticSource` (the native is fictitious), a `CheckerSource` is needed (`src/libs/kt-media/src/synthetic.rs`).

## Deferred

- **Frame-rate conform of the source** (F-SPD-005): the rule "floor / nearest / blend" at the project level with an exception at the event level, in the same pair as the frame conform rule; the default "floor" is today's `clip_frame_keys`, the goldens do not move. Deferred from R.62: a different pipeline stage (the map tick→frame, not geometry).
- **Color management** (F-CLR-008): space and range tags in the source facts, the project's working space, conform as a CPU + WGSL pair, output tags. Deferred from R.62: a round the size of transitions; the first piece — tags and the range 16–235 with the default "as is", byte-for-byte.

- AVX2 of the fused geometry pass — by measurement and the 1.3× rule (today it is scalar f64: the owner's chain is 388 ms/frame at 1080p on the CPU fallback).
- Two clips of one file with different steps alternate spans of different qualities and recreate the sws context on every switch — accepted by the owner, amortized by the span length.
- `FrameTol::WARP` is not introduced: hard warps are held by `GEOM`; a failure of warp-hard — an investigation and the introduction of WARP ×2 from a measurement, not a tweak of GEOM.
- **R.62 B, tracks:** a CLIP-level blend mode — the event already has a level and transitions, and mixing two axes in one round would mean deciding for the owner. Track envelopes — see `audio-render/design.md`, the key is on another time axis. Skipping the decode of a muted track: mute excludes it from `build_plan`, but NOT from `wanted_frames` — the request and the read must match (invariant 4), otherwise unmuting gives a black frame until warm-up.

## Shape masks in the plan (shape-masks, 2026-11-01)

The owner asked for classic masks (kkt-26.11.01 S1). A mask enters the plan as an internal chain
point, the way the leading Geometry node and the morpher's strength already do: the picture's masks
as an ALPHA point right after the leading node (crop → mask → placement: the node reserved that
place in R.62, and a mask there follows the event's move, zoom and rotation), a slot's masks as a MIX
point (the morpher's wet/dry with a coverage instead of a scalar), a track's after its chain. The
coverage is rasterized where it is applied — a slot before the node runs on the source raster, after
it on the canvas, and only a rasterization at the point of use covers the same CONTENT in both.

Rejected: one canvas mask applied at the composite (the slot before the node would be masked in the
wrong space); a GPU rasterizer (no compute, no storage buffers, three textures — and a second
rasterizer held to a threshold tolerance). The GPU applies the CPU's coverage bytes in an integer
pass, so a mask adds no divergence of its own (t1274). A masked slot at index 0 is a leading stop
and forbids the decode step, as a morpher stop does. A slot after the node follows only the LEADING
node: a later Geometry node or a lens is not followed (said in the spec).

## The preview keeps up (preview-throughput, 2026-11-04)

The measurements are `kt-cli preview <project> <from> <to> [--size WxH] [--cpu]`: the real `Player`
(workers, prefetch, audio render) against an output device made of the wall clock, and a 60 Hz
display loop doing what `draw_preview` does, with the same ratchet (`preview_key_step`) and the
same "shown" and "skipped" counts as the performance panel. Release build, the showcase project,
34–46 s, footage in /dev/shm (on the disk the runs differ by 215 incomplete composites), the binaries
alternating so load falls on each alike.

**This machine has no real graphics card.** Every "GPU" number is llvmpipe on 32 cores. A real card
changes the size of the wait, not its cause; the decisions below follow from where the time is
spent and who waits, not from these numbers.

### D1. The worker decodes a moment once

The export's D7 and D9 stayed in the export. In the preview, one file at two decode sizes went out
as two spans; the second stood behind the cursor, and a read behind the cursor rebuilds the decoder.
The worker now builds one span across sizes and calls `read_video_span_qualities`, which also brings
the second decoder for a file read at two places, on the same worker thread (invariant 5: no new
owner).

A chunk is counted in moments: cut between two sizes of a moment, the decoder would be asked for
the same picture twice. The span's budget counts each key at its own size; the former count used
the first key's size, so a thumbnail-sized first key could carry a span larger than the cache. Keys
past the budget now stay queued: they were removed and dropped, and only the prefetch's next pass
brought them back, which a one-off request never gets (t1522 reached 2 of 13 keys on the old code).

### D2. The GPU preview's picture stays on the device

Every shown frame was composed on the device, waited for, copied to the CPU, premultiplied pixel by
pixel into a new allocation, and uploaded to the device again, all on the UI thread. `present` runs
the same resolve and the same passes as `execute_into` (invariant 7: one plan, one set of kernels),
then one display pass into an `Rgba8Unorm` texture that egui draws. `display.wgsl` reproduces
`Color32::from_rgba_unmultiplied` exactly: `round(value · alpha / 255)` in gamma space, so the
picture does not change (t1525, red without the premultiplication). An incomplete frame is not drawn
(t1526), which keeps "hold the last full frame". The ambient glow is the same pass at 32×18 with
the CPU loop's picks (t1527).

Readback stays where someone needs the bytes: export, tests, no engine, a refused plan.

`read_display` and `read_glow` exist for the tests. `kt-cli preview` calls `finish_present` once per
UI frame because a headless run has no swapchain to hold it back; the time is reported apart as
"device at the frame's end".

### D3. The first frame of a cut is asked early

After D1 and D2 all the remaining incomplete frames of 34–46 s stood at one cut (41.12–41.96):
52 composites waiting for a 4K file's first frame. The window is limited by bytes, about 0.7 s at
this size, and that decoder needed about 0.85 s to reach the frame, so the cut was late however fast
the rest was. A first frame costs one frame of cache and buys the whole lead-in. Past the bytes, up
to the same 2 s, `video_prefetch_wants` adds the layers that start a read (`jumps_to`), at most
`CUT_LEAD_KEYS`. The frames after them come in the window's turn (t1528).

A speed changes the stride of a read, so "the same read" is the same media and size within four
frames; a faster stride looks like a jump, and the key limit is what bounds it.

### D4. The CPU path composes ahead of the display

One thread cannot compose a frame in less than the frame's own cost: p95 381 ms at 1080p, on the UI
thread, 8–9 V-fps. `compose_ahead.rs` runs workers (half the cores, at most 16, bounded by the memory
of their scratches) over a shared renderer with `compose_export_with`, the export's own call: a
frame is a function of (cache, t, quality), so which worker made it does not show in its bytes
(t1530). The UI takes a finished frame by a swap.

- Workers read the cache and nothing else, and a frame whose layers are not all there is left for
  later, so they never decode and never compose incomplete (invariant 5).
- The key is (project version, content version, quality): a frame of another state of the project
  cannot reach the screen (t1532).
- They sleep on a condvar while the transport stands (invariant 12, t1531), and start on the first
  frame played on the CPU path, so a GPU session has no such threads.
- A stream stage keeps the synchronous path, as in the export (t1533).

Three things decided whether this worked, each found by measuring:

1. **A miss holds the picture, within a limit.** The first version composed a missed frame on the UI
   thread as well: a 500 ms stall that also threw the display past frames on their way, 30 % of them
   wasted. While the workers serve, a miss returns incomplete and the UI asks again next frame, the
   path a decode miss already takes. The hold is a promise, and the first version of it was not
   bounded: the workers serve forward play alone, so in reverse, at rate 0 or on a clock that stands
   nobody would bring the frame and the picture froze with the transport running. t947 caught it
   only as noise (2 failures of 4 runs of the suite). `may_hold` now answers yes for a frame in a
   worker's hands, or for three frames on one tick at a forward rate; past that the caller composes
   (t1536, red on an endless hold).
2. **Workers start past what cannot arrive in time.** A composite begun for a frame nearer than the
   composite's own smoothed cost ends after the display has left.
3. **The decode window starts at the workers' frontier.** Measured from the display, its 0.64 s left
   0.24 s past a 0.4 s composite, and the workers stood waiting for frames at 16 fps (`lead_ticks`,
   `shifted_head`).

### D5. The display orders no decode while the workers serve

With the window moved, 26–57 s came out with 38,026 frames of audio underrun where the old path had
none, all at 50–53 s: a 4K file with chromatic aberration and glow, its audio on the same worker.
Moving audio out from behind long spans did not cure it (34,698 and 5,573 after that change). The
evidence was the decoder: 3,165 pictures and 27 reopens against the GPU path's 2,230 and 17 on the
same range. On a miss the UI still submitted a Playback request for the frame on screen, which now
stands BEHIND the window, so the decoder seeked back through a 4K GOP for a frame about to be
skipped, on the worker that also reads that file's audio. The hold now comes before the requests:
0 underruns in three runs, 2,540 pictures, 20 reopens (t1534).

The first t1534 stayed green with the bug put back: the frame on screen was still in the cache, so
no request went out. It was rewritten without timing: the clock stands, and the frame asked lies past
the look-ahead, so only a Playback request can decode it.

Separately, a video span no longer holds audio of its own priority: the burst is read between
chunks and the span goes on, without moving the video cursor (t1529). This was not the cure for the
underruns above; it stands on its own, as a span of 64 keys could otherwise hold a burst for seconds.

### The hit rate counted a memo as a frame

A lookup of an empty post-FX memo counted as a video miss, though no frame was missing: on the CPU
path the rate read 41 % before this change and 57 % with the workers, with every decoded frame
there, and the panel's warning fires below 80 %. Only a frame now counts as a miss; a memo hit
still counts as a hit, which t-postfx and the mask tests read (t1535).

### The software adapter stays on the GPU path

The export refuses a software rasterizer in favour of CPU workers. The preview does not follow it:
in the real program at 1080p llvmpipe gives 19–20 V-fps and the CPU workers 18, both with no underrun.
The numbers do not justify a second rule, and `gpufx` keeps running the path real cards use.

### What a real window costs on a software rasterizer

Measured in the real release program under Xvfb, 1080p, llvmpipe: `queue.submit` takes about 30 ms
on both Vulkan and GL, against 0.5 ms headless. The first explanation, that the queue backs up behind
the previous frame, was tested and is WRONG: a headless run that never waits for the device stays
at 0.56 ms. What blocks is inside the software driver with a window attached; `perf` is not
available here, so the cause is not known and is not claimed. On this adapter the frame's cost is the
rasterizer's own work, whoever waits for it. A real card was not measured: none is available.

### Measured, before and after

Release builds, the showcase project (1080p, 25 fps, 104 s, 101 events), footage in /dev/shm, the
binaries alternating. **This machine has no real graphics card: every "GPU" row is llvmpipe on 32
cores, and no number here says what a real card does.** The machine carried other sessions' load
(5–20) throughout.

`kt-cli preview`, one frame's stages on the UI thread, ms per composite (34–46 s, 1080p):

| stage | before | D1 | D1–D3 |
|---|---|---|---|
| plan | 0.03 | 0.03 | 0.06 |
| upload | 2.0 | 3.5 | 3.5 |
| encode + submit | 0.2 | 0.25 | 0.3 |
| wait for the device | 11.5–13.2 | 18–23 | 0 |
| copy out | 3.5–4.1 | 4.5–5.0 | 0 |
| UI stall, p95 per UI frame | 43–57 | 40–55 | 7–11 |

At 640×360 the same frame was: plan 0.03, upload 1.4, encode 0.3, wait 5.5, copy 0.3 (the before
column, with 72 incomplete composites). "Before" composes fewer complete frames, so its per-composite
stages look cheaper; that is starvation, not speed. The device's work did not go away with D2: a
headless run waits for it at the end of the frame (15–19 ms), and in a window the swapchain does.

`kt-cli preview`, the whole edit, 0–104 s:

| path | V-fps | V-skipped | incomplete | underrun, frames | pictures | reopens | UI stall p95, ms |
|---|---|---|---|---|---|---|---|
| GPU 1080p, before | 11.3 | 374 | 2003 | 193,987 | 42,654 | 661 | 49.3 |
| GPU 1080p, after | 21.0 | 356 | 104 | 0 | 10,934 | 113 | 6.2 |
| CPU 1080p, before | 5.2 | 1588 | 766 | 160,426 | 53,479 | 842 | 227.5 |
| CPU 1080p, after | 15.0 | 0 | 2503 | 0 | 11,961 | 115 | 0.1 |
| GPU 640×360, before | 17.4 | 298 | 1119 | 109,205 | 55,296 | 852 | 20.1 |
| GPU 640×360, after | 22.0 | 282 | 70 | 0 | 10,814 | 113 | 2.7 |

On the CPU path "after", V-skipped and incomplete do not mean what they mean above: a held frame
counts as an incomplete composite per UI frame, and the ratchet moves past it. Read V-fps.

The real program, release, Xvfb, 1080p, the loop region 26–57 s, the panel's counters, 18 s each,
three rounds. A round counted only if the GPU "after" run reached 20 UI frames per second, a rule
set before the data; two earlier rounds with the machine swamped (under 6 UI fps) were discarded.

| path | V-fps | underrun, frames | UI frames/s |
|---|---|---|---|
| GPU, before | 8.7–10.3 | 75,983–82,767 | 21.7–26.8 |
| GPU, after | 17.0–19.7 | 0 | 24.3–29.7 |
| CPU, before | 4.4–4.7 | 63,695–79,695 | 14.4–15.7 |
| CPU, after | 17.6–18.4 | 0 | 48.4–52.4 |

"Before" here is the final tree with the old `worker.rs` and `prefetch.rs`, compose-ahead off and
`KT_PREVIEW_READBACK=1`: a temporary build, the base branch has neither the counters nor the size
variable. 25 V-fps is NOT reached in a window on this rasterizer: the composite and the UI's own
painting share the same CPU rasterizer (see the next section). Headless the GPU path reaches 24.7
on 34–46 s.

### Hardware decode: not needed

After D1 a picture costs about 2 ms out of the decoder plus 8–9 ms of RGBA conversion at about 2.7
Mpx, one worker per file, and every run's decoders kept up on 4K VP9 footage. The waste was the
decoding of pictures nobody asked for, not the speed of decoding. No architecture question arises.
The RGBA conversion is the larger half, on one thread per file: at 4K native size it is the next
limit to meet, but nothing measured here reaches it.

## Kept moments checked off the UI thread (ui-never-waits, archived 2026-11-08)

The bars' check of moments presented before an edit builds frame plans, and a plan with a stream stage
runs its kernel; `holds` takes the engine's lock, which the preview's thread holds for a whole
composite. Both were asked by `coverage_runs` on the UI thread. The check runs on the preview's
thread between frames (`PreviewParts::recheck_shown`, eight moments a pass, yielding to an ask); the
UI reads the map, and the executor is asked with the map free — t1843 caught the first version
calling `holds` under the map's lock. The display target and the glow are published in a slot of their
own at the end of `present`, so the UI's paint never takes the engine's lock (t1845).

## The pass timer's read buffers are made with it (gpu-pass-cost follow-up, 2026-11-08)

t2023 went red on the merged branch under a full `cargo nextest run --workspace` and green alone: "4
created in three warm presented frames". Traced: the three were the memo's kept composites, the fourth
the pass timer's read buffer. A frame's timestamps come back by a map the next frames collect; on a
loaded machine llvmpipe finishes later, more frames wait for their maps, and `Timer::end` made a buffer
whenever none was free. So the count of buffers followed the device's lag, a creation per frame exactly
when the machine was busiest. Now the timer makes its PENDING_MAX buffers (8 × 8 KiB) with itself and
`end` cannot create; a frame past them runs untimed, as `begin` already decided. The class, walked
across the sites `crate::created()` marks: the pool, the upload cache, the readback cache and the
memo are bounded by budget and recycle; the export ring has RING fixed slots; the arena and staging
grow only with the frame's shape; the compute host keeps its buffers by size. None grows with lag.
t2025 checks the timer with no poll at all; t2023 under 32 CPU burners was red 3 of 4 runs before.

## A build costs what the project holds, not its square (builder-cost-guard, 2026-11-08)

- **What hurt**: the video build shared the audio build's quadratic sites (transition ends, the reel revision per placement, the decode zoom probes walking curves from key 0).
- **Decision**: the same indexes and the same counting guard (t2062–t2067). On the owner's project the video build was never quadratic (18–20 ms); its cost is `edit-without-rebuild`'s.

The whole walk, the axes and the numbers: `openspec/changes/archive/2026-11-08-builder-cost-guard/design.md`.

## One wgpu instance per process (segv-crashes)

Opening wgpu devices at once on several threads, each with its own `wgpu::Instance`, races the Vulkan
loader's instance-level entry points: `kt-cli export` without a display died every run
(`export_engines` opens two to four devices on threads on a software adapter), t985 died 33 of 60
runs (a generator's first shader frame opened the compute host on a media worker beside the poster's
offline engine), and t986, t1312, t958 under load. The load watch's report header created and dropped
a whole instance — every ICD loaded, every driver's configuration parsed — each five seconds of a hot
spell. So `context::instance` keeps one leaked instance per backend set, `context::opening` lets one
device open at a time, and `adapter_facts` is computed once, in the editor before eframe opens its own
instance. Instances are never dropped: one destroyed at exit is one more native call racing the
threads on its devices. Not tuned to a loader version: the shape holds on any. Archived change
`segv-crashes`, design D3–D4.

**Except a GL device** (follow-up, 2026-11-09). The shared instance broke every render from the
editor under the live scenarios' `WGPU_BACKEND=gl`: wgpu-hal's EGL instance hands each adapter it
enumerates a CLONE of its one EGL context (`egl: Some(inner.egl.clone())`, each with its own glow
mutex), so the offline engine and the export's engines, all from one instance, made one context
current on several threads; `eglMakeCurrent` returned EGL_BAD_ACCESS, the `unwrap` in `make_current`
panicked inside `GpuFxEngine::build`, and dropping the queue during the unwind locked the context
again and aborted ("panic in a destructor during cleanup"). Before the one-instance change each
device had its own instance and so its own context, which is why stage 4 was green. A GL device
now opens from an instance of its own, under the opening lock (EGL's instance-level calls do not
race the Vulkan loader); it is not leaked — wgpu keeps it alive with its device, and wgpu-hal counts
the EGL display's references, so dropping one ends only its own context. The adapter is first asked
of the shared instance (the backend set may hold Vulkan and GL); only a GL answer is asked again of
an own one. Walked for the same mechanism (one instance's devices sharing a context): the compute
host asks `Backends::PRIMARY` (no GL), `new_d3d12` DX12, `adapter_facts` only enumerates under the
opening lock, the preview's device is eframe's own instance; every other headless device goes
through `headless_with`. Windows' GL (WGL) shares the same way and takes the same branch. t2088.


## A frame never compiles (pipeline-prewarm, 2026-11-09)

The mechanism: code for the GPU compiled at its first use, inside a frame (or a UI frame). The walk
(full table in `openspec/changes/archive/2026-11-09-pipeline-prewarm/design.md` D1): the engine's fixed,
plugin and barrier pipes (created at build, their CODE compiled by a software rasterizer at the first
DRAW — the 10.5 s first composite), the display/glow pass, the geometry shapes (created inside the
frame, row 139), the editor's engine (built on the UI thread at every project open), the offline and
export devices, the compute host's device and pipes (row 64), every device's `cache: None`.

- **Warming is a draw, not a creation**; what a project reaches is warmed by the device's worker when
  the set of effects changes, never at rest.
- **A warm draw never stands in front of a frame**: lavapipe runs and compiles every submission of a
  device on one queue thread. The first version drew the warm-up in one submission and the showcase's
  first moment waited behind it (16.0 s against 12.8 s). One pipeline per submission after the frames,
  and a shadow device of the same adapter on Vulkan whose compiles reach the watched device through
  the driver's disk cache.
- **A geometry shape is never predicted**: it follows from values and sizes only the plan knows; the
  interpreter (same bytes, t1766) runs the frames until its own pipeline is warm.
- **`wgpu::Device` equality is per instance**: only the editor's display device keeps its pipelines
  for the process (`new_kept`); a device of another instance can compare equal.
- **The disk tier is speed only** (t2125); lavapipe's blob is its 96-byte header.
- **Background GPU work holds the exit** (row 172, D10 of the change in spirit): gpu-render-hardening D6
  says nothing may be on the device when the process exits — `exit` runs libLLVM's destructors under
  llvmpipe's threads. The frames are synchronous and `on_exit` parks the offline engine, but the warm
  worker, its shadow, `compute-warm` and the engine built on a thread are not: two kt-app tests slowed by a
  loaded full run returned while a warm-up compiled and died by SIGSEGV after "ok". `kt_gpu::exit`: such
  work holds a `Busy` guard; the first guard registers an `atexit` hook that stops the queues (the worker
  drops its queue, `wait_frames` gives up) and waits for the guards. The worker warms one pipeline a
  submission on the shadow too, so the exit waits for one draw, not a batch. Walked: the worker (guard for
  its whole run, the shadow dropped first), the shadow's compiles, `Compiled::compile` (the editor's
  `engine-build`, `offline-engine`, the shadow), the compute host's `open_device` and `prepare`
  (`compute-warm`); the frame paths are synchronous and stay as D6 left them. t2129 reproduces it: 1 of
  3 child exits died by SIGSEGV with the hook off, 9 of 9 clean with it.
- **On a CPU adapter every LLVM use of the process passes one gate** (found-defects 1187, change `llvm-gate-1187`):
  in the FFmpeg 9 container (Ubuntu 22.04: Mesa 23.2, libLLVM-15) the warm worker faulted twice inside LLVM's code
  generation (`ilist<MachineInstr>::addNodeToList`; a jump onto its own stack), mid-test and during the exit's
  wait, while other threads of the process compiled, drew or dropped devices of the same adapter: every
  lavapipe device shares one screen and one LLVM, and a known LLVM codegen crash of that Mesa under llvmpipe
  is gone with Mesa 24 / LLVM 18 (Launchpad 2072335). Our design made the concurrency: a shadow device
  opened, compiled for and destroyed on every run of the worker, in-frame compiles of the settled form,
  engines built on threads, an export's device per frame worker. `llvm_gate`: a re-entrant process gate
  on a CPU adapter, passed by every pipeline creation (`render_pipe` — the engine's set, a run shape's, a
  geometry shape's —, the compute host's `pipe` and `compile`, the held planes', the surface's planes'),
  `Compiled::compile`, the warm draws and the drop of a `Compiled` and of an engine's frame state. A card has
  none. Its holder never waits for a frame (the worker waits for the frames, then passes), takes no lock a frame
  holds (`inner`, `runs`, `shapes`, a compute slot, `KEPT`, the gl gate — always taken before it) and reads no
  file: the disk tier's read is before the pass. Not gated, and named so the walk keeps them: a frame's first
  draw of a pipeline (the driver's variant compile on the queue thread — a gate around every frame was rejected,
  an export's devices per frame worker exist to compose in parallel on llvmpipe), the interface's own pipeline
  (made before any engine of ours), a device dropped with no pipeline of ours on it. **The shadow lives as long
  as its `Compiled`** (D2b's per-run shadow was one of the concurrent users) **and moves no run form**
  (`cache_only`): kept, it compiles a shape at once while the frame that asked it still composes on the watched
  device, and its `forms_moved` left that frame out of the memo — t2515 red 3 of 3 on lavapipe until the shadow's
  compile stopped moving the revision and t2515 asks its pair again while a shape compiles. `KT_LLVM_GATE=0`,
  `KT_GPU_SHADOW=0` and `KT_GPU_SHADOW=run` (the shadow per run, as before) are measurement switches for the
  container's stands, never settings. **With the gate merged the full job faulted twice** (t663 and t3444, after
  `test result: ok`, in the exit's wait, the thread `pipeline-warm` at one instruction of libLLVM-15): the gate did
  not cure 1187 — a frame's first draw of a pipeline is not under it by design, and the tests' frames drew on the
  same engine. Without the shadow the full job faulted too (t2151: two devices in one process) — the shadow is one user of LLVM
  among others. The FFmpeg 9 test image stands where no such fault was seen (Ubuntu 24.04 — its Dockerfile is `37901d32`'s; the
  first job on it green, 1013 of 1013) — row 1187 says what: what is left without a witness, the cure and the gate's
  removal decided with it. The walk and the lock order: the
  change's design. t4551, t4552, t2515.

## A kept moment is reached without the work that made it (structured-telemetry, archived 2026-11-09)

The owner, kkt-26.11.09 I8: "even if you walk over a small piece a hundred times - it still does some loading". The trace of a heavy loop (Camera ISP → Datamosh → VHS Tape) showed the mechanism: the
executor's kept composite was keyed by the full plan, and the full plan of a stream layer ran the stage
to learn its key — where the stage's memo had dropped the history the plan came out short and the kept
frame showed "Loading"; playing, held frames kept nothing for 16 s. Fixed as a class: a probe plan keys
every stream stage by `StreamKernel::key` (inputs only) and the preview asks the kept composites first
(`present_kept`); a re-decoded cache entry keeps its serial; the slow route keeps its composites on the
display executor; the look-ahead skips kept moments. The walk (kept mix, frame blending, reels, pause,
slow rate, loop, scrub, export, thumbnails) and the before/after numbers are in
`openspec/changes/archive/2026-11-09-structured-telemetry/design.md`.

- A kernel without `key` keeps the old path; a new input of a stream layer's picture must reach its
  kernel's `key`, or a kept composite of another picture is shown.
- The first visit of a paused frame still computes its history (found-defects 173): that is the
  effect's cost, which the owner's next trace splits into device, wait and processor.

## Point-wise runs as one generated pass (fused-pointwise-runs, 2026-11-09)

Full record: `openspec/changes/archive/2026-11-09-fused-pointwise-runs/design.md` (D1 the class walk
over every family and core node, D-measure).
- The plan names `PlanOp::PointRun`; which stage fuses is the plugin contract's `fuses_in_runs`
  (point-wise, `tap_<id>`, no barrier kernel). Noise and greenscreen run a kernel of their own at a
  barrier position and end a run; geometry keeps its own series fusion.
- The generated pass rounds and clamps after every stage exactly as the stage's own pass stores it:
  fused = unfused byte for byte (stricter than the owner's ≤ 1 LSB per boundary, H16). Rejected:
  keeping the intermediate in f32 — posterize would move a whole level across a rounding, and a
  run-time switch between two programs giving different bytes breaks invariant 11 and the kept
  composites.
- The cap and the switch are a trial on the device (pass timer, interleaved, minima of five; a slower
  fused pass is split in halves); no timestamps → fused. The uniform's room (32 stages) is the only
  constant, a property of the layout.
- Measured on llvmpipe at 1080p: a chain of k stages moves 16.6 MB instead of k × 16.6 MB; device
  time 9.3 → 2.2 ms for six stages. The heavy showcase holds one two-stage run and does not change.

## One ring per physical queue (gpu-arbiter, 2026-11-09)

The mechanism (M5 of the engine audit of 2026-11-08): a resource two subsystems share had no owner that ordered
them, so whoever submitted first held the other for as long as its own unit lasted. A hardware card
runs every `wgpu::Device` we open on it through one graphics ring: a 300 ms offline submission stood in
front of the display's frame (row 149), and the compute host ran the look-ahead's Datamosh jobs before
the frame on screen (row 134). llvmpipe hides it — every device has a queue thread of its own — so the
bench and t2254 put the display, the offline engine and the compute host on ONE device.

- **A ring per card, a ring per software device** (`kt_gpu::arbiter`). Admission by the caller's class
  (`kt_time::sched::current_class`); a ring with a display holds at most half a frame period of
  predicted device time in flight, a general rule; a lower-class frame or compute job is cut where the
  pass timer's MEASURED times say the piece would pass it. Rejected: one ring per `wgpu::Device` (the
  defect itself), one per process (llvmpipe's independent queues would wait for each other), cutting by
  pass count (a resample and a Camera ISP pass differ 100×), preempting (wgpu cannot).
- **No piece waits for its submitter to come back**: completion is a work-done callback, and a waiter
  completes the oldest piece by a blocking wait on that piece's device — never on a device with a
  window, whose present takes the device's lock for writing (wgpu-core 30: `poll(Wait)` holds the snatch
  lock for reading, `Surface::present` takes it for writing). The export's ring of three frames would
  otherwise deadlock on its own collect.
- **The present is waited for without a fixed-period poll** (row 272): the frame's work-done callback,
  a check after the device time the timer measured for the last preview frame, then growing waits.
- Measured on one llvmpipe device, 1080p, display + the VHS cut offline + a Datamosh look-ahead
  (`kt-cli gpu-share` on `showcase --mosh`): display wait p50/p95/max 32/322/764 → 27/50/73 ms,
  63 → 193 presents in 8 s, offline 4.38 → 4.50 frames/s. Bytes unchanged (t2253, t1239).
- Left (found-defects 290–294): the offline engine's `inner` mutex still holds a whole frame; a GL
  display with no PCI ids may merge two cards' rings; predictions are per label, not per size.

The walk and every number: `openspec/changes/archive/2026-11-09-gpu-arbiter/design.md`.

## The preview's stream memo sized by the loop (stream-layout-per-build, archived 2026-11-09)

- **What hurt:** a constant 256 MB held about 20 positions at 1080 lines, so a loop over a Datamosh
  recomputed its codec history every lap (found-defects 143).
- **Decision:** `stream_memo_bytes` — the loop's pictures (half the stage's RGBA frame a position,
  every position and an eighth) over the 256 MB working set, within a quarter of the memory the process
  can still take, measured at run time by a probe the host injects (`kt_gpu::memory::available`, which
  honours a control group's limit); sized only when the loop or the stage's size changes, so rest
  reads nothing. The encoder's per-frame state is a transient entry: past the newest four it goes
  before any picture (it was three quarters of a position's bytes, and only the next frame's encoder
  reads it).
- **Measured:** the owner's region (667 positions at 720 lines) held in 1577 MB; laps 2 and 3 of
  `kt-cli stream-cost --loop` run no job (t2276 holds the rule on a small stream).
- **Left:** the present memo of kept composites is the same kind of constant (512 MB): found-defects 310 — closed by memory-ledger (below).

## One memory ledger; the present memo sized by the loop (memory-ledger, 2026-11-09)

- **What hurt:** found-defects 310 — the present memo was a constant 512 MB (582 composites at
  640×360, 60 at 1080p); the owner's `problem_region_26_11_09` is 665 frames, so its laps composed
  again forever (laps 14–21 still made ~52 frames each), and an LRU over a cycle longer than itself
  evicts exactly what the next lap reads first.
- **Decision:** one ledger (`kt_time::mem`, media-index) grants growth above the proven bases from
  half of (available + growth held), measured at run time, in the order kept composites → stream
  history → decoded frames. The player's prefetch thread tells the display's executor the loop's
  moments (`keep_loop`); the executor wants them at the size it presents plus an eighth. A loop the
  memo cannot hold keeps a part (no admission over a composite shown within a lap of presents; `get`
  stamps only hits so the stamp counts presents). The stream memo's want (stream-layout-per-build) is
  granted after the composites'.
- **A card's memory is learned, not set:** wgpu does not tell a device's memory, backend extensions are
  not portable; past its base on a non-CPU device the memo creates the next frame's texture under an
  out-of-memory scope, and a refusal bounds its growth at three quarters of what it held.
- **Row 119:** held end to end by t2294 (the serial return of structured-telemetry, through the
  executor). The heavy showcase's laps still blame "decoded again" for frames incomplete on the lap
  before (found-defects 334).
- **Measured** (release, his region, 640×360, 240 s, same load): composed 1935 → 1172, shown from kept
  5407 → 8943, every lap from 10 on composes nothing; V-fps 28.9 → 40.4; 11.8 → 6.5 cores.
- **Rejected:** one LRU across all caches by value per byte (a lock across crates; the value of a byte
  is stable by kind, so the fixed order chooses the same); a timer re-measuring memory (rest costs
  nothing); cutting the bases on a small machine (they feed the prefetch window, the stream pacing
  and the export chunks — found-defects 330).

## Uniforms and bind groups per frame (local-cost-queue, archived 2026-11-10)

- **What hurt** (found-defects 138): every pass wrote its uniform with `queue.write_buffer` (2.2 µs) and
  created a bind group (6.7 µs) on the composing thread (llvmpipe, release).
- **Decision:** `kt-gpu/src/binds.rs` — the uniform bytes are staged and written once right before each
  submission (a cut piece flushes before it goes); bind groups are kept by (layout, views), dropped at
  the next top-level frame when unused, bounded at 256, cleared with a new arena. A released texture lives
  at most until the next frame starts. The same bytes per frame and through the readback ring (t2313);
  three of four bind groups come back in a steady run (t2314). Measured: the composing thread 1.62 → 1.29
  ms a 1080p frame of an eleven-effect chain, 0.66 → 0.47 ms at 640×360; the device time unchanged.
- **Row 118** (the first loop pass composes every frame): on the heavy showcase's first lap nothing local
  to the composite path is left — it is decode-bound (V-fps 1–2.5 before and after); the row stays open
  for the decode work.

## Pieces against the time in flight; the history's view and checkpoints (stream-history-on-device, archived 2026-11-10)

- **What hurt:** `Piece::cut` waited for each lower-class piece to finish and admitted the next by the
  whole bound — so it waited for the display's own frame too (~45 % of a 720-line walk, row 392).
  The prefetch advanced one frame at a time ahead of the playhead: a submission per position.
- **Decision:** a cut submits the piece and admits the next by its first pass's measured time; only
  a full bound or a higher class waits (t2356, t2253 holds). `stream_advance_run` walks each stage to
  the frame on screen first and then to the run's last moment that is not kept; the player tells the
  memo its view (the loop's start while the playhead is inside it, else the frame on screen). The
  memo's want adds two pictures per checkpoint of the walk from the chain's anchor to the region's end
  (`StreamKernel::checkpoints`); the pinned tier holds at most half the bound and thins by rank.
- **Found while measuring:** walking the frame on screen in one batch with the frames ahead raised
  incomplete composites 1 → 51 in a minute's loop; the frame on screen now comes back first.
- **A held frame says so:** `GpuStages.stream_held` → `Composed.held`; the app counts it apart and
  draws "Catching up…" (ui-timeline).

## No stage over a stand-in; Loading names the catch-up (catch-up-shows-loading, archived 2026-11-11)

- **What hurt** (kkt-26.11.10b K1/K2/K5, kkt-26.11.11 L2, found-defects 403, 483): playing, a frame whose
  stream history was behind showed the stage's latest HELD picture, and every later stage ran over it at
  the moment asked — the event's VHS Tape, the track's and the reel's stages: "either there is a frame or there is not".
  The composite was complete, so the display's present memo stored it under a key no moment asks again
  (his stage-10 trace: 248 of 920 stores). The owner: effects taking previous pictures are "a waste
  of time and resources".
- **Decision:** no held frame anywhere (`StreamPacing::hold`, `StreamKernel::held` in the contract,
  `stream_held`, `Composed.held` gone). A frame short of more than `compose_steps` is incomplete playing or
  paused; `VideoRenderer::stream_short` (max over the plan, reels and track stages included) →
  `GpuStages.stream_short` → `Composed.catching_up`; the Loading scrim writes "Loading — catching up: N" in
  Loading's place. The first picture of a fresh preview was still presented incomplete under the scrim (the
  owner's round-14 rule; row 461 asked him) — until no-partial-picture (kkt-26.11.14 M1: "empty"): no
  incomplete composite is presented at all, and an executor stops before the device for one.
- **The class walk** (a stage given an input that is not its own position): the stream stage (fixed), a
  blended frame pair lacking a side (took the other at full weight and reported complete — now no picture,
  incomplete; t2418), the reel strip and the poster (kept incomplete offline composites — now only complete
  ones, a missing file is its placeholder; t2419). Checked and not the class: a transition pair's missing
  half (already incomplete, never presented, t137), decode misses (exact keys), the slow route (a late
  complete picture of its own moment), kept composites (keyed by the stage's own key), the freeze frame
  (the person's own edit), the stream's sound (its own position). The FX picker's cell over a stream slot
  is a look question (row 460). The full table is in the archived change's design.md.
- **Measured** (release, llvmpipe): his relinked copy's 30 s loop over the problem region — 29 held
  composites shown and 27 stored before, 0 and 0 after; 10.3 → 9.1 cores (127 VHS runs instead of 154).
  The red-on-old guard is t2414 (the player set the hold while playing).

## The loop fill and the slow route's own engine (scheduler-followups, 2026-11-14, found-defects 251, 290)

- **The loop fill (251).** A display slower than the frames shows a different subset each lap and keeps
  only what it shows. A `near` service composes the loop's unkept, fully decoded moments ahead of the
  playhead on the side engine and keeps them on the display's executor, as the slow route does. It
  asks no decode, and it starts nothing while the display composes a frame of its own: on a software
  rasterizer the two share the processor, and the first version (no gate) only moved work off the
  display's frames — all-kept at lap 17 against 16, V-fps 16.6 against 19.5. With the gate: all-kept
  from lap 9 against 18, V-fps 20.6 against 18.4 (heavy showcase, 2 s loop, release, llvmpipe).
  `stream_short` (the held flag before it) is per thread: two threads plan on one renderer.
- **The slow route's own engine (290).** The offline engine's lock is held a whole frame, so the
  slow-route frame waited behind an effect cell or a poster. Cells, strips, posters and the fill compose
  on `side_engine()`, a `sibling` that shares the device, queue, ring and compiled pipelines but not the
  lock; `serve_preview` makes the offline ring bound and cut lower classes. t2337: the route's frame
  beside heavy side frames waited 119–153 ms on the shared engine, 3–26 ms after.
- **Rejected:** composing fill moments on the compose thread (no time between asks on a slow display);
  decoding for the fill (it would compete with the look-ahead for the frame on screen); a second
  headless device for side work (a device and its pipelines against an arena and pools).
- `kt-cli trace loop` counted the fill's composites as the display's frames; `lives` now takes only
  frames the display asked for, and a lap names the fill apart.

## The ring's drain, cold passes, the history ahead, the machine-use rule (gpu-throughput, archived 2026-11-14)

His stage-10 trace (kkt-26.11.10b K3, iGPU): a Datamosh walk spent 96–98 % of its wall in admission, 16 ms
on the device a position in 106 ms; each piece waited for the earlier one's completion, which stood behind
the display's own uncounted 32.5 ms composite. The class: work a person waits for runs serially while the
device or the cores stand idle. Full record: `openspec/changes/archive/2026-11-14-gpu-throughput/design.md`.

- **Admission by the predicted drain** (D1): flights carry predicted ns and submit instants; the ring drains
  them as a FIFO (an overrun flight keeps half its time); a lower class is admitted while the drain plus its
  claim ends within the bound past the later of the display's next present and the end of its frame in
  flight; at most three lower flights uncompleted; a lower piece is half the bound so one runs while the
  next is queued. The display's present is counted, never admitted. Rejected then: a larger bound (called "the owner's
  latency limit" — a mislabel, see render-ahead D5: he never set it and raised it on 2026-11-17), counting the display without a time model (only more waits).
- **What it cannot do:** a display that composes heavy chains every frame saturates the device; the walk
  then gets about one bound a display frame (row 491).
- **Cold passes** (D2): pass and dispatch times on disk (adapter + driver, label, work units), scaled by work;
  a compute job learns from its own pieces' timestamps while it runs. A cache: it moves cuts, never bytes.
- **The history ahead** (D3): a far part at class background — the loop to its end and round (playing or
  paused inside it), else a quarter of the memo while playing; `FAR_STALLS` passes with nothing walked stop
  the retries until the state moves, so a paused prefetch thread cannot pass forever.
- **The processor** (D4): only where its bytes are the device's, or by a choice that does not follow the load
  (invariant 11). Done: the preview's span conversion on a render's threads. Rejected: a CPU twin of the
  codec's f32 DCT (WGSL division is 2.5 ULP, drivers contract multiply-adds), of Camera ISP and VHS (no CPU
  kernel since compute-kernels-render), the Datamosh conversion on the CPU (3 % of a position's device
  time), the paired audio halves off the render thread (invariant 2).
- **Class walk:** the prefetch walk, the compose thread's stage, the slow route's ISP/VHS composites, Loading
  on a pause, render/export (row 490: a stream stage keeps the serial export), thumbnails/strips/posters,
  the decoder's conversion, pipeline warm, analysis lanes. Every caller of `Ring::admit`/`Piece` takes the
  new admission unchanged; `present`/`present_kept` count the display.

### Admission under load (stage 11, D1b)

finish.sh on the merged stage-11 tree failed t2435 ("a cold walk was cut at nearly every dispatch: 34 of
64") and t2436 ("16 of 159 submitted before the earlier ended") under the full parallel run; each passed
alone. Both were the arbiter, not the tests: (1) an unmeasured pass's claim — the whole bound, a guess —
drained by the clock like a measured time, so a loaded machine (a software device's time is processor time)
let the next piece in before the guessed piece's timestamps were back, and the walk learned nothing; (2) a
waiter whose claim waited on the drain slept on a timer and noticed a completion only at its next wake.
Now a guessed flight drains only by its completion, and a waiter completes the oldest piece of a device
without a surface by a blocking wait on that piece, seeing the room the moment it comes (the timer stays
only for surface devices and pieces still being encoded). The waiter's blocking wait is bounded by the instant the prediction makes room (a
guess has none): whichever comes first. Unbounded, it threw away the clock's room whenever a measured piece
was longer than half the bound (under load: 11 of 159 queued ahead). t2436 now holds the idle the arbiter
owns — after a piece whose successor was not yet submitted — and reports the idle behind a piece already
queued: under 48 busy loops on 32 threads all 159 pieces were queued ahead and still 27 % of the span was
idle, the software device's queue thread waiting for the processor. `trace gpu` prints both. t2435's "34 of
64" was not the guess at all: under the full run a dispatch's device time on a software device passed half
the bound, so the measured times themselves called for those cuts (alongside 48 busy loops a guess-free
variant cut for an unmeasured dispatch 4 times, this code 3). The test now holds what the arbiter owns — at
most one cut a name before an unmeasured dispatch (`compute::guess_cuts`; with no learning every dispatch
is one) — and stays in the parallel run. t2436's "queued ahead" is a race of the submitting thread against
the software device's threads on one processor (16 and 62 of 159 under full runs, 159 alone): it runs with
the machine (`threads-required = 'num-cpus'`, as t2311), and its idle with nothing queued is held.

The stage-11 rerun then failed t2255 ("the look-ahead's job went first") under the full run, green alone.
The test, not the arbiter: its holder was a real long GPU job, which on a loaded machine could end before
the frame's thread came to wait, and its order was the order the jobs' threads recorded their ends, which a
descheduled thread reverses. It now holds the ring with an admitted piece never submitted (it never drains)
until both wait, and reads the order from the arbiter's admission records. Under 64 busy loops on 32
threads the old form failed 2 of 8, the new 0 of 18; with the class rule turned off the new form is red.


## A frame costs its events (frame-work-by-edit, 2026-11-15)

Every per-frame question of a renderer (the plan, the order, a stream stage, the reel coverage bars)
walked every event of the renderer, so a frame of a long edit cost the edit: on the heavy showcase grown
to 41 359 events the plan took 126.7 µs a frame and the order 105.5 µs, for frames that show the same
layers as on the short project (2.3 and 1.3 µs). `LayerIndex` lays the events out once per build by the
boundaries of their spans (handles included), each run between two boundaries holding the ascending
indices of the events active there; ascending is the list's composite order, so iterating it is the
former filter exactly (t2662). Now 1.2 and 0.3 µs at any size. A bucket grid like the audio side's was
rejected: it filters per event per frame and merges across buckets, where the run cover hands the answer.
A dissolve's partner, a track stage's range, revision and masks, and the reel instances for the bars are
laid out in the same build. The archived change's design lists every place walked and what was left
(found-defects 640–643).
## A frame's own GPU error is its error (gpu-errors-survive, 2026-11-15)

No frame ran inside an error scope, so any wgpu error a frame raised went to the device's default
handler and panicked instead of the poisoning contract (`GpuExecError::Validation`). Every composing
entry point of `GpuFxEngine` now runs in thread-local Validation/Internal scopes (`Inner::guarded`);
wgpu 30 keeps the scope stack per thread, so egui's errors on the UI thread never poison the
preview's frame. Reasons and the class walk: `openspec/changes/archive/2026-11-15-gpu-errors-survive/design.md`.

## The preview's executor on GL is off the window's device (gl-context-holder, 2026-11-16)

On GL the preview's engine is a sibling of one headless GL engine per process
(`preview_engine_off_display`), and the preview takes the bytes path; its complete composites stay in
the loop-sized present memo and a kept moment is read back with nothing composed (a replay), so a
covered range plays without work on GL too. Reasons: `openspec/changes/archive/2026-11-16-gl-context-holder/design.md`.

## A saturating display keeps near work at the bound (loop-laps-regression D2)

gpu-leftovers D4 (found-defects 491) let a lower class leave in front of the display's next present only
the period the display's own present left free — the `near` class a quarter of the bound, the classes
below it nothing — on the reasoning that a piece in front of a saturated display only makes it later. The
owner's kkt-26.11.16 trace pair (his problem region, iGPU RADV RAPHAEL) showed the cost: Datamosh's jobs
cut into 1764 pieces claiming a quarter bound each, admission waits of 486 % of the near jobs' wall, and the
device busy 10 s and idle 25.0 s with NOTHING queued over the run — kt26.11.10 ran the same jobs as 94
whole pieces, the device busy 44 s and idle 0.3 s. The loop fill on his plain piece waited 56 s of its
88 s the same way. A loop filled from the 25th lap against the 11th. The display was not served by it
either: its present waited p50 54 ms against kt26.11.10's 60 ms, while the frames it presented were
Loading for a history the ring held back.

Now `near` keeps the bound, `visible`/`background` at least a quarter of it, an export only the slack. The
half-frame bound stays (then mislabelled "the owner's latency limit"; render-ahead D5 corrected it and,
by his decision, raised the bound to a frame period and removed the piece count): no piece longer than the bound, at most three lower pieces of half the bound
uncompleted in front of the display (kt26.11.10 put whole 380 ms jobs there). Rejected: dropping the
cut of lower pieces (the display would wait behind a whole job again); admitting on an idle device only
(the ring does not know the device is idle until a poll, and on a card the queue is rarely empty).
Not reproduced here: llvmpipe gives each device a ring of its own, and `kt-cli gpu-share` on one llvmpipe
device walked 25 positions a second under both rules — read his next trace's `trace gpu` admission share.

## The loop fill's width (cpu-idle-work, kkt-26.11.15 item 4)

The owner: "I still do not understand why the cpu is not used while the program works - it just idles for
the most part". His traces of kt26.11.16 read the process at 12–30 % of ONE core of sixteen and his iGPU busy
about a third of each second while a loop filled. The work is device work (the effects are WGSL passes),
fed by chains of round trips run one at a time: one fill moment of `rendereg_2` took 163–181 ms of wall for
~20 ms of device time (seven pieces admitted in turn, then a 70 ms readback), one moment in flight, none
started while the display composed. Throughput is what is in flight over the round trip.

Now on a card the fill runs `loop_fill::width` moments at once — the scheduler's pool less the answer's
worker, at most the ring's three lower pieces (`arbiter::AHEAD_PIECES`, mirrored as `RING_LOWER_PIECES`;
they change together) — each on a `sibling_exec` of its executor (a composite holds its engine's lock
through its admissions and readback), with no display gate (the ring orders the frame on screen first:
**revision** of scheduler-followups D5 for cards only). An incomplete moment narrows it to one for the lap:
on his Datamosh region 86 of 92 fill moments of a lap came out incomplete, and three lanes would take the
device from the history walk. On a software device it stays one at a time behind the display: forced to
three on llvmpipe (release, heavy showcase, 4 s loop) it never became all-kept in 11–12 laps against lap 7,
at V-fps 5–9 against 14 — the device is the processor. t2860 held the card case (replaced by t2920 in render-ahead) with an executor of a
150 ms round trip: 1.0 s against 2.8 s for 18 moments.

Class walk (what else waits on a round trip one at a time): the display's compose thread and the slow route
(one frame by contract, latest-wins); the decode (a worker per source by invariant 5, libavcodec threads
fixed at 4 — row 694, not what his loop waits on); the Datamosh history walk (one walk on the prefetch
thread; its compute buffers came back p50 607 ms after the device ended — row 693); the audio render (one
thread by invariant 2, 4–5 % of a core); the scheduler's background lanes (paused while playing). Left for
the owner: a CPU executor (his llvmpipe adapter) beside the card for the fill — frames of two devices within
the stored-frame tolerances in one covered loop.

## datamosh-history-wait (found-defects 662, 693; kkt-26.11.16 P1)

The "607 ms" of row 693 was the trace query's (telemetry design): per job the owner's Datamosh buffers came
back p50 37 ms after the device end, within the calibration's 12–39 ms clock error. The class behind both
rows is a completion seen late. Every wait for a device now names its own submission (`wait_for`): the
read-back frame (the loop fill's lanes, effect cells, reel strips, the slow route), the warm-up draw, the
compute calibration and warm-up waited for EVERYTHING submitted, so also for every other thread's work, with
the device's lock held (against the window's present on the display's device); `wait_all` is left to `park`
and `finish_present` and counted (t2864). The ring's waiter blocked on the oldest piece of one device while
the devices of a card finish out of each other's order: with flights on several devices it now polls them
all and sleeps on the ring's condvar at most 2 ms (t2865). Never a `Wait` with a timeout: in wgpu 30 one
that times out while another thread's poll retires the submission panics in `maintain` (a loop-fill lane
died so under a full run). `wait_presented`'s checks stop growing at the frame's time, at least 4 ms
(t2866). Rejected: a lower-class piece of the whole bound — his near waits outlasted their prediction
(p50 22 ms), they were not pieces too small for it. On llvmpipe (a ring per device, one fill lane) the
preview bench does not move; his next trace is the measure: near admission share against 486 %.

## Playback is a render-ahead pipeline (render-ahead, 2026-11-17; review R2+R5, kkt-26.11.17 S4)

The two sections above ("A saturating display keeps near work at the bound", "The loop fill's width") are
history: render-ahead deleted the rooms by class, `AHEAD_PIECES`, the loop fill and its width. The
architecture review (the architecture review of 2026-11-17) found the scheduling layer, not the
computation, to be the weak point: one frame in flight, a round trip per frame (admit → pieces → readback →
upload), several devices on one card; on the owner's iGPU the card was 4–26 % busy while frames were missing.

- **D1 — playing, the display presents.** With a producer executor the compose thread shows a moment's kept
  composite or nothing (Loading), runs no plan, and kicks the producer; on demand only for a moment with no
  layer, one not decoded, one the producer skipped this lap, and paused/scrubbing/seeking. Two producers
  of the same moments was the duplicate work the bench measured (a quarter of a loop composed twice).
- **D2 — one producer, one order:** frame on screen plus the measured lead, round the loop or forward to the
  decoded window's end; skips for the lap what came out incomplete or the memo refused.
- **D3 — on the display's device.** `VideoGpuExec::ahead`: a sibling of the display engine hands the
  composite to the display's memo on the device (a done flag, no readback, no wait). Chosen for a software
  rasterizer too by measurement: the side device's readback and upload cost more than its own queue thread
  gave. `KT_RENDER_AHEAD_DEVICE=side` keeps the side route as the A/B.
- **D4 — the depth is measured:** moments in flight ≤ ceil(wall of a moment / the producer's own time a
  moment), capped by the ledger's room. Rejected: a width from the scheduler's pool (cpu-idle-work) — a
  constant of one machine's shape.
- **D5 — the bound is one frame period** for every lower class; piece count and rooms deleted. The half
  period was never the owner's ("the owner's latency limit" in two designs was a mislabel); asked with
  context he raised it.
- **D6 — the far walk retries while it walks or the decoder brings frames** (`far_walk_again`), replacing the
  eight-pass `FAR_STALLS`.
- **What llvmpipe shows and what it cannot:** the device is the processor and was saturated before and
  after (88–89 % busy while frames were missing now); the same heavy VHS loop costs 35 % less device time and
  shows 41 frames in its second lap against 25. The card case (rows 663, 692) is held by t2920 and t2922 and
  waits for the owner's trace or the reference mini-PC. Not done: the compute host on the display's device
  (eframe creates the window's device; on GL it has no compute) — rows 663, 693 stay open.

## Slow moments are prerendered to disk at rest (render-cache-disk, 2026-11-18; review R3, kkt-26.11.17 S5)

The owner chose the mode: "On its own in the background" — the program prerenders slow regions by itself, his one
exception to "the program at rest costs nothing". Full record: `openspec/changes/archive/2026-11-18-render-cache-disk/`.

- **D1 — a durable key.** The present key carries the frames' per-process content serials (0 for an
  undecoded frame), so it dies with the process. `render_cache::durable_hash` hashes what kt-gpu's
  `plan_hash` hashes minus the serials and the input frame's presence; `layer_src` notes what each serial
  stood for while `probe_durable` builds (a file's path/size/mtime, a generator's `src_rev`, every file
  for a stream stage). The program build (with the FFmpeg version) and the device are the folder. Rejected:
  a scene hash of the active events (it would repeat every plan input and miss the next one).
- **D2 — lossless files, 2 GiB, least recently used out**; the prerender never evicts what this process
  used; other builds' folders go at open.
- **D3 — read before composing**: the producer before its decoded check, `show_kept`, the bytes path. A
  restored moment is kept under `restored_key(present, durable)`: a key with serial 0 alone could outlive a
  replaced file under the same media id. The bars add the moments the store holds for this state (a scan
  at rest, no device).
- **D4 — by measured cost, at rest**: moments whose device time was at least half a frame period, and their
  unmeasured neighbours (a heavy run grows to its measured end), after 1.5 s with no input, never while
  playing or under an export's vote; decodes at `Thumbnail`, device work at class `background`. A thread
  of the player, not a lane: the quiet is a deadline, and a lane has no clock. The frame shown at an
  opening is measured too, so opening a heavy project prerenders its slow run around the playhead.
- **D5 — the export never reads it** (invariant 11; row 773 holds the open question).
- **D6 — a segment that goes takes its open reader with it** (found-defects 1194). Windows removes no file
  whose handle the process still holds, and the reader thread keeps up to four readers open by path: a
  segment removed while its reader stayed open left its file behind, and the test that removes a
  truncated segment found it still there. Two things were wrong. The reader thread pushed back a reader
  whose frame had failed — it keeps the same handle and serves nothing; it is dropped now, before the miss
  is answered. And a removal never asked the thread: the store now sends it a `Forget` for the path. The
  form that waits — the thread drops the reader and answers — stands before `drop_segment` or `make_room`
  removes the files. The form that hands over stands in the lookups: `sync` forgets what the cache folder
  dropped and hands each segment over with its two paths, and the thread lets the reader go and finishes
  the removal at its turn. Walked, every removal of a segment's files: a failed read (`get`), a frame of
  another salt (`find`), the making of room, a segment the cache folder drops itself — its cycle out of
  room, Delete — whose removal the folder does without asking the store. Not members: a segment `commit`
  drops unfinished or for want of room (no reader was ever made for it) and what `open` removes before
  the thread exists. Walked with its thread too (win-gpu-export-reds D5): `sync` runs on the displayed
  frame's thread (`may_hold`), on the interface's and on the render-cache thread's, so it waits for no
  reader and touches no file; until the thread's turn the reader stays among the four, and on Windows its
  files stay too.
- **Measured** (release, llvmpipe, a one-second VHS Tape + Camera ISP loop): without the tier no lap was
  whole in 20 s (V-fps 5.6, 9.5 cores); the restart over the store showed every lap whole from lap 0
  (V-fps 25.0, 0 incomplete, 0.2 cores). The `idle` live scenario on the heavy project rests at 1 % of a
  core once the run is on disk.

## The prerender's storage is hardware-encoded video (render-cache-codec, 2026-11-18; kkt-26.11.18b U4, U5)

The owner refused raw frames and processor codecs ("I hardly believe ffv1 is hardware accelerated") and decided
"make the video compression proper": segments of consecutive moments, every frame a keyframe, H.264 by the
export's hardware cascade in-process; no hardware encoder → no writes, said in Diagnostics and the trace;
lossy accepted (the export never reads it). The key stays the plan's durable hash, apart from codec and
container, written per frame in each segment's manifest so the cached final render (F-EXP-003) can match
it later. Measured at 360p: ~95 KB a frame (~140 MB a minute at 25 fps), a few ms of a core to read a moment
against ~215 ms of device to compose it. Full record: `openspec/changes/archive/2026-11-18-render-cache-codec/`.

## The disk tier's segments decode on the device (hw-segment-decode, found-defects 775)

The owner wants the processor out of the preview's path: the segments were written by a hardware
encoder and read by the software H.264 decoder, 5–9 ms of a core a moment at 360p. `kt_ffmpeg::Source::open_hw`
opens the video decoder with the platform's device — VAAPI on Linux (the render nodes of the export's
plan), D3D11VA on Windows — and a `get_format` that takes the device's picture format when the decoder
offers it; each picture is carried to the processor's memory as NV12 (`av_hwframe_transfer_data`, its time
and colour tags kept) and converted as every picture is. No device opens — the processor, and the reader
says why; a decoder that does not take the device for the stream says so too. Every decoder of the file
opens the same way (`FfmpegSource::hw`): the second decoder a later read added was a software one, and
the test first saw one picture of seven on the device.

- D1. One thread for a device decoder: the device decodes the picture, frame threads would only hold
  surfaces.
- D2. A render node meets the throwaway process once per PROCESS for decoding
  (`decode_device_verdict`), not per open as the export's encoder does: the tier opens a reader per
  segment, and a process per open would cost more than the decode it spares. The trial opens the device;
  a driver that opens and then faults inside a decode is not caught by it.
- D3. The device's NV12 and the processor's yuv420p are converted by different swscale paths: the two
  decodes of one segment differ by swscale's rounding (mean 1.46 on t3129's pattern), not byte for byte.
  The tier is lossy already (the hardware encoder at quality 16) and the export never reads it, so
  invariant 11 is untouched; on one machine a segment always decodes the same way.
- Proof without a card: the fake VA driver decodes exactly what its encoder writes (I_PCM after the slice
  header, the bit offset on the payload without emulation prevention bytes), vaCreateImage/vaGetImage
  give FFmpeg the picture. It proves our path through the real libva and FFmpeg, never a real driver or
  its speed; on a machine with VAAPI the reader names the device (t3129's first half), and the speed is
  measured there.

Class walk — every reader of video through our libav, and whether the device decodes it now: the disk
tier's segments (yes, this change); the preview's sources and the export's decode (no: their decoder
is chosen per key across several decoders of a file, the colour rule and the RGBA tail assume a software
frame, and a device's surfaces are a bounded pool — a change of its own, row 775's follow-up); stills,
thumbnails, reel strips (no: a picture each, the transfer would cost more than the decode).

## A moment has one key, and a held moment costs no source (durable-moment-key, 2026-11-24; kkt-26.11.22 D2, D7)

The reasoning is the archived change's design (`openspec/changes/archive/2026-11-24-durable-moment-key`). What stays:
a frame is named by the identity of what its source decodes, taken from the cache in the step that reads the frame;
the display's memo, the producer, the recheck and the disk ask one `moment_key`; the moments held leave the decoded
frames' want, in memory as on disk.

**Measured** (release, llvmpipe, 32 threads, footage in `/dev/shm`, both builds started together, machine load 4–15;
`kt-cli preview heavy.kt 20 24 --size 640x360 --loop 240`, read from the traces):

| | before | after |
|---|---|---|
| V-fps over the run (the first 17 laps compose) | 20.2 | 20.2 |
| incomplete composites, the run / a warm lap | 1184 / 1–4 | 1098 / 0 |
| frames tenant once the loop is kept | 1158 MB | 517 MB (cap 576 MB, its base) |
| frames cache evictions in one second, at most | 570 | 119 |
| decode requests after lap 17 | 0 | 0 |
| "the frame's key changed since the last lap" | 0 | 0 |
| resident, steady / peak | 3802 / 3802 MB | 3400 / 3639 MB |

The peak falls by less than the frames: it is reached while the loop is still composed, when nothing is held.
`before` is the state after the cache audit's cuts, with the memory's moments still counted (found-defects 965); the
key moved every lap only with them left out. 1920×1080 linear 20–80 s: nothing is held there and nothing changed —
7852 and 7855 MB of frames, 0 V-fps on this machine in both. The time of an edit to the first complete picture was not
measured as a pair (no tool does it on both builds); t4113 holds the order and the decode counts.

## Nothing is asked where nothing can compose (win-ui-reds, found-defects 1188; 2026-12-15)

- **What a person saw.** Without a usable video device, or after the GPU was lost, the preview's place said "Loading"
  for ever, and after every change the program asked the frame again and again (the retries: 250 ms doubling to 8 s,
  back to 250 ms whenever the cache moved). Six idle tests were red in stage 28's Windows job under wine; the host
  reproduces it with the Vulkan devices hidden (`VK_DRIVER_FILES=/nonexistent/vk.json
  VK_ICD_FILENAMES=/nonexistent/vk.json WGPU_BACKEND=vulkan`).
- **The mechanism.** The compose thread answers every ask with no picture when no executor stands
  (`compose_queue.rs`: `answer.unwrap_or((parts.quality(), false))`), and `draw_preview` read each answer as a
  frame still loading: the key incomplete, `incomplete_since` set, the scrim after 180 ms, `rest_wake` asking for
  the scrim's moment and the next retry.
- **Three states of the device, one place.** On its way (`KtApp::gpu_building`: the engine-build thread runs):
  asked as ever, and Loading is the truth. Ready (`Player::video_executor_ready`: an executor stands and is not
  poisoned): as ever. None for good, or lost: nothing is asked and nothing is waited for — no scrim, no clock, no
  retries; the Performance line ("FX: no device", "FX: GPU lost: …"), the notice and — since lost-device-words —
  the place's own words say why, and the picture shown before a loss does not stay. The device's epoch in
  the key (found-defects 990) asks the frame anew when an executor stands.
- **Why the state on its way asks.** `compose_at` submits the frame's decodes before it looks for an executor, so
  they are decoded by the time the device stands. The first cut of the fix asked nothing in that state either:
  t3634 (found-defects 990's test) waited for an answer in the whole run and took the deadline — a design error the
  run caught, in the fix and not in the test.
- **What stayed as found — until lost-device-words (2026-12-20).** After a loss the picture shown before it
  stayed on screen, under a false Loading before; the notice said the picture is off until a restart, and no path
  cleared the texture, so it was left as a product decision. The owner's C29 ("c29: to write") took it:
  `openspec/specs/ui-timeline/design.md`, "The preview's place says in words when no picture can come" — the
  `!compose` branch forgets the picture and the place says why. A device lost at rest is said at the next ask
  (found-defects 1207).
- **The clocks a test sees without a device.** A rest past an hour with no edit; after an edit the autosave's
  clock asks one frame in 30 s (under test its write is a day ahead; the wake is not); after a warning the status
  line asks its end in 6 s. t4615 names each.
- **What leaned on the old behaviour.** Three tests took their scene's incomplete frame from the missing device
  itself (t1832: "the scene must hold an incomplete frame"; t541 accepted an incomplete key as its no-device scene;
  t905 read the picture of a loop). They were green under wine only through the defect; after the fix they wait for
  ever where no device stands. They skip now, as the thirteen of stage 28's job do. A test whose scene needs an
  incomplete frame needs a device, or a source that is not opened (as t1832's does on a machine with one).
- **Evidence.** Under wine (dc0cb916): 37 of 37 passed in 3 s, 16 lines `skipped: no video device`, one
  `skipped: no wgpu adapter` (t3634). On the host: the whole crate 958 of 958 with a device, 956 of 958 in 21 s
  with no video device and no sound device.

## A test's export composes on the engine the product's export opens (testkit-export-engines, found-defects 1199; 2026-12-20)

- **What was paid.** The testkit's export doors (`backends`, `backends_many`, and `render`, `render_range`,
  `export_with` built on them) opened `test_engine()` — the preview's engine, with its shadow on a software Vulkan
  adapter. The MP4 export prewarms every device it composes on and waits for the worker before its first frame, so
  every MP4 export test opened a shadow and paid its compile, on a path the product's export never walks: in the
  FFmpeg 9 container t3998 took 5 min 48 s against 2 min 42 s with no shadow, and the finish run's first fault of
  found-defects 1187 fell in such a process. Six test files of kt-engine stood on that door.
- **What did not pay.** The raw video stream (`render_raw_video_range_with`, the pipelined renders — thirteen
  files) prewarms nothing, and an export's frame takes the settled form for its runs (gpu-leftovers D3), so it asked
  the worker nothing: no shadow there, on the old door too (two projects measured). A first-seen geometry shape is
  the one ask an export's frame still makes of the worker (`engine.rs`): by reading, a raw-stream export with such
  shapes on a preview engine opens the shadow too — not measured.
- **The door.** `backends()` and `backends_many(n)` take their engines from `kt_gpu::export_engine()` — the product's
  own function, `new_for_export`: no shadow, the export's role, the uploads of its three last frames. The skip stays
  in `no_gpu`; an adapter that is there and an engine that does not build is a failure.
- **What stays the preview's.** The shared test engine and the compose doors; the tests of the shadow and of the warm
  worker, which open the preview's engine by hand; the stream front — in the program too (`stream_front_engine` is
  built of preview-kind engines), so an export with stream stages on a software adapter still warms a shadow
  through it: not measured, not walked (row 1199).
- **Evidence.** On this host's lavapipe, red on the old door: t4644 (1 shadow against 0), t4646 (3 against 0), t4647
  (1 against 0). Green on the new: kt-gpu 159 of 159; the nineteen files and five more of the disk tier 210 of 210,
  no test leaned on the preview's engine; t3998 20.5 s on the old door, 13.1 s on the new.
