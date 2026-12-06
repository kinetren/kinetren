# Engine architecture (src/)

Status: a high-level overview map of the engine. Contracts and the reasons behind decisions are in the OpenSpec capabilities:

| capability | about |
|---|---|
| [`time-model`](../openspec/specs/time-model/spec.md) · [why](../openspec/specs/time-model/design.md) | 90 kHz ticks, bursts, grids |
| [`transport`](../openspec/specs/transport/spec.md) · [why](../openspec/specs/transport/design.md) | clock, signed speed, loop |
| [`audio-render`](../openspec/specs/audio-render/spec.md) · [why](../openspec/specs/audio-render/design.md) | audio engine, FX state, mix, PDC, LUFS |
| [`video-plan`](../openspec/specs/video-plan/spec.md) · [why](../openspec/specs/video-plan/design.md) | one composition code, decode scale step, one GPU executor |
| [`video-fx`](../openspec/specs/video-fx/spec.md) · [why](../openspec/specs/video-fx/design.md) | video effects registry, chain plan, picker |
| [`audio-fx`](../openspec/specs/audio-fx/spec.md) · [why](../openspec/specs/audio-fx/design.md) | audio node registry |
| [`transitions`](../openspec/specs/transitions/spec.md) · [why](../openspec/specs/transitions/design.md) | 33 kinds, overlap, inversion |
| [`automation`](../openspec/specs/automation/spec.md) · [why](../openspec/specs/automation/design.md) | properties, passport, curves, presets |
| [`morpher`](../openspec/specs/morpher/spec.md) · [why](../openspec/specs/morpher/design.md) | morpher layers, cutting, patches |
| [`compositions`](../openspec/specs/compositions/spec.md) · [why](../openspec/specs/compositions/design.md) | nested reels, the laws E/G, public parameters |
| [`generators`](../openspec/specs/generators/spec.md) · [why](../openspec/specs/generators/design.md) | generators and titles |
| [`media-index`](../openspec/specs/media-index/spec.md) · [why](../openspec/specs/media-index/design.md) | sources, decode, queue, sidecar, FFmpeg dlopen |
| [`export`](../openspec/specs/export/spec.md) · [why](../openspec/specs/export/design.md) | in-process export, golden tests, kt-cli |
| [`project-format`](../openspec/specs/project-format/spec.md) · [why](../openspec/specs/project-format/design.md) | project file `.kt` (own format, git), OTIO interchange doors (import/export), versions, passthrough |
| [`durability`](../openspec/specs/durability/spec.md) · [why](../openspec/specs/durability/design.md) | autosave, recovery, finish.sh, live scenarios |
| [`ui-timeline`](../openspec/specs/ui-timeline/spec.md) · [why](../openspec/specs/ui-timeline/design.md) | layout, repaint, i18n, gestures |
| [`ui-reach`](../openspec/specs/ui-reach/spec.md) · [why](../openspec/specs/ui-reach/design.md) | "there are no dead ends", right click |
| [`plugins`](../openspec/specs/plugins/spec.md) · [why](../openspec/specs/plugins/design.md) | the plugin contract and registry, family crates, ids as file tags, leaf rebuild |

## Crates and the plugin layer

```
 kt-time ◄── kt-plugin-api ◄── src/plugins/<family> ◄── kt-plugins-builtin ◄── kt-app, kt-cli
                    ▲                                    (the closed list)       (call install())
                    └── kt-model, kt-fx, kt-media, kt-engine, kt-gpu
                        (PluginSlot: id + passport values; Registry::get(family, id))
```

- **The core** (kt-time, kt-model, kt-fx, kt-media, kt-cache, kt-engine, kt-gpu, kt-otio, kt-text)
  never depends on a plugin crate or the assembler; the five that run kinds (kt-model, kt-fx,
  kt-media, kt-engine, kt-gpu) depend on `kt-plugin-api` (itself on kt-time and serde) and reach
  a kind through the registry (`Registry::get(family, id)`), so a model, an engine and a GPU executor know only the
  contract. The dependency rule is checked by t975 (`kt-cli/tests/plugin_graph.rs`).
- **A plugin crate** is one family (`fx-audio-*`, `fx-video-*`, `transitions-*`, `generators-*`)
  and depends only on the API crate and a declared closed list. Its id is the kind's file tag, so a
  `.kt` reads the same text before and after a kind moved (t973, t1048).
- **The assembler** `kt-plugins-builtin` holds the closed list of built-in ids (the golden and
  parameterized tests iterate exactly it) and `install()`; kt-app and kt-cli call it at start, a
  core crate's tests take it as a dev-dependency. An edit of a plugin kernel therefore rebuilds the
  family, the assembler and the two binaries plus test targets — no core library (t977,
  `scripts/plugin-rebuild-check.py check`, `finish.sh --rebuild-check`).
- **Still core:** the Geometry node, CamMotion, LayerMix, the crossfade and the title (its rows
  are text, a font family and a layer order; its presets and R.53–R.58 migration live in kt-model).
- **A barrier plugin** (`plugin-api-barriers`) gives a kernel and a GPU pass graph. The graph is
  built from the host's nodes (`Resample`, `Premul`, `Save`) and its own fragment passes. The K×
  rule stays the planner's.

## Vendored dependencies

- **`src/vendor/eframe`: eframe 0.36.1 with one patch** (found-defects 847, `[patch.crates-io]` in `src/Cargo.toml`). A
  frame that only a pointer move started, or egui's empty frame right after one, is not painted when its tessellated
  output, textures, size, scale and clear colour equal the frame painted before; everything else paints as upstream.
  A texture the app draws into itself calls `eframe::still_frame::touch()` when it holds a new picture. The patch is
  `src/vendor/eframe/KINETREN.patch`, the rules (re-apply or drop on every eframe upgrade, eframe moves only with wgpu)
  are in `src/vendor/eframe/KINETREN.md`; the other egui crates are the published ones.

## Flows and ownership

```
 cpal callback ◄── SPSC ring (rtrb, 2–4 bursts) ── audio-render thread ──► RenderGraph ──get──► BurstCache
      │ counter of consumed frames                      ▲ owns FxStateStore                     ▲ insert
      ▼                                                  │                                          │
  Transport (atomics: playhead, state, epoch) ◄──────────┘                     MediaWorker threads ×N (each owns its own FfmpegSource)
      ▲    ▲                                                                              ▲
 UI thread (egui): drawing, video requests, model edits ──► Prefetch thread ─────────────┘
                                                              Index worker (peak pyramid, thumbnails) — a separate short-lived FfmpegSource
```

Ownership rules:
- `FfmpegSource` belongs exclusively to its `MediaWorker`; clients communicate only through requests (`DecodeRequest {key, prio, generation}`) via a priority queue. Priorities: `Playback > NearPrefetch > FarPrefetch > Thumbnail`; at equal priority, the request closer to the decoder cursor goes first (this excludes ping-pong seeks). A transport seek bumps the generation, and stale requests are dropped.
- `FxStateStore` (HashMap<(ClipId, FxSlot), Box<dyn AudioFx>>) belongs only to the audio-render thread. No locks.
- `BurstCache` is shared, but it is the only shared structure (internal mutex/sharding). Key: `(source_id, kind{Audio | Video{quality}}, idx)`. Coverage is an interval set, maintained on insert/evict, and is exposed to the UI as a list of ranges.
- `Transport` is made of atomics; the playhead is advanced only by the audio-render thread, by exactly the number of frames consumed by the callback.

## Data flow

Playback: UI/transport → RenderGraph pulls by playhead → BurstCache (hit) or MediaWorker (miss, but playback does not wait: silence or last frame + underrun flag) → per-clip FX (with state from FxStateStore) → mix (equal-power crossfade for 2 overlapping clips on one track, 1/N for 3+; gain per clip) → SPSC → cpal. Video: the UI thread requests a frame by playhead on the fps grid, the compositor does alpha-over by z (track index), egui texture (double buffer).

Export: the same RenderGraph, clock = "as ready", Quality = project resolution; RGBA frames and f32 audio go into `kt-ffmpeg::Muxer` (libavformat/libavcodec of the system FFmpeg), which encodes and muxes mp4 on the fly. No external processes, no intermediate files.

Prefetch: an idempotent cycle — wanted keys (playhead lookahead ~2 s, visible range, head of the loop region pinned in the cache) minus coverage() → submit. There is no state between ticks.

## The cache folder (`<project folder>/kinetren-cache/`)

One folder per project folder holds everything that can be computed again: the media index by content,
the reel previews by content, the preview's final frames as video segments. Entries are single files under
a checked header, written in a cycle inside the folder's room; layout and rules — `docs/media-index.md`,
capability `media-index`. Deleting it costs time, never work.

## Audio FX

- Trait: `set_params` (smoothing by one-pole ~20 ms, does not touch buffers), `process` (f32 48k/2ch in/out), `tail() -> Tick`, `reset()` (only on seek).
- slowedreverb = rubato `SincFixedOut` (varispeed, fractional fixed-point source cursor — bursts are neither skipped nor duplicated) + freeverb (8 comb + 4 allpass per channel).
- Tails: the active audio window of a clip is extended by Σ tail of the chain — the reverb rings out past the clip's boundary.
- Seek: reset of all FX + pre-roll `max(tail, 100 ms)` discarded → deterministic warm-up.
- Post-FX audio is not cached (FX is cheaper than decode by orders of magnitude; the cache holds pre-FX). Video post-FX is the exception (R.7 item 2): a chain of 4 effects costs tens of ms per frame, so post-FX frames are memoized under a separate kind of kt-cache (`PostFxVideo{quality, fx_hash}`, idx = timeline tick) — this kind is invisible to coverage bars, prefetch and pinning (requests are kind-exact), and the truth about coverage remains pre-FX.

## Key decisions and "why it is so"

| Decision | Why |
|---|---|
| 90 kHz ticks | divisible by 24/25/30/60 fps and by the step of 1920 ticks of an audio burst; a legacy of the old engine, which worked well |
| f32 48k/2ch everywhere | one coordinate system for FX/mix; sources are converted at the decode boundary (swr) |
| Cache pre-FX; video post-FX — a memoization kind | audio FX ≪ 1 ms/burst — not cached; a video chain is tens of ms/frame, so it is cached under a key with fx_hash (invalidation is structural: a different hash = a different key), coverage is still computed ONLY from pre-FX |
| wgpu GPU compositing (R.29, concatenation R.44, the CPU composite deleted by compute-kernels-render; before that — CPU in v1) | One composition code: `VideoRenderer::frame_plan` decides layers/weights, and one executor runs it. GPU (kt-gpu: fragment WGSL passes over Rgba8Uint, integer compositing, bilinear by hand), held to stored frames of the last CPU composite (`src/libs/kt-gpu/references/`, within the `FrameTol` tolerances): in the preview on the eframe device, with the picture staying on the device, and in export on headless devices per job, several on a software adapter (a GPU error = an export error). No device: the preview has no picture and says so, an export refuses. Consecutive geometric FX (Pan/CamMotion/Mirror/EventGrid/Pan3d) are fused into ONE pass of inverse mappings (transform concatenation, `kt-fx::geom`, items 307–309): no intermediate rasterizations and no 8-bit quantizations, supersampling by the Jacobian at minification; non-local FX and LayerMix are barriers. Pan3d — an inverse 3×3 homography of the fused pass. llvmpipe/lavapipe = "GPU is present" |
| Export in-process via libav* of the system FFmpeg | no dependence on an external binary; the system's hardware encoders are available (nvenc/vaapi/qsv); zero temp files |
| No tokio | a pull engine on dedicated threads with queues; async gives nothing |
| kt-ffmpeg is locked behind the MediaSource trait | changing the FFmpeg major or the backend does not touch the rest of the code |

## Properties, automation, compositions, plugins

The property model (passport + value + source), zero cost when unused, who resolves curves, public parameters of a composition, and physics as a function — are in `openspec/specs/automation/design.md` and `openspec/specs/compositions/design.md`. The plugin contract (the manifest, the kernels of each family, the registry, ids as tags, what stays core) — in `openspec/specs/plugins/spec.md`, the why in its `design.md`.

## Runtime loading of FFmpeg (kt-ffmpeg)

The application **does not link** against libav* — otherwise the binary would be bound to the majors of the build machine (the original problem: `libavcodec.so.60: cannot open shared object
file` on a system with FFmpeg 7).

- `libs/kt-ffmpeg/vendor/ffmpeg-{6,7,8}/include` — vendored public headers; `build.rs` generates from them with bindgen **only types and constants** (three version modules). Functions are not generated.
- `src/loader.rs` iterates over the SONAMEs from newer majors to older ones (`libavcodec.so.62/61/60`), checks `avcodec_version()`, and loads a matching set of five libraries; ld.so pulls in the dependencies of the same version itself.
- `src/api.rs` — a vtable: ~45 functions are resolved through `dlsym`.
- `src/source_impl.rs` — the decoder implementation, included (`include!`) into each version module, so the struct layout always matches the loaded library. Dispatcher `Source::V6/V7/V8`.

Consequences: one binary works with the system FFmpeg 6/7/8/9 (with all its hardware acceleration); no plugins and no own build of FFmpeg; building the project does not require libav* dev packages (only libclang for bindgen). Limitation: this does not remove the glibc difference — if needed, the release is built in a container with an old glibc.
