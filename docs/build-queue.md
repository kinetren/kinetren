# Build queue of the open changes

The order in which the open OpenSpec changes (`openspec/changes/*`) go to executors, three at a time
(`docs/orchestrator.md`: "три исполнителя"; the owner: every free slot used). Written by the spec session; the
orchestrator owns it and moves rows as work lands. Rewritten 2026-11-24 (spec-engine) against orch `286c406c`
(stage 24), corrected the same day against `0c2a4065`, with spec-features' `442433da`. Running rows, next rows and the file's breaking order rewritten 2026-11-30 (spec-engine) against `de970e81`, and again the same day against `28e706ac` (stage 25 released); the two spec sessions' duplicate rows merged into one each against `b98d5569`.

**How a slot is filled.** Each change is given the AREAS it writes (below). Two changes run together only when they
share no area, or when the sharing is named here and is of different files. A change starts when what it needs first
has merged into orch. A change whose owner question is open does not start.

**One shared thing is allowed in parallel: the `.kt` version number.** A change that "raises the file by content"
takes the next free `PROJECT_FILE_VERSION_*` when it merges. If two land in one stage, the second renumbers at its
merge. These changes are marked **v+**.

## Areas (what "touches" means)

| Area | Hot files |
|---|---|
| MODEL | `kt-model/src/project.rs` (the `Project`/`Sequence`/`ClipEvent` structs), `model.rs`, `ops.rs`, `project_file.rs`, `kt-otio` mapping |
| MASKS | `kt-model` `MaskShape`, `kt-fx/src/mask.rs`, the mask plan in `kt-engine` |
| STREAM | `kt-plugin-api/src/stream.rs`, `kt-engine/src/video_stream.rs`, `plugins/fx-video-codec` |
| GPU | `kt-gpu/src/engine.rs`, `pool.rs`, `compiled.rs`, `shaders/common.wgsl` and the core shaders |
| GEOM | `kt-fx/src/geom.rs` ↔ `kt-gpu/src/shaders/geom_fused.wgsl` (a pair, one commit), `plugins/fx-video-distort` |
| DECODE | `kt-ffmpeg/src/source_impl.rs`, `colour.rs`, `kt-media/src/ffmpeg.rs`, `factory.rs`, `kt-engine/src/worker.rs` |
| EXPORT | `kt-engine/src/export.rs`, `export_pipeline.rs`, `kt-ffmpeg/src/muxer_impl.rs`, `format.rs`, `encoders.rs`, `ExportReport` |
| CACHE | `kt-cache`, `kt-engine/src/render_cache.rs`, `kt-media/src/cache_folder.rs`, `index.rs` |
| AUDIO | `kt-engine/src/audio.rs`, `mix.rs`, `fxstore.rs` |
| PLAYER | `kt-engine/src/player.rs` (prefetch, present, at-rest jobs) |
| FX-UI | `kt-app` `node_editor.rs`, `fx_editor.rs`, `widgets` chain parts |
| PREVIEW-UI | `kt-app` `geomctl.rs`, `centerctl.rs`, the preview's overlays and gestures |
| TIMELINE-UI | `kt-app` `timeline.rs`, `controls.rs` command rows |
| SHELL | `kt-app` `app.rs` (`run`, the frame, the window layers), `window_shell.rs`, `window_frame.rs` |
| DIALOG | `kt-app` `render_dialog.rs` |
| COLOR-FX | `plugins/fx-video-color` |
| LIBRARY | `kt-app` `ffmpeg_setup.rs` → `library/`, `kt-ffmpeg/src/search.rs`, `kt-dirs` |
| TESTS | `kt-time` test helpers, `.config/nextest.toml`, `scripts/live/kt_live.py`, `apps/kt-cli/tests/dist_guard.rs` |

## Running now (2026-11-30, orch `98e6fe99`: stage 25 released as kt26.11.30-30d5a54c; `track-stage-preroll`, `controls-vegas-tile`, `render-starve`, `preview-canvas-and-gizmos`, `marker-kinds`, `crash-threads`, `rest-is-said` merged)

| Change | Executor | Areas | What is left |
|---|---|---|---|
| `deadline-thread-priority`, then `determinism-relaxed` | mosh-sharp | new `kt-prio`, kt-time (`prio` hooks), PLAYER (the spawns), `render_cache.rs`, `copies.rs`, kt-app `audio_out.rs`, `bg.rs`, the performance panel, the release guard | every section (`rest-is-said` is in: its actors are the threads D6 names) |
| ★ `durable-history-and-mix` | fx-graph | CACHE (`mix/`), AUDIO (`mix.rs`), PLAYER, kt-media (`sound_identity`) | may merge at `39bd6dc0` (the review's three readings, `review-durable-mix.md`); section 1 (the restart line) a follow-up after the merge |

## Built: to archive, not to build

| Change | State |
|---|---|
| `project-cache-folder`, `durable-moment-key`, `persistent-cache`, `loudness-norms`, `export-host-copy`, `disk-bytes-once`, `stream-picture-stays`, `fx-graph`, `fx-graph-dag`, `shared-events`, `window-chrome`, `track-device-sound`, the rest of stages 22–24 | archived |
| `loop-play-latency-hold` | 13 of 16; a wine probe and the owner's repeat: an owner check, not a slot |
| `controls-vegas-tile`, `timeline-gestures-f1-f5` | merged, every task ticked: to archive |
| `preview-canvas-and-gizmos`, `marker-kinds`, `crash-threads`, `rest-is-said` | merged (orch `98e6fe99`): to archive once their task lists are read whole |
| `chroma-key-upgrade`, `click-in-its-place`, `one-scrollbar`, `toolbar-more-menu`, `undo-per-gesture`, `track-graph-picture`, `stage24-reds4`, `stage24-reds5` | merged; the one task left is the archive itself |
| `track-stage-preroll` | merged (`fb8ecacc`); left: 2.6 the green list, 3.1 the release cost of a 4 s reverb's pre-roll, 3.2 the idle check, 3.3 What's new. The review's LOW 1–4 (`review-track-stage-preroll.md`) go with 3.1 |
| `geometry-curves` | merged; 2.3 (838's class: transition, camera, layer formula, generator value; t3273, t3274) is open: a small branch, or folded into `motion-driven-params` 1 |
| `ui-disk-calls` | merged; 4 (the live scenarios of 907 and four more) is a run, not a slot |

## Next ready row per free area

A row here needs nothing unmerged except what the last column names. ★ = the owner said "build now" (kkt-26.11.20). Against orch `28e706ac`.
Every owner question of the open changes is answered by `kkt-26.11.29` and `kkt-26.11.30`, except `flatpak-flathub`'s dependence on `hw-encode-context`.

| Area | Next row | With the three above |
|---|---|---|
| the plan | `motion-driven-params` **v+**, sections 1–2 | now (`second-source-input` merged, `bd780010`); its re-base is the 2026-11-30 note under "The plan's two rewrites". `track-stream-stage` 1.2–2.2 after it (below) |
| the effect's inputs | `second-source-input` **v+** (G1) | **merged** (`bd780010`); its 2.1 remainder (an instance's sound, "raw" sound) is small and in AUDIO |
| the plan, held parts | `fx-graph-outputs` **v+** | after `second-source-input` (both extend `FxIn`/`SlotInputs`); GPU: not beside `scopes` |
| STREAM | `track-stream-stage` 1.1 now; 1.2–2.2 after `motion-driven-params` 2; 6.x after `durable-history-and-mix` | — |
| EXPORT, DIALOG | `cached-final-render` from 2.2 on | now |
| MODEL `Marker` | `marker-kinds` **v+** (G5, G18; small) | **running** (features-slow); first of the marker family: `chapters-from-markers`, `picture-check` R.2, `auto-ducking-by-role`'s marks and `subtitles-and-text-editing` wait for it |
| EXPORT (`muxer_impl.rs` chapters), DIALOG | `chapters-from-markers` **v+** | after `marker-kinds`; not beside `cached-final-render`'s `muxer_impl.rs` stages (a text merge only if both are short) |
| DIALOG, MODEL `lint` | `picture-check` (revision 2: G5, G6) then `told-before-render` (shares `lint`) | after `marker-kinds`; not beside `cached-final-render` 4 (DIALOG) |
| the project file | `project-extension-ktren` (G10, "Ближайший выпуск") | now, alone in its release |
| MODEL `project_file.rs`, SHELL open path | `project-scale` 1 (`kt-cli scale`) | now; 2–3 after `project-extension-ktren`; released with `fractional-frame-rate` 4 (one release, the next free version at its merge) |
| every crate, lightly | `fractional-frame-rate` 1 (one crate a piece) | a crate's piece after that crate's running branch merges; the flip (2) in a quiet window between stages |
| the rule of invariant 11 | `determinism-relaxed` 1–2 | now; before `arm-build`. Whoever re-bases a golden hash second re-stores it (fx-graph's `durable-history-and-mix` touches t1981/t2171) |
| the audio threads | `deadline-thread-priority` (found-defects 933's follow-up) 1–2 | after `rest-is-said` (the same spawns); its 3.3 on a bare-metal host |
| MODEL (other files) | `timecode-is-text`; `multicam` **v+**; `title-word-effects` **v+** | now; two **v+** at most at once |
| MASKS | `magic-wand-mask` **v+** | now (`preview-canvas-and-gizmos` is in) |
| PREVIEW-UI | `frame-format-variants`, `point-tracker`, `geometry-fx-flex` | now (`preview-canvas-and-gizmos` is in); one at a time, not beside `magic-wand-mask` (`maskctl.rs`) |
| TIMELINE-UI | `ripple-and-trim-modes` (G7, G8 answered) | after `multicam` (TIMELINE-UI), or before it if `multicam` waits |
| SHELL | `memory-breakdown`; `detached-windows` (Q66, Q67 answered: G2, E5) | one at a time (both SHELL) |
| FX-UI | `fx-preset-change` → `presets-everywhere` (E3, E4 answered) → `voice-presets` | in that order |
| AUDIO | `auto-ducking-by-role` **v+** (revision 4, E1/E2 answered) | after `durable-history-and-mix` and `marker-kinds` |
| GPU | `scopes` | now; not beside `real-3d-groups` (`engine.rs`) |
| LIBRARY | `download-library` (G12 answered: stage 5 is free too) | now |
| new crates | `wasm-plugin-host`; `openfx-host` after it | now |
| release build | `arm-build` | after `determinism-relaxed` 2 |
| COLOR-FX, GPU | `pro-keyer` | now |
| a still and its card | `save-frame` (G20, G21) | now (kt-engine `still`, the preview menu, kt-cli `frame`) |
| versions | `edit-versions` **v+** (revision 2, G14) | after `frame-format-variants` |
| speech | `speech-voiceover` **v+** (G13, G15, G16, G19) | after `subtitles-and-text-editing` A and `download-library` 2, 4 |

**Recommended, as a slot frees (2026-11-30, against `28e706ac`):**
1. `motion-driven-params` 1–2 once `second-source-input` is in: it unblocks `simulated-elements` and the plan's second rewrite.
2. `determinism-relaxed` 1–2: G17; every kernel after it is cheaper, and `arm-build` waits for it.
3. `project-extension-ktren`: G10, "the nearest release", small, alone in that release.
4. `marker-kinds`: taken by features-slow; four changes wait for it (chapters, picture-check, ducking marks, subtitles).
5. `cached-final-render` 2.2 on.
6. `second-source-input`: merged (`bd780010`); its 2.1 remainder only.
7. `project-scale` 1 (the measurement) any time; 2–3 after `.ktren`.
8. `fractional-frame-rate` 1, crate by crate, as the running branches merge.
9. `deadline-thread-priority`: running on mosh-sharp.
10. The cache changes in the order of "The cache changes as one order" below: `disk-cache-during-play` first, on mosh-sharp after the H25 crash.

The slots' next rows: mosh-sharp (engine) → `deadline-thread-priority` (running), then `determinism-relaxed`;
fx-graph → `durable-history-and-mix`'s R1, `second-source-input` (running), then `motion-driven-params` (re-based as below), then `fx-graph-outputs`;
features-slow (UI) → `marker-kinds` (merged), then `geometry-fx-flex` or `frame-format-variants`, then `chapters-from-markers` or `picture-check`.
`project-extension-ktren` goes to whichever slot frees first: it touches only a constant, the doors and packaging.

**The file's breaking order (G10, G3/G4, G11, and the v+ rows):** `project-extension-ktren` alone first (name only, version 11 inside `.ktren`).
Then ONE release carries `project-scale`'s record stream and `fractional-frame-rate`'s 360 kHz ticks, so a person imports each project once
(`project-scale` D7, `fractional-frame-rate` D4). **Version 12 is taken** (`marker-kinds`, `PROJECT_FILE_VERSION_MARKER_KINDS`, orch `7b07aab3`), and
`second-source-input` (revision 2) plans 13 with the first `.kt` import door (`project_file::from_older_text`, the `KT_FIXUPS` table): the record
release takes the next free number at its merge, and its upgrade is a row of that same `KT_FIXUPS` table (whichever lands first opens the table;
the other moves to the next number). The **v+** rows before that release take versions by content as before; the ones after it write into its records.

### The plan's two rewrites: `motion-driven-params` first (spec-engine, 2026-11-29, against orch `4ab8449c`)

Both designs still name the merged code right: `layer_src(clip, ctx, cache, quality, t)` with its reads (`video.rs:2594`, called by `build_plan` three times and by
itself for `clip.reads`), `PlanCtx` (`:2509`, the cameras now `Events`), `track_stage_layer`, `ChainMemo`, `ClipMaskPlan::ops`, `put_src`, `plan_cell`, `key_only`, `durable`,
the seven `streams_of` walkers, `AutoPlan::apply`/`apply_slot`; the new names of each (`Look`, `TrackStream`, `OuterPath`, `OuterNow`) do not exist yet. They meet in
two places, the rest is text:

- **The functions.** `motion-driven-params` adds a field (`PlanCtx.outer`) and a value (`LayerSrc.outer`); `track-stream-stage` changes a parameter (`&BurstCache` → `&Look`) in the
  same three functions and adds `LayerSrc.matte`. Either order is a mechanical merge.
- **A track's stream inside a composition played at a speed.** `TrackStream` composes position `k` of a track by `build_plan` over a sub-context and names it by the
  `moment_key` of that plan. With `motion-driven-params` in first, the sub-context inherits `ctx.outer` (its D3 says so already) and `ident` holds the channels through `put_src`'s
  `outer`; what `track-stream-stage` adds is one line: the position's channel is asked at the first outer moment that plays it (`OuterPath::first`, as an event's stage does in
  its 2.2). The other way round, `motion-driven-params` 2.2 would have a second stream host to teach (`TrackStream` beside `ClipStream`) in code it did not write.

So: `motion-driven-params` 1–2 first (M; `simulated-elements` waits for it); `track-stream-stage` 1.1 meanwhile (its own file), 1.2–5 after, with the line above as its
task 2.1's, and 6.x after `durable-history-and-mix`. `motion-driven-params` 3 (`audio.rs`) goes after fx-graph's two AUDIO changes and before `track-stream-stage` 6.

**2026-11-30, against orch `98e6fe99`: `second-source-input` started first.** fx-graph took it before `motion-driven-params`; 1.1 is committed (b61c9c33:
`SourceRef`, `SourceDecl`, the cycle check, format 13). **Letting it finish first is the cheaper order**: its model is built, it is the smaller change (L, six
tasks against sixteen), no other slot takes `motion-driven-params` now, and stopping it would leave a format-13 branch half done. The two meet in three places;
the re-base falls on `motion-driven-params`, whose sections then read:
- **Section 1 (MODEL)**: text only. `CurveSource::Outer` sits beside `SourceRef` in `project.rs`; 1.3's "format by content" writes into version 13, and a fix it
  needs goes into the same `KT_FIXUPS` table.
- **Section 2 (the picture), the real cost**: `second-source-input` 2.1 adds new reads to `layer_src`: an event source at its material, a track or instance source
  as a sub-composite, a place source. Each read is a sub-context of the plan, so each must inherit `PlanCtx.outer` (a source read inside a reel played at a
  speed sees the reel's outer time) and enter `LayerSrc.outer` in `moment_key`. The event's own reads already do this in the design (D3). The source reads
  are a fourth caller of the same rule. `OuterPath::first` (2.2) gains Datamosh's vectors source in `video_stream.rs`, where `second_start`/`second_index`
  become the source's read. Tests t3948/t4146 gain a source read inside a driven reel. Cost: about one task more in 2.1–2.2, and a design line in D3 naming the source reads.
- **Section 3 (the sound)**: a sound source in the key mix (R.65) inside a reel carries the path into `build_reel`'s nest key and `fp`, like an event's own
  sound. Its scene hash and the kept mix's salt (`sound_salt`) must name the source, or a key change keeps a stale mix (the class `durable-history-and-mix` B1 met).
  That rule is `second-source-input`'s own (2.1), and `motion-driven-params` 3 only adds the path to it.
- **Section 4 (interface)** gains: "The speed it is played at" uses the pick gesture `second-source-input` 3.1 builds.

The other order would cost the same lines in `second-source-input` 2.1 instead, plus a stop of a running branch. `track-stream-stage` 1.2–5 and `simulated-elements`
wait one change longer either way.

### The cache changes as one order (spec-engine, 2026-12-06, against orch `63a6dc64`)

Four open changes write the caches: `disk-cache-during-play` (I2), `cache-graphs` (H9), `cache-blob-store` (H10) and `cached-final-render`
(H13 is the empty folder they explain). None is built; `cached-final-render` 1.1 is in. They meet in five files:

| File | Written by |
|---|---|
| `kt-engine/src/render_cache.rs` | `disk-cache-during-play` 2.1–2.2 (the writer thread, the offers, the prerender only composes); `cache-graphs` 1.1 (the encode timer, disk misses, bytes); `cached-final-render` (`plugins_of`/`put_rows` gain a layer input, a line) |
| `kt-engine/src/mix_disk.rs` | `disk-cache-during-play` 3.1 (its own lowered thread); `cache-graphs` 1.1 (`written`/`restored` bytes); `cache-blob-store` 2.2 (writes into `ring`) |
| `kt-media/src/segment.rs` (the frames cascade over `kt_ffmpeg::Muxer`) | `disk-cache-during-play` 1.1 (libx264, MJPEG); `cache-blob-store` 3.1 (segments on a blob span, stage 2 only) |
| `kt-ffmpeg/src/muxer_impl.rs`, `encoders.rs` | `disk-cache-during-play` 1.1 (the processor encoders' options, if the cascade needs any); `cached-final-render` 2.1 (`open_encoder` taken out of `Muxer::open`, forced IDR per encoder) |
| `kt-media/src/cache_folder.rs` | `cache-blob-store` 2.2–2.4 (the stores into `keep`, the migration); `cached-final-render` 2.3 (`Tenant::Render`, `renders/`) |

**The order for mosh-sharp after the H25 crash**:
1. `disk-cache-during-play` 1.1, then 2.1–2.4 and 3.1, then 4.1. The owner's I2 is the reason the other three changed, and its
   2.3 (the release measurement, writer on/off on the heavy showcase) decides whether the writer stays as designed. Nothing of the
   other three goes into `render_cache.rs` or `mix_disk.rs` before it merges.
2. `cache-graphs` 1.1–1.2 after it: the counters sit in the writer's code and count its writes, and 2.1's "writing" state and
   encoder name are the writer's status. 2.1–2.3 are kt-app only (the panel, the control, the band): a UI slot may take them once 1.1 is in.
3. `cache-blob-store` 2.x after `disk-cache-during-play` 3.1 (the mix writer's thread is what writes into `ring`). Its 3.1 (frame
   segments in blobs) only on the bench's verdict, and then after `disk-cache-during-play` 2.

**Beside it, now, in another slot**:
- `cache-blob-store` 1.1–1.2 (the new `blobs.rs` with no tenant, `kt-cli cache-bench`): a new file and a kt-cli command, nothing shared.
  The bench's numbers (0.2, an owner check) decide its stage 2, so the earlier it runs the better.
- `cached-final-render` 1.2 and 2.2 (`kt-plugin-api` facts, `gop_plan` in a new `cached_render.rs`): nothing shared.
  Its 2.1 waits for `disk-cache-during-play` 1.1 (both reshape what `Muxer::open` does: a text merge, but a cascade under test on
  both sides). Its 2.3 goes after `cache-blob-store` 2.2–2.4 so that `renders/` is born a `keep` family and its migration row is never
  written; the other order adds `renders/` to the blob store's D8 list. Its 3–5 (EXPORT, DIALOG) share nothing with the other three.

**Not together**: `disk-cache-during-play` 2–3 with `cache-graphs` 1 or `cache-blob-store` 2 (the same two files, and the counters
and the `ring` tenant are written against the writer's shape). `cache-blob-store` 2.2–2.4 with `cached-final-render` 2.3 (`cache_folder.rs`).

## Order after that

### The engine

| Change | Size | Needs first | Areas | Owner question | Tests |
|---|---|---|---|---|---|
| ★ `shared-events` | L | **merged** (`d2723e14`, archived) | — | — | t3367–t3378 |
| ★ `device-decode-sources` | L | **merged** (`3c2a6258`, archived) | — | — | t3300–t3311, t3620–t3630, t4100–t4102 |
| `rest-is-said` | M | **running** (mosh-sharp; second review: A blocks) | TESTS, PLAYER (the prefetch's near part), `audio_out.rs`, `render_cache.rs`, `worker.rs` (one question) | none | t4117–t4124, t4144 |
| ★ `track-stage-preroll` | S | **merged** (`fb8ecacc`); 2.6, 3.1–3.3 left (above) | — | — | t3361–t3366, t4103–t4104 |
| ★ `durable-history-and-mix` (the mix tier only: D6 withdrew the history on disk) | M | **running** (fx-graph); `track-stage-preroll` is in | CACHE (`mix/`), AUDIO, PLAYER, kt-media (`sound_identity`) | answered A14, D6; re-read 2026-11-25 | t3336, t3337, t3346–t3352, t4145 |
| `track-stream-stage` | L | 1.0 done (row 1067); 1.1 nothing; 1.2–5 after `motion-driven-params` 2; 6.x after `durable-history-and-mix` (`audio.rs`) | STREAM, `video.rs` (`Look`, `streams_at`), GPU (one op in `engine.rs`), AUDIO (`audio.rs` `TrackStage`), FX-UI (`track_window.rs`) | answered A23; implementation-ready 2026-11-24 | t3379–t3398, t4137 |
| `cached-final-render` | L | nothing unmerged (1068 and `export-into-surface` are in) | EXPORT, kt-ffmpeg (`muxer_impl.rs`, new `nal.rs`, `gop.rs`), kt-plugin-api + plugins (two facts), CACHE (`Tenant::Render`), DIALOG | answered A16; implementation-ready 2026-11-24 | t3322–t3335, t3870–t3876, t4138–t4141 |
| `hdr-sources-to-sdr`, 8-bit stages 1–4 | M | **merged** (`b714b7a2`; the change stays open for stage 5) | — | — | t3800–t3807, t3810, t3811, t4142, t4143 |
| `hdr-sources-to-sdr`, 16-bit stage 5 **v+** | XL (six sessions) | its 1–4, `shared-events`, `device-decode-sources`, `export-into-surface`, `track-stream-stage`, `scopes`, `chroma-key-upgrade` (it doubles what they write) | all core; runs with UI-only work beside it; 5.5b vendors egui-wgpu | answered B4; implementation-ready 2026-11-25 | t3877–t3899, t4155, t4156 |
| `simulated-elements` **v+** | XL (five sessions) | `motion-driven-params`, `shared-events`; better after `track-stream-stage` 1.2 | new `kt-sim`, the plan (`video.rs`), GPU (a sprite op), MODEL (`SetSets`), PLAYER (a thread), SHELL | answered (D3); implementation-ready 2026-11-25 | t3968–t3973, t3983–t3992, t4107 |
| `cpu-second-executor`, the measurement alone (kkt-26.11.17 S6) | S | 1.1 nothing; 1.2 `device-decode-sources`, `export-into-surface`, a machine with a card (S7) | kt-gpu `context.rs`, `lib.rs` (`export_engines`), kt-cli | answered (S6); below the threshold (30 % of the card, and the pair a fifth faster) it closes with its numbers | t4173 |
| ★ `export-into-surface` (A13, the dma-buf half of `export-host-copy`) | L | **merged** (archived 2026-11-25) | — | — | t4125–t4136, t3616–t3618 |
| `determinism-relaxed` (G17) | M | nothing; section 2 after section 1 | kt-engine and kt-gpu testkits, the golden tests, `kt-plugin-api/src/math.rs`, `kt-fx/src/audio/sinc.rs`, kt-cli `frozen_math.rs`; CLAUDE.md files | answered G17 (2026-11-30) | t4180–t4183 |
| `deadline-thread-priority` (found-defects 933) | M | `rest-is-said` (the same spawns); 3.3 a bare-metal host | new `kt-prio`, kt-time `prio`, the spawns of `player.rs`, `render_cache.rs`, `copies.rs`, kt-app `audio_out.rs`, `bg.rs`, the panel; the PE guard | none (the owner checks the result, D9) | t4174–t4178 |
| `second-source-input` (G1) **v+** | L | **merged** (`bd780010`, 2026-12-01, format 13; fx-graph); left: 2.1's instance sound and "raw" sound, then the archive. The two rows of this change (running, next) merged into this one 2026-12-06 | kt-plugin-api (`SourceDecl`), MODEL (`SourceRef`, the import door), the plan (`video.rs` reads), STREAM (`mosh::FROM`), AUDIO (the key mix), FX-UI (the pin, the pick gesture); replaced Datamosh's own/above/below (breaking, his word) | answered Q82 (a, 2026-11-30) | t4395–t4399 |
| `fx-graph-outputs` (F10) **v+** | L | `fx-graph-dag` archived; after `second-source-input` (both touch `fx_graph.rs`, `FxIn` and the graph's sockets) | kt-plugin-api (`outputs` in the manifest), MODEL `fx_graph` (an input names `(slot, output)`), kt-fx/kt-engine plans (an output held, audio buffers per output), GPU (a second target per pass), FX-UI (sockets) | none (his example, kkt-26.11.29 line 20, F10) | t4304–t4308 |
| `fractional-frame-rate` (G11) **v+** | L | step 1 nothing (a crate after its running branch); step 2 after 1's scan; step 4 with `project-scale` 2 (one release, the next free version) | every crate's tick literals (1), kt-time (2), MODEL, EXPORT, kt-app lists and timecode (3), `project_file.rs` and the import door (4) | answered G11 (2026-11-30): the finer tick recommended against 29.97-first (its D1) | t4190–t4197 |

### The model and the interface

| Change | Size | Needs first | Areas | Owner question | Tests |
|---|---|---|---|---|---|
| `timecode-is-text` | M | — | MODEL (`genmedia.rs`, `project_file.rs`, kt-otio import), `plugins/generators-test` | none | t3993–t3997 |
| `fx-preset-change` | M | — (v2d is merged) | FX-UI (`node_editor.rs`, `fx_registry.rs`); no kt-model | answered A4; implementation-ready 2026-11-24 | t3595–t3596, t3932–t3934, t4243–t4244 |
| `preview-canvas-and-gizmos` | M | **merged** (`b98d5569`; to archive) | PREVIEW-UI, `controls.rs` (a command), kt-plugin-api `UiDecl.handles` | answered A26; implementation-ready 2026-11-24 | t3597–t3599, t4229–t4231 |
| `frame-format-variants` **v+** | L | `shared-events`; `preview-canvas-and-gizmos` (PREVIEW-UI) | MODEL (`Project::in_format`), `kt-text` (`wrap_lines`), one field of `moment_key.rs`, PREVIEW-UI, DIALOG (the render queue) | answered A17; implementation-ready 2026-11-24 | t3485–t3492, t4235–t4238 |
| `multicam` **v+** | L | `shared-events` | MODEL, TIMELINE-UI, `kt-engine` `fxstore.rs` (a stream handed on), kt-ffmpeg (timecode), the preview area | answered A18; implementation-ready 2026-11-25 | t3505–t3514, t4247–t4249 |
| `motion-driven-params` **v+** | M | `shared-events`; not beside `track-stream-stage` 1.2–2.2 | MODEL (`CurveSource`, `autoplan.rs`, `outer.rs`), `video.rs`, `video_stream.rs`, AUDIO, FX-UI (`automation.rs`) | answered B7; implementation-ready 2026-11-25 | t3947–t3951, t3967, t4146, t4147 |
| `real-3d-groups` **v+** | L | `shared-events`; not beside `track-stream-stage` 1.2–2.2, `scopes` (`engine.rs`) | MODEL, the plan, GPU (`mesh.rs`), GEOM (`pan3d.rs`), PREVIEW-UI, TIMELINE-UI | answered B10; implementation-ready 2026-11-25 | t3952–t3956, t4148–t4150 |
| `auto-ducking-by-role` **v+** | M | `durable-history-and-mix` (AUDIO), `marker-kinds` (roles on range markers); `shared-events` is in | MODEL (`AudioRole`), AUDIO, `track_window.rs` | answered Q74 (E1, E2, 2026-11-29), revision 4: any event can be marked | t3911–t3918, t4300 |
| `project-scale` **v+** (revision 2: the record stream, view first) | L | 1 nothing; 2–3 after `project-extension-ktren`; released with `fractional-frame-rate` 4 | MODEL (`project_file.rs`), kt-otio import door, SHELL (the open path in `app.rs`), kt-cli | answered G3/G4 (2026-11-30: Q71 a, Q70 b streaming) | t3924–t3931, t4184–t4188 |
| `magic-wand-mask` **v+** | M | — | MASKS, PREVIEW-UI (`maskctl.rs`: not beside `preview-canvas-and-gizmos`) | answered A20; implementation-ready 2026-11-24 | t3535–t3543 |
| `title-word-effects` **v+** | M | `shared-events`; not beside `magic-wand-mask` (MASKS) | MASKS, `kt-text` | answered B8; implementation-ready 2026-11-25. **May start now:** `kt_text::id_map`, `Isolate` with an ordinary shape | t3942–t3946, t4246 |
| `point-tracker` **v+** | L | `shared-events`, `preview-canvas-and-gizmos`, row 838; not beside `magic-wand-mask` | MASKS, MODEL, `links.rs`, `kt-fx/geom.rs` → `kt_model::placement`, PREVIEW-UI | answered A20; implementation-ready 2026-11-25. **May start now:** the matchers (`kt_media::tracker`, 2.1, 2.3) and the placement move (1.2a) | t3520–t3531, t4255 |
| `geometry-fx-flex` **v+** | M | `preview-canvas-and-gizmos` | GEOM, kt-plugin-api (`HandleDecl::Rect`), PREVIEW-UI | answered A24; implementation-ready 2026-11-24 | t3570–t3576, t4245 |
| `ripple-and-trim-modes` | L | `multicam` (TIMELINE-UI) | MODEL (`ops::ripple_plan`), TIMELINE-UI | answered A9, Q78 and Q79 (G7, G8); implementation-ready 2026-11-24 | t3415–t3432, t4239–t4242 |
| `space-hold-steady` | S | — | kt-app transport keys | none (kkt-26.12.07 J5, Shift as he proposed); implementation-ready 2026-12-07 | t4455–t4457 |
| `mass-edge-edits` | M | `ripple-and-trim-modes` (the press-modifier read; 3.4 its slip) | TIMELINE-UI, the per-state index | none (kkt-26.12.07 J2); implementation-ready 2026-12-07 | t4470–t4481 |
| `edge-rate-stretch` | M | `ripple-and-trim-modes` (press modifiers), `mass-edge-edits` D1 (the selection batch) | MODEL (`StretchClip`), a plugin (`slowed`), TIMELINE-UI | none (kkt-26.12.07 J4); implementation-ready 2026-12-07 | t4458–t4469 |
| `subtitles-and-text-editing` **v+** | XL | stage A: `shared-events`; stage B: `download-library` 2 and 4; Delete by text: `ripple-and-trim-modes` | MODEL (`Track.sub`), `kt-media`, a new crate `kt-speech`, `kt-text`, SHELL | answered A11; implementation-ready 2026-11-25. **May start now:** SRT/VTT (1.2) | t3460–t3474, t4210, t4250–t4252 |
| `presets-everywhere` | M | `fx-preset-change` | MODEL `ops.rs`, FX-UI, the user store | answered Q68, Q69 (E3, E4, 2026-11-29), revision 2: Copy/Follow, shared chains, built-in sets | t3904–t3907, t4301–t4303 |
| `detached-windows` | M | — (not beside `memory-breakdown`: SHELL) | SHELL | answered Q66, Q67 (E5, G2: on Wayland the windows stand outside too, the system places them) | t3901–t3903 |
| `scopes` | M | — (v2d is merged); not beside `export-into-surface` | GPU (`engine.rs`, `display.wgsl`), `compose_queue.rs`, `fx_thumbs.rs`, SHELL | answered A8; implementation-ready 2026-11-24 | t3400–t3405, t3410–t3412 |
| `memory-breakdown` | M | — | `kt-time` `mem.rs`, kt-gpu `memory.rs`, wgpu's `counters`, SHELL | answered B12; implementation-ready 2026-11-24 | t3962–t3965, t4232–t4234 |

### Effects, render checks, the rest

| Change | Size | Needs first | Areas | Owner question | Tests |
|---|---|---|---|---|---|
| `pause-detection` | M | — (Delete waits for `ripple-and-trim-modes`) | kt-media (`pauses.rs`, the pyramid's tail), a window | none; implementation-ready 2026-11-25, **all but Delete may start now** | t3466, t4204–t4209 |
| `edit-analysis` **v+** | L | 1.3 and A4 `shared-events`; A4 the link owner `geo`; "Cut on the beat" `ripple-and-trim-modes`; `speech` `pause-detection`; stage B `download-library`. **May start now:** A1 without 1.3, A2, Find moments | kt-plugin-api (`measure.rs`), kt-media, TIMELINE overlay and snap, links, a bin tab | none | t4211–t4228 |
| `picture-check` (revision 2) | M | `marker-kinds` (findings as Check markers, replaced per check) | EXPORT, MODEL `lint`, DIALOG | answered Q72, Q73 (G5, G6, 2026-11-30): a list with "mark all", a Compliance section with a check per test | t3908–t3910, t4405–t4406 |
| `chroma-key-upgrade` **v+** | M | **merged** (`5f85e3d1`; to archive) | — | — | t3558–t3567 |
| `pro-keyer` | L | `chroma-key-upgrade` | COLOR-FX, GPU, `BarrierKernel::held`, `video.rs` (`held_keys`) | answered A22; implementation-ready 2026-11-25 | t3585–t3590, t4254 |
| `temporal-barrier-3dnr` **v+** | L | — for events (not beside `track-stream-stage`: STREAM); a track's camera after it | STREAM, GPU (a held RGBA), `plugins/fx-video-camera` | answered A21; implementation-ready 2026-11-25 | t3545–t3551, t4253 |
| `download-library` **v+** (stage 4) | L | — (own-data-dir is merged) | a new crate `kt-library`, `kt-ffmpeg/search.rs`, `kt-text`, `kt-media/generator.rs`, SHELL | answered B3; **Q4 of its proposal holds stage 5 only**; implementation-ready 2026-11-24 | t3850–t3869 |
| `wasm-plugin-host` | L | nothing | new `kt-plugin-wasm`, `kt-plugin-sdk`; kt-plugin-api (`Decl`), the mains, kt-cli, SHELL, FX-UI (a mark) | answered B11; implementation-ready 2026-11-25 | t3957–t3961, t4151, t4152, t4157, t4158 |
| `openfx-host` | L | `wasm-plugin-host` (the trial, the faulted kind); not beside `export-into-surface` 3, `track-stream-stage` 2 | new `kt-plugin-ofx`, GPU (`context.rs`, a foreign op), `kt-fx/plan.rs`, the mains, SHELL, FX-UI | answered D4; implementation-ready 2026-11-25 | t3974–t3979, t4153, t4154 |
| `arm-build` | M | — | the Dockerfile, release scripts, CI | answered D5 | t3980–t3982 |
| `fx-lens-and-camera` (W1, revision 2) | M | nothing: all three contracts are in the tree | COLOR-FX, `fx-video-blur`, `fx-video-distort` | implementation-ready 2026-11-25, **may start now** | t1010–t1015 |
| `fx-looks-w2` (W2) | M | — | `fx-video-stylize`, `fx-video-blur` (not beside `fx-lens-and-camera` there) | — ; implementation-ready 2026-11-25 | t4267–t4274 |
| `transitions-w5` (W5) | M | — | `transitions-basic`, `transitions-styled` | implementation-ready 2026-11-25; **may start now** | t4275–t4278 |
| `voice-presets` (W7) | S | — (beside `presets-everywhere` and `fx-preset-change`: the preset file is a text merge) | `fx-audio-modulation`, the factory file | implementation-ready 2026-11-25 | t4279–t4280 |
| `title-motion-slots` (W3) | M | — | MODEL (`genmedia.rs`), `gen_ui.rs` (not beside `timecode-is-text`) | implementation-ready 2026-11-25 | t4281–t4283 |
| `speed-ramp-presets` (W4) | S | — | MODEL (`warp.rs`), FX-UI (`automation.rs`) | implementation-ready 2026-11-25 | t4284–t4286 |
| `fx-buffer-and-relief` (W6) | M | stage A nothing; stage B (`trails`) `fx-graph-dag` 5.1, `shared-events` | `fx-video-distort`, `fx-video-stylize`, kt-plugin-api (`Decl.past`), `video.rs` | — ; implementation-ready 2026-11-25 | t4287–t4291 |
| `datamosh-hand-keyframes` (his "на будущее") | S | his word; not beside `track-stream-stage` | STREAM, FX-UI | his K9 says "будущее" | t4292–t4294 |
| `controls-vegas-tile` | M | **merged** (`e8379be6`; to archive) | — | — | t4256–t4258 |
| `project-extension-ktren` | M | — (not beside anything renaming fixtures) | `kt-model` (one constant), `app.rs` doors, packaging | answered 2026-11-07 (item 8) and G10 (2026-11-30: "Ближайший выпуск"); **may start now, alone in the nearest release** | t4259–t4262 |
| `told-before-render` | S | — (its `lint` module is `picture-check`'s too: whoever is second extends it) | MODEL `lint`, DIALOG, the export's log | answered 2026-11-07 (item 6); **may start now** | t4263–t4265 |
| `flatpak-flathub` | M | `hw-encode-context`; `project-extension-ktren` (the MIME file) | packaging | answered Q75 (G9, 2026-11-30) | — |
| `marker-kinds` **v+** (G5, G18) | S | — ; before `picture-check`, `chapters-from-markers`, the ducking marks and `subtitles-and-text-editing` | MODEL (`Marker.kind`, `SetMarkerKind`, `ReplaceMarkersOfKind`), TIMELINE-UI (the ruler, the Show and Kind menus), `.kt` (a kind per marker), kt-otio (metadata) | answered Q72, Q89 (2026-11-30); **running** (features-slow) | t4400–t4404 |
| `chapters-from-markers` **v+** | M | `marker-kinds` | MODEL (`MarkerKind::Chapter`, `chapters`), kt-ffmpeg (`OutputFormat.chapters`), EXPORT, DIALOG, kt-cli | answered Q89 (a, 2026-11-30) | t4360–t4369 |
| `save-frame` | M | — (takes the target from `edit-versions` and `frame-format-variants` when they exist); **may start now** | kt-engine `still`, kt-app (encode, the preview menu), kt-cli `frame`, MODEL (`still_of`, a synced still, D13) | answered Q90, Q91 (G20, G21, 2026-11-30) | t4350–t4359, t4392–t4394 |
| `edit-versions` **v+** (revision 2, G14) | L | `frame-format-variants`, `shared-events` | MODEL (deliverable compositions, `Context`, `in_context`, anchors, context overrides), `kt-text` (`wrap_lines`), PREVIEW-UI (Geometry's anchor), SHELL, EXPORT and DIALOG (the render list) | answered Q88 (2026-11-30): no strip above the timeline, adaptive content | t4370–t4389 |
| `speech-voiceover` **v+** | XL | `subtitles-and-text-editing` A (or builds the panel frame), `ripple-and-trim-modes` (`ripple_plan`), `download-library` 2 and 4 (the engines' rows) | MODEL (`Script`, `GeneratorKind::Speech`), new `kt-speech`, kt-media (the take source), the Text panel, the timeline controls (D16), the Library window | answered Q83–Q87 (G13, G15, G16, G19, 2026-11-30) | t4310–t4335, t4407–t4409 |

## Findings while ordering (for the orchestrator)

- **`export-into-surface` is A13**: D6 of `export-host-copy` held it back on "wgpu offers none of that"; wgpu 30 imports dma-bufs. What stays
  unprovable without his card is in its D12; C11's text in `owner-checks.md` takes one sentence more (there).
- **The owner's one key does not let a render be reused after a trim** (rows 1069, cached-final-render D2): the cached render has a key of its own.
- **`hdr-sources-to-sdr` never needed `device-decode-sources`**: a device picture is laid out on the host and takes the same conversion, so there is no
  device twin to write.
- The five changes whose questions had not been put to him are Q66–Q74 now (and flatpak Q75).
- **Stale heads**: none left (the last four were re-read on 2026-11-25).
- t3947 is `motion-driven-params`' alone (`title-word-effects` took t4246). No number is reserved twice (checked by a script over the `TEST` lines of the open deltas, 2026-11-25).
- **A guard worth one loop in `specs-user-path.py --check`**: over `openspec/changes/*/specs/**`, a `tNNNN` of a `**TEST**` line that has no `fn tNNNN_` in `src` and stands in two open changes is red.
  (It would have caught wasm-plugin-host's t3962 and t3963; the numbers in prose stay unread, they are ranges and "spare" notes.)

## Defects of kt-app, kt-model, kt-otio, kt-text, the plugins and the live scripts (spec-features, 2026-11-25)

Audit by reading on `36d751a7`; the cause of each row is written in its State cell of `found-defects.md`. One heading, one
branch, in the order of harm to a person. Test numbers per branch: the spare t4295–t4299, t3544, t3568, t3569, t3999; more
are asked of the orchestrator. Rows run with `audit 2026-11-25` text are confirmed by reading, not by a run.

| # | Branch | Rows | Harm, proof | Areas |
|---|---|---|---|---|
| 1 | `cut-and-unknown-rows` | 80, 838, 49, 48, 115 | **A cut moves a slowed event's pan off its picture; a formula on zoom does nothing; settings of an unknown effect are lost on Save.** One list of curve owners for shift, resolve, check (t4295 cut, t4296 formula on zoom and a link from it); unknown plugin rows round-trip (t4297); the mosh sound's `first` clamp, the pair sync of changed slots only (t4298) | MODEL, the codec sound |
| 2 | `ui-thread-disk` | 370, 371, 640, 917 and what is left of 911/1002 | **The window freezes on a slow disk**: start project before the window, the generator respawn, `save_then` says nothing. Proof: the shim of t1460 around each; the class list in 911 (features-slow runs 911) | `app.rs`, `user_store.rs` |
| 3 | `gestures-and-keys` | 2, 3, 78, 81, 90, 100, 372, 442 | **The fader runs away under the wheel; a hint promises an edge drag; a ruler's top takes the divider; Esc closes the window under a drop-down; names run over.** Each has its cause in the row; one egui-kittest per row (t4299 group) | `meters.rs`, `timeline.rs`, `theme.rs`, `window_shell.rs` |
| 4 | `cells-say-why` | 573, 462, 581, 570 | **The timeline's strip shows another shot near a cut; a cell that cannot complete waits for ever.** The near picture under its own key; one state "not available" (t3544) | `thumbs.rs`, `fx_thumbs.rs`, `reel_preview.rs` |
| 5 | `waveforms-and-numbers` | 13, 916, 6 | **Sound generators draw no waveform; a `synth:` project burns a core for 40 s**; loudness shown unrounded for a new project. Peaks keyed by the event's parameters and built for the shown span (t3568) | `util.rs`, `timeline.rs` |
| 6 | `journal-and-telemetry` | 123, 124, 125, 273 | a path with spaces cut in the journal, no line for an effect added, three `eprintln` into nowhere, a counter late by one activity (t3569) | `tele_journal.rs`, `node_editor.rs`, `telemetry.rs` |
| 7 | `small-decided` | 14, 102 | Noise visible by default (the passport's 0.08 is two levels of 255: nothing; his answer 7: projects with the old default change too); the tests' temp files in tmpfs. t4266 | `fx-video-stylize`, test helpers |
| 8 | `live-verdicts` | 907 (running), 910, 113, 62, 74, 33, 63, 681 | eight scenarios that cannot be red, t804 at its limit, unclipped probes, two processes one screenshot; strings unchecked after the first `#[cfg(test)]` | live scripts, `font_tests.rs`, `finish.sh` |
| 9 | `crate-notes` | 1058, 1100, 1102, 1103, 1104 | text only, with each crate's next edit | CLAUDE.md of the crates |

Not a branch: 105, 112, 133, 161, 162, 254, 255, 684, 685, 769, 816, 818 (a proof plan each, in the row: a red must print a named thing first),
752/780/900/958 (`rest-is-said`), 580 (codec, with `track-stream-stage`), 23/44/192/441/641/837/838 (a change: `preview-canvas-and-gizmos`,
`arm-build`, `shared-events`, `memory-breakdown`, features-slow), 823 (Q81),
19, 395, 400, 671, 672, 680 (by design), 91, 92 (guide text and other programs' keys: with `controls-vegas-tile`).

## Claims of his that nothing covered until 2026-11-25 (oldest first)

| Claim | Now |
|---|---|
| 2026-11-07 answers 1–3 (own tile and VEGAS, fuller code, scale keys) | `controls-vegas-tile` |
| 2026-11-07 answer 6 (told BEFORE the render) | `told-before-render` |
| 2026-11-07 answers 7, 9 (Noise, tmpfs) | branch `small-decided` |
| 2026-11-07 answer 8 (`.ktren`) | `project-extension-ktren` |
| kkt-26.10.27 K7, waves W1–W7 | the seven changes above |
| kkt-26.11.10b K9 (Datamosh keyframes by hand) | `datamosh-hand-keyframes`, his "на будущее" |
| kkt-26.11.17 S6 | `cpu-second-executor`: one task, the measurement (review R4's threshold); the design only above it |
| v26.10 K1 (correlator), K2 (auto-blurring), FUT (MIDI, optical flow, object detection, MCP, links to videos), R2 (tracker dump) | his question marks or "future": no design without his word; K2's blur is `point-tracker` + a blur |
| W5 `luma` by a user's image, W3's per-word | a media row in a transition (F-CMP-002) / `title-word-effects` |
| 23.976, 29.97 and 59.94 as the project's rate (F-SPD-005) | Q81, text ready (29.97 is whole in ticks, the other two are not) |

## Tests of spec-features (this round)

t4256–t4265 and t4267–t4294 are reserved by the changes above; t4266 by `small-decided`; t4295–t4299, t3544, t3568, t3569 by the branches above.
Blocks t4300–t4399 and t4400–t4499 are mine: used t4300–t4308, t4310–t4391, t4392–t4399, t4400–t4409, t4412–t4417 (fx-graph's
`canvas-view-and-pick`, taken from this block), t4420–t4427 (`frame-hold-kinds`), t4430–t4437 (`controls-preset-look`),
t4438–t4447 (`canvas-view`), t4455–t4457 (`space-hold-steady`),
t4458–t4469 (`edge-rate-stretch`), t4470–t4481 (`mass-edge-edits`, 2026-12-07), t4482–t4489 (`partial-repaint`); free t4309, t4410,
t4411, t4448–t4454 (`wand-follow` moved to t4620–t4629), t4418, t4419, t4428, t4429, t4490–t4499. The next block after them is t4500 (spec-engine's, 2026-12-06), then t4600.
Block t4600–t4619 is fx-graph's (the orchestrator, 2026-12-07): used t4600–t4602 (`hover-rest-2`), t4603
(`stage27-reds-a`), t4604–t4605 (`partial-repaint`), t4606 (`window-fold-guard`). fx-graph-outputs keeps the change's
own t4304–t4309 with suffixed cases (t4304b, t4306d–e, t4307b, t4308b–d).
t4540–t4549 (from spec-engine's block t4500–t4599, its free tail) are `program-loudness-levels`' revision for kkt-26.12.09 K4 (the orchestrator, 2026-12-09).
Block t4620–t4639 is features-slow's (the orchestrator, 2026-12-08): `wand-follow` takes t4620–t4629 (moved from t4448–t4454,
which go back to spec-features' free list; its stage S3b, the track and the composition, t4627–t4629). t4630: the process-trace guard (found-defects 1022, branch `stream-stage-own-process`).

Designed 2026-12-05 from the owner's kkt-26.12.05 (spec session): `wand-follow` (H23, M; after `magic-wand-mask`, shares
`point-tracker` D3's matcher), `frame-hold-kinds` (H30, M; the picture kind and Copy frame after `save-frame` D1/D8/D13),
`controls-preset-look` (H35, M; kt-app only). 2026-12-06: `canvas-view` (з5/з6, checklist 31, M; kt-app only; for fx-graph).

## Tests of spec-engine

Third block t4100–t4199: device-decode-sources t4100–t4102, track-stage-preroll t4103–t4104, (t4105 freed by D6),
persistent-cache t4106, simulated-elements t4107, durable-moment-key t4108–t4116, rest-is-said t4117–t4124,
export-into-surface t4125–t4136, track-stream-stage t4137, cached-final-render t4138–t4141, hdr-sources-to-sdr t4142–t4143, t4155–t4156,
rest-is-said t4144, durable-history-and-mix t4145, deadline-thread-priority t4174–t4178, motion-driven-params t4146–t4147, real-3d-groups t4148–t4150, wasm-plugin-host t4151–t4152, t4157–t4158,
openfx-host t4153–t4154. the small fixes t4159–t4172, cpu-second-executor t4173, determinism-relaxed t4180–t4183, project-scale t4184–t4188,
fractional-frame-rate t4190–t4197. Free: t4189, t4198–t4199.
