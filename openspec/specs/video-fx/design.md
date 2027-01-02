# Video effects — why it is so

## Read first: passages later changes superseded (spec-health audit, 2026-11-20)

The sections below keep the reasons as they were written. These passages describe a state the code
no longer has; the spec's requirements and the code are what hold now.

- **The CPU executor is gone**: "both backends execute it", Pan3d's CPU homography and "export
  without a GPU is legal", "all four executors" (CPU barrier, CPU tap), `exec_geom_cpu`,
  `map_pos_rec` on the CPU, `video_simd.rs`, the deferred AVX2 of the fused pass, post-FX CPU
  memoisation (`postfx_key_hash`), and on D3D12 "WARP renders effects on the CPU" (WARP is
  `GpuInitError::Unsupported`: no device, no picture). There is no CPU or SIMD copy of a kernel.
- **Paths moved to the plugins**: the barrier kernels, `render_fx_thumb` and `GOLDEN_ALL` named in
  `kt-fx/src/video.rs` and `kt-fx/tests/video_fx.rs` live in the plugin families' WGSL and tests;
  `pan3d_forward` is in `src/plugins/fx-video-distort/src/pan3d.rs`.
- **FX thumbnails** are composed by `frame_plan` on the offline side engine, and the service opens
  its own sources on its scheduler lane; `set_busy` is gone (the lane pauses by the scheduler's votes).
- **Datamosh's stage runs on the compute device** (stream-history-on-device, stream-front-on-device):
  "a CPU-only source stage" is history; D4's reason against a GPU twin held to a tolerance stands —
  the codec runs as exact compute jobs.

## What hurt and for whom

- There were 11 kinds, and the owner directly asked for "not enough effects for video,
  10-20 more are needed, both 2D and 3D" (course towards After Effects); at the same time —
  "too few control parameters in all effects".
- Every geo step resampled again: a 2×2 grid → a ×2 zoom turned
  a checkerboard into a flat grey (contrast 0.00). A barrier in the middle of a series finished
  off the rest. The owner: old behaviour is an artefact of implementation, not a style;
  there will be no switches.
- The chain traversal lived in two copies — in the CPU executor and in the GPU
  op builder; a divergence of segmentation was caught only by eye.
- "3D only on GPU": the CPU reference of determinism had a hole, export without a GPU
  refused.
- The effect picker was a text list. The owner: "some kind of icon would not hurt, and a pre-rendered thumbnail would not hurt either… only trying it after a second
  (what if it was a misclick), and if the computer cannot cope — slow down the pace".
- A forgotten arm of the classification of a new kind silently made it a barrier and broke
  geo series; the wgsl dispatcher of primitives ended with a trailing `else`, and the fifth
  primitive would have run as Proj.

## Decisions and why

- **One chain planner in kt-fx.** Segmentation, legacy/fused routing, absorption of point-wise ones, K barriers, snapshots of the layer's strength —
  one function; both backends execute it. The invariant "the composition code is one"
  is fixed at the chain level: divergence is impossible by construction.
- **Geo series — concatenation of inverse maps.** Primitives Affine / Clamp /
  Fold / Proj / Warp; a series of any length — one pass with supersampling over the
  Jacobian. A series of length 1 without minification goes through the old kernel, so
  the goldens of the first ten were never regenerated.
- **K×-barriers with conjugation.** The barrier is executed at K× only where
  the detail is really squeezed (squeeze-cap): K = quantum of min(tail zoom, compression).
  The physical scale is contributed by two edge affines; the step arithmetic stays
  1× — otherwise the integer grid of EventGrid would lay out differently.
  `MAX_INTER_DIM = 4096` is a project constant: export must not depend on the machine.
- **Pan3d — an f64 homography on CPU.** The quad is planar, z_clip ≡ 0, so this is
  a 3×3 matrix, executable backwards by an ordinary loop; the CPU is again the full
  reference, export without a GPU is legal.
- **The formula of the point-wise kind lives in one f64 text** (tap functions), and
  all four executors call it: CPU barrier, CPU tap, GPU pass,
  GPU tap. Classification of the kind is mandatory and locked by build locks.
- **One Warp primitive with modes** instead of five kinds: the road (four copies of
  the primitive loop, uniforms, PerPixel supersampling) is paid once.
  Normalisation is in the affines: the primitive works in the space of magnitudes ~1, and
  this keeps f32 parity without a WARP tolerance class.
- **Thumbnail = "fit + apply"** through the single entry with `in_scale = 1` at the reference thumbnail size 320×180. Video FX are
  pure functions without state, so a picture in a cell costs a fraction of
  a millisecond and must coincide with the result of a click.
- **Built-in variants are instances of the same kind**, set by name through
  `set_param`: the click goes the old way, no new commands or timeline entities
  appear; a new parameter touches none of the 77 places.
- **The thumbnail service is the shape of a service** (an endless queue of small requests),
  without a decoder, DB or persistence: the base frame is given by the caller from ready thumbs.
- **The strength axis blends two curated points** (variants), not a "main parameter":
  the useful range is already set by the extreme variants.
- **Alpha rule — three classes of step**, Preserves stays silent: otherwise geometry
  erased the neighbours' declarations and the title lay down as an opaque rectangle.
- **An event grid computes one cell and copies it** (morpher-event-grid-cost, ktprompts 26.10.18
  item 8: "it is basically a simple pixel shader — so do we have extra computations?"). The grid was
  one pass, but with 4+ cells per axis every output pixel averages 4×4 sub-samples (item 309), and
  every cell repeated the same tile: 12×10 cost exactly what 12×30 did, 16× a 1×1 grid. The builder
  marks a series `GeomProgram::tile` when every cell provably holds the same bytes, and both
  executors compute the cell at the grid's origin once and copy it (CPU `exec_geom_cpu`; GPU the
  tile program into a cw×ch target + `grid_tile.wgsl`). The gate is EXACTNESS, not a heuristic: the
  grid must be the last step of the series (nothing acts on the output after the Fold), the output
  at 1×, and the taps 1, 2 or 4 per axis — then `ox − 0.5 + (i + 0.5)/n` is dyadic, `x − kx·cw`
  is the same number in every cell in f64 and in f32, and no edge ring is needed (every sub-sample
  of a pixel inside the grid lies in its own cell). With 3 taps the offsets are not dyadic and round
  per cell, so the full pass stays; the owner's automated grid passes through such frames (3 cells
  on an axis) and they keep their cost. t943 sweeps the exactness on the CPU, t944 holds the GPU tile
  against the GPU full pass byte for byte. Release, 960×540: 12×30 274 → 2.1 ms on the CPU, 12.0 →
  3.4 ms on llvmpipe.

## Rejected and why

- **A node graph of grading** (F-CLR-006). "The chain is an ordered list" is simultaneously
  the key of the post-FX cache, the shape of both byte-matching
  executors, `Item.effects` of the OTIO format and the only strip widget.
  A graph cancels this in four places at once and gives birth to a new class
  of CPU↔GPU divergences without tests and references. The value of a graph — a matte as
  a signal — is taken off by the "key source" field of an effect, without a DAG.
- **Switches for merge/K** (UI or env) — a direct answer of the owner:
  the old behaviour is an artefact, not a style.
- **A "main parameter" for each kind** (the FCP axis): VHS and Color Grade have four
  equal ones, Mirror has no numeric ones, Corner Pin has eight coordinates.
- **Persisting thumbnails into the index DB and a background job "render after
  adding the source"**: the expensive half (decoding) already lies as a JPEG in the thumbs,
  overlaying the chain is cheaper than reading sqlite. The owner agreed.
- **"A clean frame + one effect" in the cell**: after a click it would come out
  not what is shown. The strip counts the event's chain plus the candidate.
- **Only category glyphs / only a picture** for the icon: for 27 kinds no suitable
  glyphs can be found (there were cases of tofu); took a glyph plus a thumbnail.
- **The frame of a finite background task for thumbnails**: it is about a task with
  progress, while thumbnails are a queue that lives while the picker is open.
- **A directional (linear) blur, a grid Warper, the shapes/tracking "Censor",
  sepia/invert as separate kinds, light/shading of a cylinder** — they overlap with
  radial-zoom, the Duotone presets, or belong to masks/tracking.
- **A separate SSE tier of SIMD**: the f64 kernels need 4 lanes, and a bit-exact second
  implementation would have to be kept forever; the levels are only Scalar/AVX2.
- **`Mutex` for the texture cache**: only the UI thread touches the textures; `RefCell`
  in the service, because the FX/morpher windows hold `&self.model` in the ui closure.
- **A pre-shrunk (mip) source for the grid** (morpher-event-grid-cost, alternative (a)): cheaper
  still and without the aliasing that 4×4 taps leave at 30× minification — but it changes the bytes
  of every grid golden and the look of existing projects. Offered to the owner as a separate
  decision (the change's Open Question 2), not taken here. A "fast grid" switch was rejected by the
  R.44 "no switches" rule; caching the grid output across frames helps only a still frame.

## Non-obvious details

- `plan_chain` (`src/libs/kt-fx/src/plan.rs`) — the only place of
  decisions; `chain_head_zoom` there gives the net zoom of the prefix up to the first
  stop, and kt-engine uses it to decide the decode scale step of the clip. The byte
  fast-path — only when `S == 1 && all K == 1`.
- A single `Mirror` goes to Legacy ONLY when `k_in == k_out`
  (`src/libs/kt-fx/src/geom.rs`, `build_geom_exec`): a permutation of
  pixels is correct at any uniform scale, but not at a change of it; otherwise the
  chain [grid, vhs, mirror, blur, zoom] tripped the plan's assertion.
- If you edit `src/libs/kt-fx/src/geom.rs` or `plan.rs` — you edit
  `src/libs/kt-gpu/src/shaders/geom_fused.wgsl` in the same commit; the shared
  parametrics (`pan_frame`/`cam_at`/`noise_seed`) in `video.rs` are pub precisely
  for the mirrors. The arm of a new primitive — into all four copies of the loop
  (map_pos, map_pos_rec on CPU; geo_map, geo_sample in WGSL) in one commit.
- Supersampling (`ss_taps`, `src/libs/kt-fx/src/geom.rs`): switched on strictly at len > 1 + 1/64, quantum 1/32 px, ceiling 4×4. For affine
  programs the Jacobian is computed once in f64 and travels into the uniform; only
  Proj/Warp measure per pixel. A dead straight probe behind the silhouette
  is replaced by the inverse one — otherwise the edge of the identity map lost
  byte-exactness.
- Tap ops (`TapOp { after_prim, kind }`, `src/libs/kt-fx/src/geom.rs`)
  are applied to the value of the subtap after bilinear, before the box average; the grain of
  Noise and the coordinate of Vignette are taken from ITS OWN stage (`stage_w/h`):
  the vignette before the zoom darkens the stage, the zoom cuts the corners — this is the contract, not
  a defect. Only INTERNAL point-wise ops are absorbed; leading/trailing ones are
  barriers, so that the bytes of K=1 chains stand.
- `res_scale` in the barrier kernels (`src/libs/kt-fx/src/video.rs`,
  `apply_barrier`) is an internal parameter, not user-facing and not in the
  format; K multiplies the derived quantities after the clamp. VHS takes the line
  context from the logical line y/K; Noise — the cell size·K (the pattern is bitwise
  equal to 1×); Halftone — the whole pattern in logical coordinates.
- Sharpen (`src/libs/kt-fx/src/video.rs`): `radius ≥ 2` is the minimum of the spec,
  because step 1 gives a base equal to the source, and a zero effect.
- Pixelate — an integer copy of the centre of the cell C = size·K, parity EXACT;
  DropShadow — offset in integer px ×K, an input without alpha is passthrough on both
  paths, and when the GPU alpha is unknown the formula degenerates to identity at 255
  (the early cut-off is an optimisation, not a different result);
  RadialBlur — exactly 16 taps on both backends (`src/libs/kt-fx/src/video.rs`).
- Pan3d (`pan3d_forward`, `src/libs/kt-fx/src/geom.rs`): the semantics of the world are frozen by the format; t.z ≤ 0 and uv outside [0,1]² — transparency, |det| ≈ 0 — a
  transparent layer. CornerPin builds the homography in closed form and puts it into the
  existing Proj; its arm does NOT inherit `let Some(c3) = cam3d else
  continue` — the camera is not needed. Kaleidoscope — a triangular wave without
  int-modulo: floor is identical in f64 and f32.
- The key of CPU memoisation of post-FX (`postfx_key_hash`,
  `src/libs/kt-engine/src/video.rs`) contains the resolved camera: it is chosen per frame, and the static hash of the chain does not see it.
- `round()` in WGSL rounds halves to even, in Rust — away from zero: the parameter is
  quantised once (×1024) and then computed in integers on both paths
  (`src/libs/kt-fx/src/video.rs`, VHS). A kernel that edits the frame
  in place must write ALL channels — VHS did not touch green outside the scan line, and the mirrors diverged.
- SIMD (`src/libs/kt-fx/src/video_simd.rs`): forbidden are FMA,
  reassociation, rcp/rsqrt, f32 instead of f64, `_mm256_round_pd(NEAREST)`
  instead of emulating half-away; `/255` — the magic `(x*0x8080_8081)>>39` (the common
  formula is wrong at 255³). The usefulness threshold is 1.3×, below it — scalar.
- Golden loop `GOLDEN_ALL` (`src/libs/kt-fx/tests/video_fx.rs`, t328):
  a non-geo non-point-wise kind is run through `apply_barrier` — a forgotten arm
  is caught by a debug panic; `drop_shadow` on an opaque test frame is an
  identity hash, and that is the passthrough contract.
- `render_fx_thumb` (`src/libs/kt-fx/src/video.rs`): `in_scale` is always 1 —
  the step means "the frame is larger than the logic"; for a thumbnail it is the reverse; to substitute a step is to ask the plan for a non-existent detail reserve.
  `test_pattern` there is a reference, not a decoration: an edit changes the icons of all
  kinds at once.
- For an f32 parameter the even ceiling of the spec after `set_param`
  (`src/libs/kt-model/src/project.rs`) turns out to be OUTSIDE the spec: the clamp is in f64,
  the write into f32 rounds up (0.05 → 0.05000000074). The "Glitch" variant
  is pushed back by 0.045; t543 (`src/apps/kt-app/src/fx_registry.rs`) is deliberately strict.
- The cell recipe (`recipe_hash`, `src/apps/kt-app/src/fx_thumbs.rs`) is xxh3 over the `Debug` of the chain, not serde: half of the fields are under
  `skip_serializing_if`, and a new field with a default would drop out of the key.
  The key remembers `ThumbKey`, which does not depend on the generator's parameters —
  therefore `invalidate_media` sits next to `retune_media` of the thumbnail service.
- The picker (`fx_picker_with_head`, `src/apps/kt-app/src/fx_registry.rs`):
  `CloseOnClickOutside` is mandatory; the guard `ui.is_rect_visible` before
  a cell — otherwise one opening ordered 160 thumbnails, and an invisible cell
  caught a click into the timeline. A composite accessible name is concatenated inside
  `widget_info` — zero allocations without accessibility.
- The moment of the strip (`src/apps/kt-app/src/fx_registry.rs`,
  `src/apps/kt-app/src/thumbs.rs::material_at`): it is frozen only during
  playback; `set_busy(playing || export)` makes the worker sleep 25 ms between
  renders; the redraw gate is on `pending()`, not on "the picker is open",
  otherwise an open menu keeps 60 fps while idle.
- The strength axis (`axis_at`, `src/apps/kt-app/src/fx_registry.rs`): counted from the
  centre of the cell by absolute position, not by accumulating `drag_delta`
  (it drifts on skipped frames); on the release frame `dragged()` is already
  false — `drag_stopped()` is read. The quantisation is not a decoration: each
  position is its own recipe and its own render. `FxInstance::lerp`
  (`src/libs/kt-model/src/project.rs`) switches the non-numeric exactly at the
  midpoint.
- The hint of the axis has no arrow "→": the glyph U+2192 is absent from every font of the
  program, substituting a "similar symbol" is forbidden (`src/apps/kt-app/src/font_tests.rs`, t100).

## Deferred

- AVX2 of the fused geo pass and SIMD of the new kernels — by measurement and the 1.3× rule
  (CPU is the reference and fallback, the product computes on GPU).
- The tolerance class `FrameTol::WARP` — introduced ×2 from the measurement, if the warp-hard
  case t329 fails on some backend; tuning GEOM is forbidden.
- Coring in Sharpen — on complaint; a directional blur — as the RadialBlur mode.
- The "key source" field of an effect (a shared mask for two effects, Outside)
  — the only value of the graph that can be taken without a DAG.
- The "flapping" of K on the frame where the 1 + 1/64 threshold is crossed during zoom automation
  — the size of the jump is limited by the tolerance t303, there is no separate decision.

## D3D12 and WARP (windows-build, 2026-10-26)

- **FXC** (wgpu's D3D12 shader compiler on Windows) rejects a write through a dynamic vector
  index (`v[i] = …`, "not natively addressable") when it cannot unroll the loop; greenscreen,
  noise, composite (`blend_over`) and sharpen_add were rewritten with `select`/vector arithmetic,
  same per-channel math (parity stays byte-exact). Arrays with dynamic indices are fine.
- **That failure is an INTERNAL wgpu error**: with only a validation scope it reached the default
  handler and panicked — a crash instead of the CPU fallback (invariant 7). `GpuFxEngine::new`
  pushes an internal scope too.
- **WARP is not a GPU for the engine** (`GpuInitError::Unsupported`): on the GPU-less
  windows-latest runner the passes ran for minutes and died inside it; a machine with only WARP
  renders effects on the CPU. `KT_GPU_ALLOW_WARP=1` lets it through for experiments.
- The GPU path on real Windows hardware is still a manual check (no GPU on the CI runner).

## The catch-up waves and their rank (effects-transitions-catchup, archived 2026-10-30)

Moved here from the archived change's design (its task 3.2); `t979`/`t981`/`t982`
(`src/apps/kt-cli/tests/fx_catalogue.rs`) read these two sections.

### D2. The ranked waves
Classes: G = geo (closed primitives), P = point-wise (tap), B = barrier (own pass), V = variant or
preset over an existing kind (no new kernel), A = audio node. Families are `plugin-api-stage1` D6
crates.

**W1 — Lens and camera** (`src/plugins/fx-video-distort`, `src/plugins/fx-video-color`,
`src/plugins/fx-video-stylize`; capability `video-fx`; depends on F-FX-002, F-FX-001, F-FX-008;
opened as the change fx-lens-and-camera):
- `lens_housing` (P): the dark circular housing and soft corners of a fisheye, measured in the
  coordinates of its own stage like `vignette`; pairs with `lens_distort` in a factory preset
  "Fisheye lens".
- `lens_dirt` (B): highlights extracted with `glow`'s threshold, multiplied by a procedural dirt
  texture (seeded noise pinned to the stage grid, as `noise` pins grain), added back — invisible on
  dark frames, as real dirt is (F-FX-007, trick 3).
- `lens_drops` (G): refraction by drops is an output→input displacement, i.e. invertible by
  construction — a new `drops` MODE of the Warp primitive (a core edit of `geom.rs` +
  `geom_fused.wgsl`, the one core change of the wave), seeded drop positions and radii.
- `lens_flare` (B): ghosts along the line through a light position and the frame centre; the
  position is a parameter (animatable), not detected.
- Camera shake and zoom punch (V): factory chain presets on `geometry` curves with zigzag segments
  and eased keys ("Zoom Shake", "Handheld"; "Punch in" is already a factory preset).
- (The live re-check of 2026-10-30, F-FX-008, moved `lens_dirt` and `lens_flare` next to `glow` in
  `fx-video-stylize`: a family crate cannot borrow another family's threshold code.)

**W2 — Glitch, film and soft looks** (`src/plugins/fx-video-stylize`, `src/plugins/fx-video-blur`;
`video-fx`; depends on F-FX-003, F-CLR-007):
- `glitch_blocks` (B): block displacement and per-channel offset, a pure function of `burst_index`
  and a seed.
- `film_damage` (B): scratches and dust specks; `gate_weave` (G): a per-frame affine jitter from the
  burst index; `halation` (B): highlights blurred and tinted, the `glow` pattern.
- `light_leak` (P): moving procedural light blobs, a pure function of `u` — the effect form of the
  existing `light_leaks` transition.
- `lens_blur` (B): a disc (bokeh) kernel with highlight weighting, under the K× rule.
- A directional mode of `radial_blur`. Revision: a directional blur returns as a MODE of
  `radial_blur`, not as a kind — the video-fx "Deferred" line already names this form, and the
  rejection of a separate kind stands.
- Sepia, "Movie Grain", "Cinematic" (V): variants of `duotone`, `noise`, `color_grade`. Revision:
  sepia and invert stay variants of existing kinds, as the video-fx rejection of "sepia/invert as
  separate kinds" requires — no new kind is created for them.

**W5 — Transitions catch-up** (`src/plugins/transitions-basic`, `src/plugins/transitions-styled`;
capability `transitions`; depends on F-CMP-002):
- `luma` with a user image as the matte (the passport already has a media TYPE); more `iris` shapes
  (heart, star, hexagon — appended at the end of the shape list); warp transitions (`lens_warp`,
  `ripple_warp`, `twirl_warp`) on the same uniform road as the volume kinds; a motion-blur amount on
  `push`/`slide` whose default 0 gives the former bytes.

**W3 — Text animation library** (`src/plugins/generators-title`; capability `generators`; depends on
F-TXT-006, F-TL-012):
- In / Out / Loop as three preset slots on the title (curve presets over the title's passport, the
  R.53 "presets set everything" form); per-word targets for the owner's "blur on one word of a
  ticker". The first task of that change is an investigation: a per-span style inside the title
  versus a word-box mask (the second waits for F-MSK-001).

**W7 — Voice presets** (`src/plugins/fx-audio-modulation`; capability `audio-fx`; depends on
F-AUD-010, F-AUT-004):
- Presets over existing ids: telephone (`filter` band-pass + `distortion`), megaphone (`filter` +
  `distortion` + `eq`), radio (`filter` + `bitcrusher`), chipmunk / deep (`pitch_shift`), small hall
  (`delay` + `eq`).
- One new node: `ring_mod` (A, a carrier frequency and mix; no state beyond the carrier phase,
  which is a function of the clip position as the LFO rule requires) for "robot".

**W4 — Speed-ramp presets and beat sync** (no new kernel: the presets live in the factory preset
file, the beat analysis is a background job of the program; capabilities `automation` and
`audio-fx`; depends on F-SPD-002, F-AUT-008):
- Rate-curve presets for `slowed_reverb`: Montage, Hero, Bullet, Jump Cut, Flash In, Flash Out
  (signed rate and freeze, R.57, make all six expressible).
- Beat markers from an offline analysis job (the loudness pattern: background, cancellable, result in
  the sidecar), then "snap the ramp to the beats".
- Audio-reactive zoom: a link (F-AUT-008) from an analysis envelope to `geometry` scale.
- Jag edit: a rate preset plus frame interpolation (F-SPD-003).

**W6 — Temporal and relief** (`src/plugins/fx-video-stylize`, `src/plugins/fx-video-distort`;
capabilities `video-fx` and `plugins`; depends on F-FX-005, F-CMP-003):
- `echo` / `trails` and the owner's "buffer + blend levels": a NEW plugin declaration — a temporal
  window of N past INPUT frames (pre-FX frames at t−1 … t−N from the cache, invariant 4) — so the
  kernel stays a pure function and the post-FX memo stays honest. This extends `plugin-api-stage1`'s
  refusal table and is designed in that wave's change.
- `droste` (G): the homothety / recursive zoom as a log-polar `droste` MODE of the Warp primitive
  (core edit, like W1's drops).
- `relief` (B): normals from luminance and one light — bump mapping.

**W8 — Primary colour: lift / gamma / gain wheels** (`src/plugins/fx-video-color`;
capabilities `video-fx`, `plugins` and `ui-controls`; depends on F-CLR-007, F-CLR-001; opened as
the change color-wheels):
- `color_wheels` (B): Lift, Gamma, Gain and Offset — twelve balance rows and four level rows over
  passport numbers, computed in scene-linear light and applied as ONE pass through a 1D table the
  kernel builds in f64 (the table slot this wave adds to the plugin API, designed in its change);
  the face is a puck and a ring over the same rows.

**W9 — Primary colour: curves** (`src/plugins/fx-video-color`;
capabilities `video-fx`, `plugins` and `ui-controls`; depends on F-CLR-002, F-CLR-001; opened as
the change color-curves):
- `color_curves` (B): Luma, R, G and B curves and the five by-attribute curves as ONE pass through one
  1D table of 768 rows the kernel builds from the curve rows — the table slot of W8; a curve is a row of
  the passport (a new passport type), edited by one curve editor over the keyframe graph's point gestures.

### D3. The rank
W1 first: it is the owner's own FX item 1, and four kernels plus presets cover the lens group that
we lack entirely. W2 next: the most CapCut tabs (Retro, Glitch, Cinematic, Blur) for six kernels. W5:
transitions are half of the complaint, and the gap is short because R.51 already took the trend set.
W3 is ranked after them only because it starts with an investigation; it is the owner's complaint F2
("the text generator is poor") and may be pulled forward on his word. W7 is cheap but audio was not
the complaint. W4 waits for the analysis subsystem; W6 for an API extension.
W8 stands after them by number only: it was appended on 2026-12-22 because a new kind arrives
through a wave, and its order comes from the owner's decision of 2026-12-21 — the cards of priority
A open as changes (F-CLR-001).

## The VHS tape simulation (vhs-tape-simulation, archived 2026-11-01)

The owner (kkt-26.11.01 V1) asked for a REAL VHS — a tape written and read back — beside the
imitation `vhs`, and then for the physics over the interface. The physical chain and its numbers
are in `docs/features/fx/simulate/vhs-tape-simulation.md`; the full decision record is the archived
change `openspec/changes/archive/2026-11-01-vhs-tape-simulation/design.md`. What a later editor of
`src/plugins/fx-video-tape` must know:

- **The grid is the STANDARD's, the whole line at 4 fsc** (PAL 1135×576, NTSC 910×480), never the
  frame's: the frame enters by the host's resample and leaves by a bilinear read. Tying the grid to
  the frame would make the physics depend on the preview size. The blanking before the active line
  is as long as a real one (10.4 µs) because the de-emphasis reaches 7 µs back — a 2.9 µs margin
  smeared the line-start transient 4 % into the picture (t1180).
- **The look is a consequence, so the tests are consequences** (t1180–t1192): the FM round trip,
  the colour-under bandwidth, a clogged head's every other field, the bar the tracking moves by the
  geometry's amount, the azimuth sinc and the comb, LP noisier and not softer, the recorder's
  defect surviving a clean player, the TBC, the DOC. A change that keeps the picture "looking VHS"
  and breaks one of these is a regression.
- **Saturation acts in band** (a₁ and the bias gain), never as a memoryless curve on the grid: the
  carrier's harmonics alias at 4 fsc and leave a deterministic error that hid a 2 dB physical
  difference (t1189).
- **Channel taps are exact bin integrals** of Lorentzian ⊗ box; a sub-sampled quadrature gave a
  gap narrower than a sample a DC gain of 1.35 (t1184).
- **One text per stage, mirrored**: `sim.rs`/`deck.rs`/`sig.rs` and `wgsl/*.wgsl` in the same
  commit; our own f32 sine/atan2 on both sides (WGSL's are vendor-accurate only); the fixed filters
  pasted into the WGSL from the CPU's f32 values. The GPU class is `FrameTol::SIGNAL` (t1186).
- Deferred: the linear/HiFi audio tracks (an audio effect), nonlinear emphasis, S-VHS, SECAM, the
  AVX2 twin of the stage FIRs (optional by the contract; threads carry the CPU path now).

## The datamosh is a codec, not a look (datamosh-codec-path, archived 2026-11-01)

The owner asked for "a real motion-compression path we can break carefully with parameters" and
answered (p.4) that a real effect is first its physics. A datamosh is what a motion-compensated
DECODER makes of a broken stream, so `datamosh` (`src/plugins/fx-video-codec`) runs its own block
codec: Y'CbCr 4:2:0 planes at an encoded height of its own, 16×16/8×8 block matching (candidates,
a diamond, a ±1 refinement, total tie order), a CLOSED prediction loop (the encoder predicts from
its own reconstruction, so an intact stream errs by one quantisation step per frame, t1235), an
8×8 DCT residual with the H.264 step law, a GOP with I-frames at the stream start, the cut and every
`gop` frames (0 — only at the cut and on a reset). The breakages change what the decoder is told —
drop I-frames, repeat a packet (bloom), freeze the reference, transform or transplant vectors, lose
residual or whole blocks — and nothing else; they are GATES and quantities drawn by curves, so a
person turns the mosh on and off and resets it with a key on the beat (the owner on the first build:
"no curves … no way to reset … GOP limited to 60 for some reason"). Full text: the archived change's design.md D1–D8; the reconnaissance: F-FX-011.

- **Why an effect on the incoming event, not a transition:** a transition sees two pictures at ONE
  moment and needs an overlap; the classic mosh happens at a hard cut and needs both STREAMS. The
  stream may start in the event before (`before`), and the cut is an I-frame — what a real encoder's
  scene-cut detection puts there — so "drop the I-frame at the cut" is the Cut mosh preset.
- **Why the stage runs on the CPU in the plan's common code (D4):** the codec is a serial loop with
  data-dependent search, and a mosh AMPLIFIES a one-LSB difference frame after frame; a GPU twin
  held to a tolerance would drift visibly. Both executors receive the decoded bytes as the layer's
  pre-FX frame, like frame blending; t329 excludes the kind, t1241 holds the bytes.
- **Why a replay with a memo, not a continued state (D3):** a renderer is rebuilt on every edit and
  preview, prefetch and export each have their own; a continued decoder would make bytes depend on
  what was rendered before. Frame N is the loop from its anchor; the memo (keyed by the source
  ADDRESSES and the per-frame rows of the chain, bounded) only skips work. A sliding history window
  was rejected: every frame would start its own chain and nothing could be reused. The intra refresh
  is a fixed grid of 600 frames from the anchor for the same reason.
- **Why the gates read curves per position, and the GOP does not:** a gate decides what the decoder
  is told AT a frame, so its curve is sampled at that frame's material position (`rows_at`) and the
  output stays a pure function of the curves. The GOP, the block, the search range, the encoded
  height and the frames before the cut shape the stream's structure; a curve on them would make the
  keyframe of N depend on its value at every earlier frame. A reset adds a keyframe without moving the
  GOP grid for the same reason.
- **A region of interest is a door, not a feature (design D9):** the stream contract carries a
  per-frame coverage region; the datamosh shows its broken stream inside and the intact one outside.
  A mask or an object detector (the owner: "faces, whole people") implements `region_ident` and
  `with_region` on the engine's stream layout; nothing else changes.
- **Measured (release, 360 lines):** encode 7.6 ms, broken decode 0.5 ms per frame; a cold seek
  through a 300-frame chain ≈ 2.4 s (600 at most, the refresh).
- **Not built:** a GOP strip in the panel (it would need the schedule's text a second time in
  kt-app); the stage on a reel or a track stage (skipped); a region SOURCE (masks, a detector).

## The mask rasterizer (shape-masks, 2026-11-01)

`kt_fx::mask::rasterize`: the inside is the nonzero winding at sample centres (a scanline over
crossings), the signed distance to the flattened outline is computed only in a band, the coverage is
a ramp of the distance (one pixel without feather, the feather centred on the contour as in After
Effects, the expansion moving the edge). A wide band is sampled on a coarser grid (step ≈ band/8)
and the distance interpolated: the distance field is 1-Lipschitz, and the cost stays O(perimeter)
instead of O(perimeter × feather²). Modes are the soft Boolean forms (OR, AND NOT, AND, XOR); AE's
Lighten/Darken were not taken — on a hard mask they equal Add/Intersect (F-MSK-001).

**One mask px is a project pixel of the reference frame's height** (`px_of`): the interface draws
with the source view as its reference, the engine with the decode raster; a feather in raster or
native pixels would differ between them, and between the preview at ¼ and the export.

The bytes depend only on IEEE-exact operations and the frozen math (the rotation), frozen by t1269.
The memo is keyed by the full Debug text of what decides the bytes (the owner's cache rule: keyed by
content, bounded, invisible to the bytes).

## The camera simulation (camera-isp-simulation, 2026-11-01)

`camera_isp` (`src/plugins/fx-video-camera`, F-FX-010) is a SIMULATION, not an imitation (the root
rule of 2026-11-01): the frame is unprocessed into a scene, a simulated lens and sensor film it, a
simulated ISP develops it. The archived change's design holds the chain step by step; what binds the
next editor:
- **Every defect has its correcting block** (the owner's review: "the paired block … you had to put
  into the fx"): distortion ↔ dewarp, lateral CA ↔ CA correction, vignetting ↔ LSC, colour shading ↔
  colour LSC, crosstalk ↔ CCM, Gr/Gb ↔ GEQ, blooming/clipping ↔ highlight and purple-fringe
  suppression, row/column noise ↔ the optical-black correction, dark current ↔ BLC, hot/dead ↔ DPC,
  shot/read ↔ raw NR by the noise model and YUV NR, demosaic false colour ↔ FCS, IR leak ↔ IR-cut and
  RGB-IR subtraction. A new defect comes with its block, or is not added (t1220 measures each pair).
- **The quantization points are the GPU's texture points** (Rgba8Uint): up to twelve passes,
  `Plan::passes` the one list and `Plan::uniforms` the one packing; the CPU (`cpu.rs`, f32) and the
  WGSL (`sNN_*.wgsl`) are edited as a pair, held by t1217 within `FrameTol::THRESHOLD`. Constants
  are literals that parse to the same f32 on both sides; a division the WGSL would round loosely is
  a multiply by a reciprocal the CPU computed.
- **Noise is integer hashes of the SENSOR pixel** (Irwin–Hall(4), the Poisson inverse CDF below 12
  e⁻): the same bits on every device; the fixed pattern is seeded by the sensor seed, the temporal
  noise by the timeline position (t1216).
- **K× magnifies the sensor**: the sensor has the logical frame's grid; a sub-pixel sample (OLPF,
  distortion, CA) legitimately resolves a finer K× frame.
- **The camera films only the scene it has; its ISP reads only the sensor** (camera-isp-edges,
  2026-11-03). The frame is the whole recorded world: the lens's focal length is fitted so that its
  field, after distortion and lateral CA in every channel, is the largest inside the frame
  (`lens_fit` = (1 + max(k m², k))(1 + |ca|), m² the long edges' midpoint); the ISP's dewarp/CA
  correction crops its output to what the sensor covers (`isp_crop` = (1 + min(k m², k))(1 − |ca|)),
  as a phone crops the margin its correction cannot fill. Before, both read past the edge and
  clamped: "Phone at night"'s calibrated pincushion dewarp smeared ≈ 44 px of edge texel along a
  1080p frame's long edges, a barrel lens smeared the corners at the optics stage. Correcting
  distortion therefore costs field (crop/fit; t1220 compares at that magnification). Rejected:
  clamping, black, a mirror (each invents a world), the "diagonal preserved" normalisation (a
  pincushion still overshoots the long edges), a sensor margin (frame-sized planes in both
  executors). The archived change's design holds the derivation; t1430 guards it.
- **Not here — the temporal stages**: 3DNR with its trails, rolling shutter and flicker need the
  slot's previous OUTPUT; the stream class is a CPU-only source stage, so they are the change
  `temporal-barrier-3dnr` (a temporal-barrier contract, GPU and CPU).

## The datamosh's schedule compiled once, packed jobs (stream-layout-per-build, archived 2026-11-09)

- **What hurt:** every question of the host (`needs` per frame of the prefetch's 2 s window, `held`,
  `key`, `render`) built a schedule and two maps and walked the dependency chain back reading the curves
  at each node; the audio half did the same per 1024-sample frame; the jobs moved a 32-bit word per
  8- or 16-bit sample, and the source's colour conversion ran per pixel on the prefetch thread
  (found-defects 135, 144; the engine audit's mechanisms M2, M7).
- **Decision:** `mosh::Plan` — per-position forward recurrences (rows, node, dependency, chain index
  from the anchor, the clean and broken keys) filled once up to the furthest position asked; the host
  keeps one per stage, build and stream size (`StreamLayout::plan_cell`), the audio half one per rows,
  curves and placement. The same values as the walk, pinned from it (t2270, t2272). Packed residual
  (16-bit pairs) and pictures (bytes); the source's conversion is the encoder job's first step
  (`convert.wgsl`); an advance produces no picture (`StreamKernel::advance`).
- **Revision — chains past 8192 frames:** the walk cut the chain there and counted the refresh grid
  from the cut, an anchor that moved every frame; the plan counts from the true anchor.
- **Rejected — the output's conversion on the device:** a job of its own waited behind the frame's
  other passes (a stage run 1.65 → 9.8 ms on llvmpipe in the real player); one picture per shown frame
  converts on the CPU in about a millisecond.
- **Measured** (release, the owner's region at 720 lines, same load): the stage's thread 10.4–17.2 →
  4.3–4.4 ms a frame; readback 18.3 → 6.2 MB a frame; the window question 12–20 → 2.2–3.6 ms.

## Camera ISP's sensor grid behind K× (local-cost-queue, archived 2026-11-10)

- **What hurt** (found-defects 136): every pass after the unprocessing computes per SENSOR pixel and
  reads its input at the block's top-left texel, so behind a K× barrier a block's K² fragments computed
  one value K² times — 388.8 ms of a 415.7 ms frame at K = 2 on llvmpipe.
- **Decision:** at K > 1 those passes are `Node::PassAt` at ⌈frame/K⌉; only the last pass (and the
  unprocessing, the frame's own grid) render at the frame's size. Two bits of the flags word (6: the
  input is on the sensor grid, 7: the output is) tell a pass its grids; `at` reads texel (sx, sy) of a
  sensor-sized input; a sensor-grid fragment takes its alpha at its block's top-left frame pixel, the
  texel the old form's next pass read. Integer addressing only, so the bytes are the old form's (t2310,
  EXACT on the device, K 2–4, every preset and layout); `cpu::with_general` builds the old graph.
  Measured: camera passes 388.8 → 120.7 ms (`kt-cli pass-cost --fx camera_isp --k 2`, release).
- **Rejected — radial blur's spin by a table** (found-defects 137): its 32 `sin`/`cos` a pixel are 4 of
  the pass's 26 ms at 1080p (zoom mode, the same loads and no trig: 22.4 ms). A table made on the device
  kept the bytes and cost more (two loads a tap: 27.8 ms); a table from the CPU cannot keep them (the
  device's `sin` is not the frozen one). Measure what a computation is of its pass before tabling it.

## The datamosh's history walks on the device in batches (stream-history-on-device, archived 2026-11-10)

- **What hurt:** one thread advanced the history position by position as two compute jobs, each a
  submit, a blocking wait and a readback: in the owner's trace (kkt-26.11.10 J2/J3) 46 ms of round
  trip for 0.2 ms of device work, 7.5 positions/s playing, the device busy 12 % of the walk
  (found-defects 391); the walk from the chain's anchor was evicted and walked again (1413 positions
  computed, 618 distinct, row 394).
- **Decision:** `walk.rs` replays `mosh::broken`'s algorithm symbolically into a `codec::Batch`: the
  clean encoder, the vector edit, the residual drop and the decoder are steps of ONE job over buffers
  kept on the device; a buffer a step wrote is handed out again once no live value reads it (an upload
  or a read never is: `write_buffer` lands before the submission, reads are copied at its end). A batch
  closes at 32 positions, 192 MB of buffers, a missing frame, a stop or the host's view. What comes
  back: the frame asked, positions at or after `StreamLayout::shown_from`, every 16th position as a
  pinned checkpoint (the reference and the clean encoder's reconstruction), the resume state.
- **The vector edit stays exact:** WGSL has no portable f64, so the CPU tables `mosh::transform` for all
  129² vectors the search can give and the device looks them up; loss is `lowbias32` in integers with
  `h < ⌈loss·2³²⌉` (t2352). The per-position walk is kept as `render_reference` (t2350).
- **Rejected — resident buffers across jobs** (handles in the compute door): every batch ends with one
  wait anyway; the continuation state is a plane set (row 401).
- **Measured** (release, llvmpipe): the owner's region 297 → 126 jobs, 57 → 27 ms a frame; a
  191-position walk 391 → 14 jobs, uploads 26 → 11 MB and readback 16 → 4.3 MB a frame, 49 → 53
  positions/s (device-bound on a software device, row 400); a re-walk after the LRU lost the history
  183 → 6 positions.

## Per-fragment constants (per-sample-costs, 2026-11-15)

- Camera ISP with defocus decodes its source's transfer from a 256×1 table pass (`s12_curve`) made by
  the same `decode` text (moved to `camera_common.wgsl`); EXACT against the per-tap form on llvmpipe
  (t2683); `cpu::with_general` keeps the per-tap graph. s00 at blur 4: 44 → 27 ms (BT.709, 1080p).
- The composite takes its two sides' sizes once a fragment (`take_dims`), in the transition branches.
- The transitions' `sin(π·k)`, spin's rotation and Camera ISP's per-frame scalars stay per pixel:
  replaced by constants they changed a 1080p frame by nothing measurable, and moving them to the CPU
  would move bytes.

## A sharp datamosh and a stream input that follows the layer (mosh-sharp, archived 2026-11-18)

kkt-26.11.18b U1/U2. The look of a low-`lines` mosh is the codec's DECISIONS (its coarse block grid,
vectors, dropped keyframes, which blocks it codes); the softness was only its picture's size.

- **The carrier** (`sharp` row, `mosh::carry_inter`, `walk.rs` `carrier_source`, `wgsl/carry.wgsl`,
  `wgsl/coded.wgsl`): the codec still encodes at `lines`; the broken decoder is replaced by a carrier
  that runs the same chain at the stream's input size. A pixel takes the codec block covering it (by
  the visible sizes), predicts by that block's applied vector scaled to the carrier, and where the
  block's residual (after the loss) is not empty in its plane adds `gain ×` the source's own
  difference `src_p − src_{p−1}(x + own')`. An intact chain is the source exactly (t2971); the
  quantiser acts through the skip decision. Rejected: a sharpening filter over the soft picture (an
  imitation), the codec at the carrier's size (another grid, the search cost), the codec's residual
  enlarged (soft again).
- **The input follows the layer** (`video_stream::stream_quality`, `StreamLayout::coded`): the host
  orders the stream — the decode and the slots in front — at the layer's size when the kernel carries
  (`StreamKernel::carried`), else at the codec's size but never above the layer's. The host names
  the codec's size in `coded()`; the kernel resamples (`codec::resample_rgba` = `wgsl/resample.wgsl`:
  a box down, bilinear up, the identity at equal sizes) when the two differ. Row 734: Camera ISP in
  front of a 720-line Datamosh no longer runs at 720 lines in a 360p preview. With `lines` at or
  below the project's height and `sharp` off the export's bytes are the former ones.
- **The class walked**: the second input's chain (same input size), the memo's want and the order
  (they ask `stream_quality`), VHS Tape and Camera ISP inside chains (already at the layer's decode
  size), generators and reel previews (their own sizes) — no other stage orders frames at a size of
  its own.
- The paired sound ignores `sharp` (a foreign row) and the carrier moves no node, so picture and
  sound break at the same positions (t2975).
- Preview and export decide from inputs resampled from different sizes: the same grid and breakages,
  vectors that may differ where the motion is ambiguous.

## Sharp for new instances; the input resized only for a front (mosh-sharp-default, 2026-11-18)

- `Decl::fresh` (kt-plugin-api): values a NEW instance takes over its passport's defaults; `PluginSlot::new`
  applies them, `from_value` does not, so a saved slot without the row reads the passport default and
  writes back the same text (t2977). Datamosh and its sound half declare `sharp` = 1 (owner, kkt-26.11.18b
  U7: "On for new instances"). A plugin that wants another default for new instances uses `fresh`, never the
  passport default, or every saved project changes its look.
- The carrier reads the source at `p` and `p−1`; the walk keeps the last source planes under
  `mosh::src_key` (live tier on the device, transient on the host) and `needs` names `p−1` only when the
  memo lacks it — else the steady state ordered the previous frame again (found-defects 761, t1248,
  t2259 red once `sharp` became the default).
- `stream_quality` takes the layer's size for a soft stream only when slots run in front of the stage
  (found-defects 762): measured on llvmpipe, a 112-position walk at 144 lines cost 0.68 s from 256×144 and
  0.87 s from 160×90 resampled (the resample's own dispatch and the convert after it, not its arithmetic
  — a loop-free shader changed nothing); t2044's short loop under a parallel run showed 57 frames
  instead of ~200. A sharp walk costs ~0.96 s there (row 763): the owner's default carries that cost.

## fx-center-on-preview (2026-11-19, v26.10 T10)

### D1. The selected slot's centre, in its own frame

The crosshair follows the selection of an effects window (`ChainSel::Fx(i)`, a raw slot index): one
effect's point at a time, as the masks edit one owner. The point is −1..1 across the frame the kernel
sees (`radial_blur.wgsl`: `cx = 0.5 + center_x / 2` of the pass's width). A slot before the Geometry
node works on the source, which the node places on the canvas; after it, on the canvas
(`ClipEvent::geometry_pos`). `maskctl::slot_frame_view` gives that map — the one the slot's masks use
(placed or plain `MaskSpace`), so the crosshair lands where the rays spread from.

### D2. One step, the field's rules

A drag takes a gesture token at its start and writes through `apply_coalesced`: one undo step. Only a
real change is written (input-without-work). A pair with a live curve gets a key at the playhead's
material moment (`clip_material_at`, `insert_key`) through `SetFxAuto`, as the field edits the curve
it shows (R.43 item 291); the base stays.

### D3. Where it is drawn

From the one place in `draw_preview` where the R.64 frame and the masks are, after the frame: egui
gives the pointer to the last registered interactor, so the crosshair wins over the frame's body. Not
while masks are edited (they own the picture) and not during playback (the frame's rule).

### D4. The pair on one row

`params_grid_bound` laid parameters two a row by position: Radial Blur's Amount took Center X's row
and Center Y fell to the next. An `_x` followed by its `_y` is now one row of its own; the rest stays
two a row. The node inside the chain strip is `fx-graph`'s and is not touched.

### Class walk

The mechanism: a point parameter set only by numbers, its halves apart. Checked:
- every effect passport: only Radial Blur has a centre pair today; Twirl, Lens Distort, Ripple,
  Kaleidoscope and Vignette fix their centre at the frame's middle in the kernel — a centre for them is
  a kernel and passport change (noted, not done);
- Drop Shadow's `offset_x`/`offset_y` (px) — a vector, not a point on the frame; its pair is now one
  row; dragging it on the preview is not asked for;
- generators' `plate_pad_x/_y`, `offset_x/_y`: one row by the same grid rule where the grid draws them;
- the Geometry node's position, anchor and rotation already have the R.64 frame;
- masks have their own on-preview editor (shape-masks).
