# Build queue of the open changes

The order in which the open OpenSpec changes (`openspec/changes/*`) go to the chats, **two at a time** since 2026-12-15
(the owner, kkt-26.12.15 L5: "чет там всё рассыпалось-остановилось.. давай потихоньку в два чата тогда работать"; before
it three executors, `docs/orchestrator.md`: "три исполнителя"). The orchestrator owns the file and moves rows as work lands.

Rewritten 2026-12-20 (spec, the reviewer) against orch `2379eed1b40ce3e7a5599195cfbfdc565ae14cb2`, by reading only — no build, no run — on the
orchestrator's word of that day ("The build queue's rewrite — now, against orch `2379eed1`"), which stands on the owner's word of
2026-12-16 (kkt-26.12.16, M3): "Там и другие спеки есть их тоже надо продолжать делать. Они там могут быть не в приоритете раскиданы..
А ты эти еще не доделан...". Before it the file was rewritten 2026-12-17 (`8be2b311`), 2026-11-24 (`286c406c`), 2026-11-30
(`de970e81`, `28e706ac`, `b98d5569`) and 2026-12-06 (`63a6dc64`); the dated updates between the two rewrites are kept, as
written, under their own heading below.

**Where the work stands (2026-12-20, 02:54).** Stage 28 is released — master `0a17e0fc`, kt26.12.17-0a17e0fc — and its
first CI run is read: `windows-picture` was red by two causes (found-defects 855), both cured by the change
`windows-picture-icd-registry`, whose green is the owner's push alone. Two chats work at a time: features-slow writes
`wand-follow` 2.4 (its branch `wand-follow-s3b`, in its turn since 02:15); fx-graph's `testkit-export-engines` waits for the
seat this rewrite holds; mosh-sharp's queue is held for the owner since 2026-12-17, until he discards it.

**What changed since the rewrite of 2026-12-17, and why.**

1. **Seventeen changes left the tables — archived.** The sixteen of table A by mosh-sharp's `archive-16` (orch `80428eed`),
   and `llvm-gate-1187` before them. Seventy became fifty-six: three came in.
2. **Three came in, all built and merged after stage 28's cut** (orch `58ab4a6f`): `ffmpeg-download-keep-first` and
   `forgotten-cache-folder` (features-slow, orch `147efd09`) — the wine runs are done, their archives are text — and
   `windows-picture-icd-registry` (fx-graph, orch `b6ac3286`, `82ed7832`), which waits on the owner's push. They are table A.
3. **`wand-follow` moved from table B to table C.** Its last build task, 2.4, is code of its own — the design's D9
   (`90b4964a`): a second engine, the composition's key, the time-stretch event — not a run or a line. It stays the first
   row of the order, and it is in features-slow's turn now.
4. **The order lost its row 1 and its "before any chat".** `llvm-gate-1187` is spent and archived; the archive of the
   sixteen is done. In their place, before any chat: the owner's push for `windows-picture`'s first green run, two archives,
   and three ticks that stage 28's finish runs paid (`save-frame` 3.3, `space-hold-steady` 3.3, `partial-repaint` 5.4).
5. **`testkit-export-engines` is the new row 2** — the orchestrator's order of 2026-12-20: the first change after stage 28
   for fx-graph (row 1199's defect half). `dot-memo-popups` phase 2 follows it as row 3, `motion-driven-params` after that
   (row 7) — as the old file had them, one row later.
6. **The measurement batch (row 4) is smaller by three tasks** — the finish lines above — and `track-stage-preroll` 3.1
   has its release build now (kt26.12.17-0a17e0fc); `disk-cache-during-play` 5.1 names the owner's C24.
7. **A new row 9: the cure of found-defects 1187 with its witness stand** — a change of its own in mosh-sharp's area: the
   stand first, in the kept image `kinetren-build:ffmpeg-test-22.04`; the README's promise (C30) follows its cure.
8. **`flatpak-flathub` has its CI line**: the first run of master built the sandbox and passed its check — `flatpak-check:
   FFmpeg 7 of runtime 25.08, libx264 + AAC export decoded to its last frame`. It answers 3.3's "not verified on a pushed
   branch" and 2.3's measurement; the ticks are the orchestrator's.
9. **Unchanged**: tables D (28) and E (11), their counts and needs; versions 12–19 of the file are taken, 20 is free.

**How a slot is filled.** At most two chats work at a time: two executors, or one executor and the reviewer; a third
starts when one has ended its turn. Each change is given the AREAS it writes (below). Two changes run together only when
they share no area, or when the sharing is named here and is of different files. A change starts when what it needs
first has merged into orch. A change whose owner question is open does not start. While `finish.sh` holds the machine an
executor gets the propose phase of its next change (reading, documents, specs; no cargo) and "builds allowed" after it.

**One shared thing is allowed in parallel: the `.kt` version number.** A change that "raises the file by content"
takes the next free `PROJECT_FILE_VERSION_*` when it merges. If two land in one stage, the second renumbers at its
merge. These changes are marked **v+**; two of them at most at once.

**The releases this file names.** S25 = kt26.11.30-30d5a54c, S26 = kt26.12.01-c74a16e6, S27 = kt26.12.08-d83b48d6,
S28 = kt26.12.17-0a17e0fc (master stands there; its cut on orch is `58ab4a6f`). "In" in the tables names the release that
carries a change's last merged commit; "after S28" — merged into orch since that cut, for the next release.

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

**Names the tables below use besides these.** A capability in capitals (UI-CONTROLS, DURABILITY, MEDIA-INDEX, AUTOMATION,
VIDEO-FX, DISTRIBUTION, GENERATORS, TELEMETRY, TRANSPORT) means the hot files of that capability's spec in
`openspec/specs/<name>/`; "the plan" is kt-engine's `video.rs` and `video_plan.rs` (the build of a frame's plan); "a
window", "a panel" are kt-app's; "plugins" is `src/plugins/`.

## The truth of every active change (2026-12-20, orch `2379eed1`)

Fifty-six changes are active in `openspec/changes/` (221 are archived). "Tasks" is done/total, counted from each
`tasks.md`. **Three are built and wait for their archive; eight are nearly done; six are started; thirty-nine have a design
and no line built — twenty-eight of them with their proposal ticked, eleven with no task ticked at all.** "Needs first" is
one of: nothing; a run (whose); the owner (what of his); a machine (which); after `change` (an unmerged change). ★ is the
owner's "build now" of kkt-26.11.20 as the old file marked the row.

### A. Built — the archive is all that is left (3)

None of the three needs a chat: two need a commit of text, the third the owner's push.

| Change | Tasks | What is left | In | Needs first | Areas |
|---|---|---|---|---|---|
| `ffmpeg-download-keep-first` | 6/7 | 3.2 the archive, its deltas into `media-index` and `ui-reach` (the wine run is done: 10 of 10 on `23c44268`) | after S28 (orch `147efd09`) | nothing: `openspec archive` after a dry run in a `mktemp -d` copy — both deltas are MODIFIED requirements, they write their whole text over main's | LIBRARY (`ffmpeg_setup.rs`), ui-reach; rows 1047, 1250 |
| `forgotten-cache-folder` | 6/7 | 3.2 the archive, its delta into `media-index` (the wine run is done) | after S28 (orch `147efd09`) | nothing: the same dry run; the delta carries the main spec's hand edit of its requirement | CACHE (`cache_folder.rs`); rows 1049, 1251 |
| `windows-picture-icd-registry` | 12/16 | 3.3 the green run's lines into row 855, row 103 closed; 4.1 `continue-on-error` out; 4.2 the archive; 4.3 `finish.sh` once per stage | after S28 (orch `b6ac3286`, `82ed7832`) | the owner's push: the job's first green run on the real runner — the CI runs on every push of any branch. Not verified until then: the registry read on the runner, PATH alone to the loader, lavapipe on its Windows | CI (`windows-picture`), `dist-check.py`, `dist_guard.rs` (t4645); rows 855, 103, 1205 |

### B. Nearly done — one or two tasks, or runs only (8)

| Change | Tasks | What is left | In | Needs first | Areas | Whose |
|---|---|---|---|---|---|---|
| `disk-cache-during-play` | 11/12 | 5.1: 2.3 again with the cost apart from the gain (the first lap only, the cache emptied before each run) | S28 | a machine with a graphics card — the owner's C24 of `docs/owner-checks.md`; nothing here has one | CACHE (`render_cache.rs`, `mix_disk.rs`), STREAM (segments), EXPORT (encoders), AUDIO | the owner's run; mosh-sharp's lane (his I2, kkt-26.12.06) |
| `geometry-curves` | 4/6 | 2.3: 838's class — a transition's, a camera's, a layer's formula (t3273), a generator's value edit (t3274); 3.1 the archive | S25 | nothing unmerged; a small branch | MODEL (curves), the plan | any; not beside `motion-driven-params` 1 |
| `loop-play-latency-hold` | 13/16 | 1.3 a probe on wine; 3.5 the owner's repeat; 4.2 the "why" after the archive | S25 or earlier | the owner: a wine machine with a sound device (the build container has none) | TRANSPORT, PLAYER | the orchestrator's build; the owner's check |
| `partial-repaint` | 15/19 | 5.1 live `idle` with the damage area printed and a `KT_FULL_PAINT=1` run before it (t4489); 5.3 row 847 closed or narrowed; 5.4 the finish line — stage 28's finish runs were green with it in: a tick; 5.5 is a change of its own | S28 | a run: live `idle` on the heavy showcase | vendored eframe, kt-app (`preview_display.rs`, `app.rs`) | features-slow or fx-graph |
| `save-frame` | 16/18 | 3.2 idle on a project with heavy effects; 3.3 the finish line — paid by S27 and S28: a tick | S27 | a run | kt-engine `still`, kt-app, kt-cli `frame`, MODEL (stills) | the lane that built it |
| `space-hold-steady` | 8/10 | 3.2 live `idle` unchanged; 3.3 the finish line — paid by S27 and S28: a tick | S27 | a run | kt-app transport keys | the lane that built it |
| `track-stage-preroll` ★ | 12/16 | 2.6 the green list; 3.1 the pre-roll's cost by `kt-cli probe --time` on a release build — kt26.12.17-0a17e0fc is in `src/target/dist-out/`; 3.2 the idle check; 3.3 What's new | S27 | a run on the release build | kt-engine audio (`TrackStage`), PLAYER | mosh-sharp's lane |
| `ui-disk-calls` | 4/5 | 4: live — the eight scenarios of 907, `ffmpeg_download`, `recover`, `welcome`, `masks` | S27 | a run: the live rig | kt-app, kt-text, kt-media, the live scripts | features-slow |

### C. Started — some of its build is merged (6)

| Change | Tasks | What is built, what is left | In | Needs first | Areas | Whose |
|---|---|---|---|---|---|---|
| `cached-final-render` | 7/14 | 1.1–2.2 and 3.1 are merged; left: 2.3 (`Tenant::Render`), 3.2 the spans, 4.1–4.3 the window and kt-cli, 5.1 the draft | S28 | nothing unmerged; 2.3 and `cache-blob-store` 2.2–2.4 meet in `cache_folder.rs` (the cache order below) | EXPORT, kt-ffmpeg (`muxer_impl.rs`, `nal.rs`, `gop.rs`), CACHE, DIALOG | mosh-sharp's lane; the owner's A16 |
| `deadline-thread-priority` | 9/16 | sections 1–2 are merged; left: 3.1 the panel's line (t4178), 3.2 the pass's processor wait from `schedstat`, 3.3 D8 on a bare-metal host, 3.4 idle, 4.1–4.3 the close | S26 | 3.1–3.2 nothing; 3.3 a machine: a bare-metal host (steal under 2 %); 4.3 the owner's check (D9) | kt-time `prio`, the new `kt-prio`, PLAYER, `render_cache.rs`, kt-app `audio_out.rs`, `bg.rs`, the performance panel | mosh-sharp's lane (found-defects 933) |
| `flatpak-flathub` | 12/22 | stages 0–1, 2.1, 3.1–3.2 and 4.2 are merged; left: the manifest's tick (2.2 — its file is in the tree and the CI built it), 2.3's record, 2.4–2.5, 3.3–3.4 the commit, GPU in the sandbox (4.1, 4.3–4.4), the Flathub PR (5.2) | S28 (its job ran there) | **the CI showed the job**: the first run of master `0a17e0fc` built the sandbox and printed `flatpak-check: FFmpeg 7 of runtime 25.08, libx264 + AAC export decoded to its last frame` — 3.3's "not verified on a pushed branch" and 2.3's measurement are had, the ticks are the orchestrator's. Left: `make flatpak` on a machine where flatpak is installed; 4.1 the owner: his machines (Intel/AMD and NVIDIA in the sandbox); 5.2 his PR | packaging, CI | the orchestrator's |
| `hdr-sources-to-sdr` **v+** | 13/20 | stages 1–4 (the 8-bit path) are merged (b714b7a2, S25); left: section 5, the 16-bit path, 5.1–5.6 (six sessions) | S25 | after `track-stream-stage` (3/16) and `scopes` (2/11): it doubles what they write; 5.5b an HDR surface | all the core crates; 5.5b vendors egui-wgpu | mosh-sharp's lane; the owner's A25, B4 |
| `program-loudness-levels` | 12/18 | 1.1–4.3 and 5.4a are merged (K4 is in S28: loudness in two layers, the Match loudness window gone); left: 0.2 the owner's answer to D9's question recorded; 5.1–5.5 the auto-level switch of K5 | S28 | 0.2: kkt-26.12.09's line 14 answered it ("nothing levels by itself; an explicit switch turns auto-level on" — task 5.5's own note): a tick when it is written into `docs/user-feedback.md`, or one line to him | kt-fx (the meter), kt-engine, kt-model, kt-app (the meters, the Loudness panel, the render dialog) | features-slow; the owner's K4, K5 |
| `wand-follow` | 7/10 | S1–S4 are merged (S28: the wand follows a moving object, the paths laid in the background during play); left: 2.4 S3b — a composition instance's wand and an event under a time-stretch effect follow (the design's D9, re-worked at `90b4964a`, merge-ok; builds allowed); 3.2 idle with three wands (t4626, live `idle`); 3.3 What's new — the line the release kt26.12.17 lacks — F-MSK-010, the rows | S28 | 2.4 nothing: features-slow writes it now (`wand-follow-s3b`; its next free numbers: rows from 1252, tests from t4807); 3.2 a run: the heavy showcase and live `idle` | kt-fx (`track.rs`), kt-engine (the follow job), kt-gpu (`VideoGpuExec::wand_picture`), kt-model (`Seed.follow`), kt-app (the mask row) | features-slow (the owner's H23, kkt-26.12.05) |

### D. Designed, nothing built — the proposal and the answers are ticked (28)

| Change | Tasks | Needs first | Areas | The owner's word |
|---|---|---|---|---|
| `arm-build` | 3/9 | nothing unmerged (`determinism-relaxed` is archived, 2026-12-17); a machine: an aarch64 runner. An unmerged branch `arm-build` (2026-12-01) holds a first measurement under qemu | the Dockerfile, release scripts, CI | D5 (kkt-26.11.22): Linux aarch64 first |
| `auto-ducking-by-role` **v+** | 3/15 | nothing unmerged — `durable-history-and-mix` and `marker-kinds` are in since S26 | MODEL (`AudioRole`), AUDIO, `track_window.rs` | Q74 (E1, E2), revision 4 |
| `cache-blob-store` | 1/11 | 1.1–1.2 nothing (a new `blobs.rs`, a kt-cli command); 2.x after `disk-cache-during-play`'s archive, on the bench's verdict; the owner: 0.2 `kt-cli cache-bench` on the disk his projects live on | MEDIA-INDEX, `cache_folder.rs`, `mix_disk.rs` | H10 |
| `download-library` **v+** | 3/16 | nothing unmerged (own-data-dir is in); 4.3 with `subtitles-and-text-editing`; 5.2 with the wasm host | the new `kt-library`, `kt-ffmpeg/search.rs`, kt-text, kt-media, SHELL | B3; Q4 answered (G12) |
| `edit-analysis` **v+** | 1/13 | 1.1–1.2, 2.1 and "Find moments" nothing; 4.1 after row 838's class, which is `geometry-curves` 2.3; "speech" after `pause-detection`; stage B after `download-library` | kt-plugin-api (`measure.rs`), kt-media, TIMELINE-UI (the overlay, snapping), links | none open |
| `fractional-frame-rate` **v+** | 1/16 | 1 nothing, a crate after that crate's running branch; 2 in a quiet window between stages; 4 with `project-scale` 2 (one release) | every crate (1), kt-time (2), MODEL, EXPORT, kt-app lists (3), `project_file.rs` (4) | G11 |
| `frame-format-variants` **v+** | 3/15 | nothing unmerged — `preview-canvas-and-gizmos` is archived (2026-11-30) | MODEL (`Project::in_format`), kt-text, PREVIEW-UI, DIALOG | A17 |
| `fx-lens-and-camera` | 2/14 | nothing: the three contracts are in | COLOR-FX, `fx-video-blur`, `fx-video-distort` | W1 |
| `fx-preset-change` | 2/7 | nothing (v2d is merged); before `presets-everywhere` | FX-UI (`node_editor.rs`, `fx_registry.rs`) | A4 (kkt-26.11.20 lines 7–8) |
| `geometry-fx-flex` **v+** | 2/10 | nothing unmerged — `preview-canvas-and-gizmos` is archived | GEOM, kt-plugin-api (`HandleDecl::Rect`), PREVIEW-UI | A24 |
| `memory-breakdown` | 2/11 | nothing | kt-time `mem.rs`, kt-gpu `memory.rs`, SHELL | B12 |
| `motion-driven-params` **v+** | 2/12 | nothing unmerged — `second-source-input` is archived (2026-12-01); not beside `track-stream-stage` 1.2–2.2 | MODEL (`CurveSource::Outer`, `autoplan.rs`), `video.rs`, `video_stream.rs`, AUDIO, FX-UI (`automation.rs`) | B7; fx-graph's, after `testkit-export-engines` and `dot-memo-popups` phase 2 (row 7) |
| `multicam` **v+** ★ | 2/12 | nothing unmerged — `shared-events` is archived (2026-11-29) | MODEL, TIMELINE-UI, `fxstore.rs`, kt-ffmpeg (timecode), the preview | A18 |
| `openfx-host` | 3/15 | after `wasm-plugin-host` (the trial, the faulted kind); 3.3 a machine where the software stack can, else opt-in | the new `kt-plugin-ofx`, GPU (`context.rs`), `kt-fx/plan.rs`, SHELL, FX-UI | D4 (kkt-26.11.22) |
| `pause-detection` | 1/8 | nothing — `ripple-and-trim-modes` is archived (2026-12-08), so Delete may start too | kt-media (`pauses.rs`), a window | N4 |
| `point-tracker` **v+** | 4/17 | 1.2 after row 838's class (`geometry-curves` 2.3); the matcher is in (`wand-follow` S1, `kt-fx/track.rs`) | MASKS, MODEL (`links.rs`), `kt-fx/geom.rs` → `kt_model::placement`, PREVIEW-UI | A20 |
| `presets-everywhere` | 3/11 | after `fx-preset-change` | MODEL `ops.rs`, FX-UI, the user store | E3, E4 |
| `project-scale` **v+** | 2/14 | 1 nothing; 2–3 nothing unmerged (`project-extension-ktren` is built); released with `fractional-frame-rate` 4 | MODEL (`project_file.rs`), kt-otio, SHELL (the open path), kt-cli | G3/G4 |
| `pro-keyer` | 2/10 | nothing unmerged — `chroma-key-upgrade` is in since S25 | COLOR-FX, GPU, `video.rs` (`held_keys`), kt-app (a panel) | A22 |
| `real-3d-groups` **v+** | 3/13 | nothing unmerged — `shared-events` is archived; not beside `scopes` (`engine.rs`) | MODEL, the plan, GPU (`mesh.rs`), GEOM (`pan3d.rs`), PREVIEW-UI, TIMELINE-UI | B10 |
| `scopes` | 2/11 | nothing (v2d is merged); not beside `real-3d-groups` | GPU (`engine.rs`, `display.wgsl`), `compose_queue.rs`, `fx_thumbs.rs`, SHELL | A8 |
| `simulated-elements` **v+** | 3/23 | after `motion-driven-params`; better after `track-stream-stage` 1.2 | the new `kt-sim`, the plan, GPU, MODEL, PLAYER, SHELL | D3 (kkt-26.11.22) |
| `speech-voiceover` **v+** | 2/28 | stage A nothing; stage B after `download-library` 2 and 4; 3.1 with `edit-versions`. 0.4 ("the owner's answers Q1–Q5") is answered since 2026-11-30 (Q83–Q87) — a tick, not a question | MODEL (`Script`), the new `kt-speech`, kt-media, the Text panel, the Library window | G13, G15, G16, G19 |
| `subtitles-and-text-editing` **v+** | 2/15 | stage A nothing; stage B after `download-library` 2 and 4 | MODEL (`Track.sub`), kt-media, the new `kt-speech`, kt-text, SHELL | A11; ★14 |
| `temporal-barrier-3dnr` **v+** | 2/11 | nothing for events; not beside `track-stream-stage` (STREAM); a track's camera after it | STREAM, GPU, `plugins/fx-video-camera` | A21 |
| `title-word-effects` **v+** ★ | 3/9 | nothing unmerged — `shared-events` is archived; not beside another MASKS change | MASKS, kt-text, kt-media, the plan's isolate op | B8 |
| `track-stream-stage` | 3/16 | 1.1 nothing; 1.2–5 after `motion-driven-params` 2; 6 after `durable-history-and-mix` (built) | STREAM (`video_stream.rs`), `video.rs` (`Look`), GPU (one op), AUDIO (`audio.rs`), FX-UI (`track_window.rs`) | A23 |
| `wasm-plugin-host` | 3/12 | nothing; before `openfx-host`; 3.1 with `download-library` 5.2 | the new `kt-plugin-wasm` and `kt-plugin-sdk`, kt-plugin-api (`Decl`), kt-cli, SHELL, FX-UI | B11 |

### E. Untouched — no task ticked (11)

| Change | Tasks | Needs first | Areas | The owner's word |
|---|---|---|---|---|
| `cpu-second-executor` | 0/3 | 1.1 nothing; 1.2 a machine with a card (S7); below the threshold it closes with its numbers | kt-gpu `context.rs`, kt-cli | S6 |
| `datamosh-hand-keyframes` | 0/4 | his word ("на будущее", K9); not beside `track-stream-stage` | STREAM, FX-UI | K9 |
| `edit-versions` **v+** | 0/11 | after `frame-format-variants` (2.1 `Context`, `in_context` from `in_format`) | MODEL, kt-text, PREVIEW-UI, SHELL, EXPORT, DIALOG | G14 |
| `fx-buffer-and-relief` | 0/7 | stage A nothing; stage B's two needs (`fx-graph-dag` 5.1, `shared-events`) are archived | `fx-video-distort`, `fx-video-stylize`, kt-plugin-api (`Decl.past`), `video.rs` | W6 |
| `fx-looks-w2` | 0/9 | nothing; not beside `fx-lens-and-camera` in `fx-video-blur` | `fx-video-stylize`, `fx-video-blur`, kt-gpu tests | W2 |
| `speed-ramp-presets` | 0/4 | nothing | MODEL (`warp.rs`), FX-UI (`automation.rs`) | W4 |
| `timecode-is-text` | 0/8 | nothing | MODEL (`genmedia.rs`, `project_file.rs`), the kt-otio import, `plugins/generators-test` | the owner's answer 5 |
| `title-motion-slots` | 0/4 | nothing; not beside `timecode-is-text` (`gen_ui.rs`) | MODEL (`genmedia.rs`), `gen_ui.rs` | W3 |
| `told-before-render` | 0/4 | nothing: `kt-model/src/lint.rs` is in the tree since `picture-check` (archived 2026-11-30) — it extends it | MODEL `lint`, DIALOG, the export's log | the owner's answer 6 of 2026-11-07 |
| `transitions-w5` | 0/5 | nothing | `transitions-basic`, `transitions-styled`, kt-gpu tests | W5 |
| `voice-presets` | 0/4 | nothing; beside `fx-preset-change` and `presets-everywhere` only as a text merge of the preset file | `fx-audio-modulation`, the factory file | W7 |

## The order for two chats (2026-12-20, orch `2379eed1`)

The rule: what is nearly done first, then the owner's stars (★ of kkt-26.11.20, and his later words: H23, I2, K4, K5),
then by area, so that the two chats of a moment never write one file. Each row says which executor, what it needs
first and why it stands there; "stands beside" names the rows it may run with. The stage's follow-ups are placed as
the orchestrator ordered them on 2026-12-20 — fx-graph: `testkit-export-engines` (row 1199), then `dot-memo-popups`
phase 2; features-slow: `wand-follow` 2.4, its two archives, the row for the 18 `cfg(windows)` warnings; the cure of
found-defects 1187 with its witness stand is a change of its own, in mosh-sharp's area — and the rows below are where
those lists meet the open changes.

**The orchestrator's own, before any chat — text and the owner's push; no slot, no run.**

- **The owner's push, and `windows-picture`'s first green run** (table A). The change is in orch (`82ed7832`);
  the owner pushes master alone (kkt-26.12.20 M2), so the job's first green run is the push of master that closes the
  next stage. On the green: task 3.3 (the run's
  lines into row 855, row 103 closed), 4.1 (`continue-on-error` out), 4.2 (the archive). On a red: the two logs and the
  FFmpeg listing say which of the three unknowns it was (the change's design, "Migration Plan").
- **Two archives** of features-slow's built changes — `ffmpeg-download-keep-first` 3.2 and `forgotten-cache-folder` 3.2:
  the wine runs are done (10 of 10 on `23c44268`); `openspec archive` after a dry run in a `mktemp -d` copy. They
  shorten the list the owner counts by two.
- **Three ticks that stage 28 paid**: `save-frame` 3.3, `space-hold-steady` 3.3 and `partial-repaint` 5.4 — the finish
  line — ran green in the stage's finish runs with their builds in; the version is kt26.12.17-0a17e0fc. The tables count
  them unticked until that commit.
- **The owner's open words**, his to answer: **C29** — the picture after a lost device (found-defects 1188's open part
  waits on it); **C30** — the README's promise for 22.04 and Debian 12 (it follows the cure of 1187, row 9); kkt-26.12.16
  **M3** — the other specs go on: this file is its answer.
- **mosh-sharp's queue** is held for the owner since 2026-12-17 (an obsolete brief stands in its chat): nothing can be
  sent to that chat until he discards it. The rows of its lane below say so; any chat that frees may take them by their
  content.

| # | Row | Executor | What it needs first | Why there | Stands beside |
|---|---|---|---|---|---|
| 1 | `wand-follow` 2.4 (S3b), then 3.2 (idle), 3.3 (What's new, the rows) | features-slow — **in its turn since 02:15** (`wand-follow-s3b`) | nothing: the design is merge-ok at `90b4964a` and builds are allowed; a heavy run and live `idle` for 3.2 | three tasks from its archive; the owner's H23 of kkt-26.12.05; kt-gpu (`lib.rs`: the pass's engine — the GPU area is row 2's too, in other files), kt-engine (the follow job), kt-fx (`track.rs`) and the mask row; its first commit (`3c47b462`, the review's A1 and A2 of `follow-ups-s28.md`) touches `ffmpeg_setup.rs` by seven lines under `cfg(test)` — a text merge with row 3 | 2, 3, 5 |
| 2 | `testkit-export-engines`: the testkit's engines opened as the product's export opens them (`backends`, `backends_many` → `new_for_export`) — row 1199's defect half | fx-graph — **waits for the seat this rewrite holds** | the reviewer's line on `452442b8` (given); a branch of its own — rows from 1206, tests from t4646 (its first draft is parked on `testkit-engine-as-product-fx-graph`, t4644) | the orchestrator's order of 2026-12-20: the first change after stage 28 for fx-graph; a test walks a path the product never walks and pays for it (t3998: 5 min 48 s against 2 min 42 s with no shadow); kt-gpu's testkit — `testkit.rs`, `compiled.rs`, `engine.rs`; row 1's kt-gpu work is in `lib.rs` | 1, 3 |
| 3 | `dot-memo-popups`, phase 2 (tasks 1.1–3.3) | fx-graph, after row 2 | the design's advisories closed (A7–A9 of `docs/reviews/dot-memo-popups-design.md`; A3's words at the archive), then "builds allowed"; t4640–t4643 red first; its branch `dot-memo-popups` (`adfa432e`) | small; kt-app only (`fx_registry.rs`, `node_editor.rs`, `morpher_editor.rs`, `ffmpeg_setup.rs`); it closes row 1200 and rule 10's question | 1, 4, 5 |
| 4 | **The measurement batch**: `disk-cache-during-play` 5.1 (a machine with a card — the owner's C24); `save-frame` 3.2; `space-hold-steady` 3.2; `ui-disk-calls` 4; `partial-repaint` 5.1 and 5.3; `track-stage-preroll` 2.6, 3.1 (the release build is there), 3.2, 3.3 (★) | the first of the two that ends its row | the machine free of `finish.sh`; for 5.1 the owner's run | six changes are one run from their archive, and the runs want the same heavy showcase and the same live rig: one setup, one report, six archives — with row 1's idle check in the same sitting, seven; it writes no source file | any row but 9 (the machine) |
| 5 | `geometry-curves` 2.3 (t3273, t3274), then its archive | features-slow or fx-graph, whichever frees after its row | nothing unmerged; two tests | two tasks from its archive, a small branch — and two designed changes wait on exactly this task: `point-tracker` 1.2 and `edit-analysis` 4.1 (row 838's class) | 3, 4, 6, 8 — not 7 (both write kt-model's curves) |
| 6 | `cached-final-render` 3.2, then 4.1–4.3 and 5.1; 2.3 last | mosh-sharp's lane — its chat is held; any chat that frees, by its content (EXPORT and DIALOG) | nothing unmerged; row 4 first (the machine); 2.3 waits for `cache-blob-store` 2.2–2.4 (the cache order below) | started — 1.1–2.2 and 3.1 are in S28; the owner's A16; EXPORT and DIALOG, which no row around it writes | 5, 7, 8 |
| 7 | `motion-driven-params` 1–2 | fx-graph, after row 3 | nothing unmerged; not beside `track-stream-stage` 1.2–2.2 or row 5 | the orchestrator's next for fx-graph after `dot-memo-popups`; three designed changes stand behind it: `simulated-elements` (23 tasks), `track-stream-stage` 1.2–5 and, behind that, `hdr-sources-to-sdr` section 5 | 6 — with a text merge in `project.rs` if both land in one stage; not 8 (kt-model) |
| 8 | `program-loudness-levels` 0.2 and 5.1–5.5 | features-slow, after row 1 | 0.2 — kkt-26.12.09's line 14 answered D9's question (task 5.5's own note): written into `docs/user-feedback.md`, or one line to him before 5.x | started — twelve of eighteen tasks are in S28; the owner's K4 and K5 (kkt-26.12.09): K4 is released, K5's switch is this row | 5, 6 — not 7 (kt-model) |
| 9 | **The cure of found-defects 1187, with its witness stand** — a change of its own: first a counted stand in the kept image `kinetren-build:ffmpeg-test-22.04` (Mesa 23.2 / LLVM 15: the fault at a test process's exit, in `libLLVM-15.so.1`), then the cure in kt-gpu | mosh-sharp's area — its chat is held; any chat that frees, never beside `scopes` or `real-3d-groups` (`engine.rs`) | the stand: the machine and the kept image (built again by the recipe of `docs/reviews/win-gpu-export.md`, A28, if it is gone); then the change's propose | the product's defect on the stack of 22.04, OPEN since 2026-12-17 with no witness in the CI (the FFmpeg 9 job stands on 24.04 since `37901d32`); the README's promise (C30) waits on its cure | 5, 7, 8 — not 4 (the machine) |

**How the two at a time follow it.** Rows 1 and 2 hold the two seats: features-slow is in row 1; fx-graph takes row 2
when this rewrite's turn ends, and row 3 right after it in the same seat. Row 4 goes to whichever frees first with the
machine free. Row 5 is a small branch for either seat between two rows. Rows 6 and 7 are a pair for the day mosh-sharp's
chat is back — or another chat takes row 6 by its content; row 8 takes features-slow's seat after row 1; row 9's stand
takes the machine when row 4 is not in it. No pair this paragraph names writes one file; the two that would (5 with 7,
7 with 8) are kept apart.

**After the nine**, by area ("ready" = needs nothing unmerged; **v+** — two at most at once):

- **The owner's other star.** ★ `title-word-effects` **v+**: ready since `shared-events` (2026-11-29); MASKS and kt-text,
  beside anything but another MASKS change. ★ `multicam` **v+**: ready since the same day; MODEL and TIMELINE-UI — beside
  an EXPORT, DIALOG or plugins row, not beside row 7 or 8.
- **Ready, plugins and effects — no shared file; the rows for a slot that frees between two big ones.** `fx-lens-and-camera`;
  `fx-looks-w2` (not beside it in `fx-video-blur`); `transitions-w5`; `voice-presets` (not beside `presets-everywhere`);
  `title-motion-slots` (not beside `timecode-is-text`); `speed-ramp-presets`; `fx-buffer-and-relief` stage A;
  `pro-keyer` (ready since `chroma-key-upgrade`, archived 2026-12-17); `temporal-barrier-3dnr` for events (not beside
  `track-stream-stage`); `datamosh-hand-keyframes` on his word.
- **Ready, the interface.** `fx-preset-change` → `presets-everywhere` → `voice-presets`; `memory-breakdown` (SHELL);
  `pause-detection` (all of it since `ripple-and-trim-modes`); `scopes` (GPU `engine.rs`: not beside `real-3d-groups` or
  row 9); `told-before-render` (S); `timecode-is-text`.
- **Ready, the model and the file.** `auto-ducking-by-role` **v+** (ready since S26); `real-3d-groups` **v+**;
  `geometry-fx-flex` **v+**; `frame-format-variants` **v+** (it stands before `edit-versions`); `project-scale` 1, then
  2–3 **v+**; `fractional-frame-rate` 1 crate by crate **v+**, its 2 in a quiet window between stages.
- **Ready, the library and the hosts.** `download-library` **v+** — it stands before stage B of `subtitles-and-text-editing`
  and of `speech-voiceover`, and before `wasm-plugin-host` 3.1; `wasm-plugin-host` (before `openfx-host`);
  `cache-blob-store` 1.1–1.2 (a new file and a kt-cli command — its bench's numbers decide stage 2).
- **Ready, with a machine or the owner in front.** `deadline-thread-priority` 3.1–3.2 now, 3.3 a bare-metal host;
  `cpu-second-executor` 1.1 now, 1.2 a card; `arm-build` (an aarch64 runner; the owner's D5; the branch of 2026-12-01
  holds a measurement); `flatpak-flathub` — its job was green in the first CI run of master; left: `make flatpak` on a
  machine where flatpak is installed, 2.4–2.5, his machines for 4.1, his PR for 5.2; `loop-play-latency-hold`
  (his wine machine with a sound device); `cache-blob-store` 0.2 (his disk).
- **Waiting on an unmerged change.** `point-tracker` 1.2 and `edit-analysis` 4.1 after row 5; `presets-everywhere` after
  `fx-preset-change`; `edit-versions` after `frame-format-variants`; `track-stream-stage` 1.2–5 and `simulated-elements`
  after row 7; `hdr-sources-to-sdr` section 5 after `track-stream-stage` and `scopes`; `openfx-host` after
  `wasm-plugin-host`; the stage B of `subtitles-and-text-editing` and of `speech-voiceover` after `download-library` 2
  and 4; `speech-voiceover` 3.1 with `edit-versions`.

**The file's breaking order (G10, G3/G4, G11, and the v+ rows):** `project-extension-ktren` alone first (name only, version 11 inside `.ktren`).
Then ONE release carries `project-scale`'s record stream and `fractional-frame-rate`'s 360 kHz ticks, so a person imports each project once
(`project-scale` D7, `fractional-frame-rate` D4). **Version 12 is taken** (`marker-kinds`, `PROJECT_FILE_VERSION_MARKER_KINDS`, orch `7b07aab3`), and
`second-source-input` (revision 2) plans 13 with the first `.kt` import door (`project_file::from_older_text`, the `KT_FIXUPS` table): the record
release takes the next free number at its merge, and its upgrade is a row of that same `KT_FIXUPS` table (whichever lands first opens the table;
the other moves to the next number). The **v+** rows before that release take versions by content as before; the ones after it write into its records.

**2026-12-17, against `8be2b311`.** Versions 12–19 are taken (`PROJECT_FILE_VERSION_MARKER_KINDS` 12, `_SOURCES` 13,
`_WAND` 14, `_MATCH_MARKS` 15, `_OUTPUTS` 16, `_HOLDS` 17, `_STILLS` 18, `_WAND_FOLLOW` 19), so the next free is 20,
taken at the merge. Two tasks of the changes themselves still name old numbers — `fractional-frame-rate` 4.1 ("version
12 holds 360 kHz ticks") and `project-scale` 2.3 ("the version 11 reader"): their authors correct them when they start.

**2026-12-20, against `2379eed1`.** The same numbers: versions 12–19 are taken, 20 is free — nothing since stage 28's cut
raises the file.

### The plan's two rewrites: `motion-driven-params` first (kept in short; the long text of 2026-11-29 and 2026-11-30 is in the file's history)

What still stands: `motion-driven-params` 1–2 goes before `track-stream-stage` 1.2–2.2 (both change `layer_src`, `PlanCtx`
and `build_plan`; with the first in, the second adds one line, `OuterPath::first`); `track-stream-stage` 1.1 may run
meanwhile in its own file, its 6.x after `durable-history-and-mix` (built); `motion-driven-params` 3 (`audio.rs`) goes
before `track-stream-stage` 6. `second-source-input` is archived (2026-12-01, format 13), so the re-base it asked for is
in the design already: section 1 is text, section 2's reads inherit `PlanCtx.outer`, section 3's nest key names the
source.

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

**2026-12-17, against `8be2b311`.** `cache-graphs` is archived (2026-12-08). `disk-cache-during-play` is built (2026-12-07,
in S27) with one task left, 5.1 — the measurement in row 3 of the order; its archive follows it. So the order is now:

1. `disk-cache-during-play` 5.1 and its archive (row 3).
2. `cache-blob-store` 1.1–1.2 any time — a new file and a kt-cli command, nothing shared; its 2.2–2.4 after that
   archive, on the bench's verdict.
3. `cached-final-render` 3.2, 4.x and 5.1 before its 2.3 (row 6); 2.3 after `cache-blob-store` 2.2–2.4 so that `renders/`
   is born a `keep` family — or the other order, with `renders/` added to the blob store's D8 list.

"Not together" above stands as it was.

## The updates between the two rewrites (2026-12-17 — 2026-12-20; kept as written, newest last)

The dated paragraphs the file carried above its tables between the rewrite of 2026-12-17 and this one — the thread of
found-defects 1187, stage 28's three finish runs, the first CI run of master. They are history now: where one speaks of
"next" or "owed", the tables and the order above say what stands.

**An update of 2026-12-17 (07:00, orch `ebf1fad8`).** Row 1 of the order is spent and not closed. `llvm-gate-1187` ran
its stands (3 × 64 runs: as is 2 faults, the gate 0, no shadow 0 — a ranking) and was archived (`80e81f65`); then the
FFmpeg 9 job of stage 28's finish run faulted twice WITH the gate (t663, t3444, both at a test process's exit): the gate
did not cure 1187. Its What's new line went again (`52fd41e1`), row 1187 is OPEN, and the stage waits on the job without
the shadow (`22d87c66`: `KT_GPU_SHADOW=0` in `ffmpeg-test.sh`; held by t3686's table, row 854). `win-gpu-export-reds` is
archived too (`de592d49`). The sixteen of table A were archived by mosh-sharp on its `archive-16`: the table stands as
written until that is in orch, and the next rewrite is after it. The two rows below that still speak of the gate's
What's new line carry a note.

**An update of 2026-12-17 (07:35, orch `37901d32`).** The lever is gone: without the shadow the job faulted too (t2151,
on `d18cc1c6`, after `test result: ok`). The FFmpeg 9 test image stands on Ubuntu 24.04 (`cae6abd7`, `37901d32`: the stage
`base-noble`, Mesa 25.2.8 / LLVM 20.1.2 — the host's versions; the release stages' `base` is not touched). Its first job
stopped at the build — t866's array in `dist_guard.rs` is declared with seven elements and holds nine (the review's B1) —
so the stage still has no green: the first green is the job on the fixed tree, the second the finish run's. Row 1187
stays OPEN as the product's defect on the 22.04 family, with no witness in the CI from now on; the words and the
distribution delta are to come (`ffmpeg9-image-noble-1187`, fx-graph). The Dockerfile's change re-keys four CI caches
(`ci.yml:208`, `234`, `289`, `316`): the first CI run after the merge builds both images cold.

**An update of 2026-12-17 (07:55, orch `fefe4dfe`).** The array is fixed (`d349ed8f`), A18 and A19 are code
(`5aa85231`), and the job on the noble image is green — `1013 tests run: 1013 passed, 5 skipped` in 257 s
(`ff9-job-noble-d349ed8f.log`): the first of the two greens. fx-graph's paper — row 1187 with the count, rows 853 and
854, the change `ffmpeg9-image-noble` with the delta of `distribution`, archived — is `634a3716`, merge-ok at the
reviewer's: the merge, then the second finish run, whose FFmpeg 9 job is the second green. The Windows image is all
CACHED under the changed Dockerfile (the orchestrator's trial); the first CI run after the merge builds four caches
cold. Row 1187 stays OPEN as the product's defect on the stack of 22.04, with no witness in the CI: the witness is a
counted stand in the kept image `kinetren-build:ffmpeg-test-22.04`, the cure a change after the stage.

**An update of 2026-12-17 (08:15, orch `56984ccc`).** The paper's advisories are closed (`e012f0a4`: the FFmpeg 9 job
prints its Mesa and LLVM in its first lines, the Dockerfile's comment says what was seen; `ba80d434`: the caveat that
the container's bases are guarded by t866, the pair of versions out of the requirement, the counts, the kept image's
recipe, the distribution design). The second finish run began at 08:05:33 on `56984ccc` (`finish-s28-final2.log`): its
FFmpeg 9 job is the second green of row 1187; the count goes into the row after the run, with the C rows and the
registry, and the guards run again before master.

**An update of 2026-12-17 (09:40, orch `361e1652`).** The second finish run (08:05:33–08:53:39 on `56984ccc`): the
workshop 2831 of 2831, the live 149 of 149, the FFmpeg 9 job green — `1013 tests run: 1013 passed, 5 skipped` in
246.6 s, the pair printed in its first lines — the second green of row 1187 (in the row since `361e1652`). The Windows
job under wine is red by one: t4507 (`program_tests::t4507_the_readout_costs_nothing_at_rest`) — the Play's sound device
fails on the audio thread under wine, and its six-second line lands after the test's wait for rest (row 1204; fx-graph's
`rest-wake-t4507`: the test waits for the device's answer and ages the line, as t4615 does). So: the fix, a wine run,
a third finish run (about 50 minutes), then master and the release builds.

**An update of 2026-12-17 (10:35, orch `c2e43ecc`).** The fix is there — fx-graph's `0622fecc` (branch
`rest-wake-t4507`, row 1204): the test waits for the Play's device answer and for the pause's settle before it reads the
rest, and ages the warning's line as t4615 does; the assertions are as they were. merge-ok at the reviewer's
(`docs/reviews/rest-wake-t4507.md`). The orchestrator's wine loop on that sha (six runs) began at 10:23:42: the first
two green; its count goes into row 1204. Then the merge and the third finish run — both container jobs green, the C rows,
the registry, the guards before master.

**An update of 2026-12-17 (10:50, orch `3e5c8f48`).** The wine loop on the fix: 6 of 6 green; row 1204 completed (the
six runs' worth said as it is; the CI's Linux job as the fourth environment; the wait on any notice left open with its
fix, for a change after the stage — not held for the stage). The fix is merged (`142ef54a`), and the third finish run
began at 10:43 on `3e5c8f48` (`finish-s28-final3.log`, about 50 minutes). If it is green: the owner-checks rows (C28,
C29, C30), the registry's M2, the orchestrator's paragraph, a last reading, then master and the release builds.

**An update of 2026-12-17 (11:55). Stage 28 is in master.** The third finish run (`3e5c8f48`, 10:43–11:30) was green
everywhere: the workshop 2831 of 2831, the live 149 of 149, the FFmpeg 9 job 1013 of 1013 in 247 s (the pair in its
first lines), the Windows job under wine 2815 of 2815. master is `0a17e0fc` — the merge of orch `58ab4a6f`; the
packages `kinetren-26.12.17-0a17e0fc` for Linux and Windows are in `src/target/dist-out/`, their checksums read equal;
the pushing is the owner's. What stays open: found-defects 1187 (the program's defect on the stack of Ubuntu 22.04,
without a witness in the CI), 1188's picture after a lost device (C29), the README's promise (C30 — the owner's word).
The order from here, by the orchestrator: fx-graph — `t4507-device-notice`, `testkit-export-engines`, `dot-memo-popups`
phase 2; features-slow — `follow-ups-s28`, then wand-follow 2.4's code; mosh-sharp's `archive-16` waits for its merge.
The next rewrite of this queue follows that merge.

**The same day (11:55). `archive-16` read ahead of its merge** (`703f9feb`, mosh-sharp's; `docs/reviews/archive-16.md`):
merge-ok — a trial merge with orch's tip is clean, the sixteen archived deltas are word for word the merged main
specs' (58 requirements: 56 equal, 2 removed as intended), no task unticked, validate 75 of 75 in the merged export.

**An update of 2026-12-17 (23:20). The first CI run of master, and the two branches after the stage, read** (orch
`7959160f`; `docs/reviews/ci-first-run-855.md`, `follow-ups-s28.md`, the re-checks of `rest-wake-t4507.md` and
`wand-follow-s4-3.2-design.md`).
- **The first CI run of that master (135374988666): `windows-picture` was red by TWO causes.** 155 of its 187 reds are the
  adapter's — found-defects 855, the loader that ignores `VK_DRIVER_FILES` for an administrator's process; 32 are
  `kt-media::ffmpeg_conformance`'s, which found no FFmpeg on a runner whose job fetches none
  (`.github/workflows/ci.yml:410-468`, beside `windows-test`'s step at `:376-384`). **The change
  `windows-picture-icd-registry` must bring the pinned FFmpeg to the job too**, and its guard read it — with the registry
  alone the owner's push is red by 32 — and at the branch's tip of 23:30 (`8da971d9`, the apply phase) the job still has
  no FFmpeg step. The documents that say "every one" and "one cause" (rows 855 and 103, the registry's
  M1, `orchestrator.md`, the user-feedback entry) are NOT merge-ok until the second cause is in them.
- fx-graph's `t4507-device-notice` (`40537373`): merge-ok — the wait ends on the device's own notice; row 1204's A2 closed.
- features-slow's `follow-ups-s28` (`23c44268`): merge-ok — the guard of 852 (t4800, t4801), `ffmpeg-download-keep-first`
  (1047, 1250; t4802, t4803), `forgotten-cache-folder` (1049, 1251; t4804–t4806); no number collision with orch — the
  conflict in `docs/found-defects.md` is orch's rows 855 and 856 beside the branch's 1048, keep both; three advisories.
  wand-follow 2.4's design re-worked in it (`90b4964a`): merge-ok — F1 closed by the fifth scenario and t4636, A1–A6
  taken; builds are allowed for 2.4's code.
- The order stands: these two branches merge, then `archive-16`, then fx-graph's `windows-picture-icd-registry` (with
  the FFmpeg step — its sha comes to review), `testkit-export-engines`, `dot-memo-popups` phase 2; features-slow's
  wand-follow 2.4 code. The next rewrite of this queue follows archive-16's merge.

**An update of 2026-12-20 (02:32). Three days later — the merges by the verdicts, and the change of the picture job
read** (orch `4688b013`; `docs/reviews/windows-picture-icd-registry.md`, the re-checks of `ci-first-run-855.md` and
`stage-28-close.md`).
- Merged since, all by the verdicts: `33ca2977` (`t4507-device-notice`), `147efd09` (`follow-ups-s28`), `7ac72305` (my
  branch through `50811add`), `80428eed` (**`archive-16`**: sixteen changes archived, their deltas in the main specs;
  validate 77 of 77 on orch), `4688b013` ("продолжаем" registered). 55 changes are active on orch.
- **fx-graph's `windows-picture-icd-registry` (`27b02b19`): merge-ok — both causes of found-defects 855 are in the job.**
  The FFmpeg step and its two variables as `windows-test` has them; lavapipe's manifest in
  `HKLM\SOFTWARE\Khronos\Vulkan\Drivers`; two probes before the tests; the guard `check_windows_picture` and t4645's
  twenty-seven cases; by script in an export: `dist-check --check` exit 0, validate 78 of 78. A1: the `vulkaninfo` step
  writes its log one above the workspace, so the artifact will not hold it (the job's log will) — two words and one
  string of a case. **What only the owner's push tells:** the registry read on the runner, PATH alone to the loader,
  lavapipe on its Windows Server 2025 — then tasks 3.3 and 4.1–4.3 (row 103 closed, `continue-on-error` out, the archive).
  Merged as `b6ac3286`; **A1–A3 closed by fx-graph's `icd-registry-advisories` (`452442b8`): merge-ok** — the log where
  the upload reads it, a guard check with six cases more (t4645: 33), the delta's two sentences gone, the Risks' line.
- fx-graph's `whats-new-dot-word` (`3c19cbf3`): merge-ok — the gap of the stage's close is half closed (the dot's word;
  the wand's "Track its region" waits for features-slow's branch).
- The orchestrator's documents (`40cecf88`: my F1 in rows 855 and 103, the registry's M1, `orchestrator.md`,
  `user-feedback.md`, with the lesson; `4688b013`): merge-ok; two lines for the words.
- **The order now:** these merge; fx-graph — `testkit-export-engines` (rows from 1206, tests from t4646), then
  `dot-memo-popups` phase 2; features-slow — `wand-follow-s3b` (2.4's code: A1 and A2 of the design's review are in at
  `3c47b462`). mosh-sharp's queue is held for the owner. **This queue's rewrite against `4688b013` is next** — it
  starts when no sha waits: the sixteen archived leave the tables, the new changes come in, the order for two chats is
  written as it stands.

**The sections of the old file.** Kept under their names, their text as it stood: "Areas", "Findings while ordering",
"Defects of kt-app…", "Claims of his…", "Tests of spec-features", "Tests of spec-engine" (each with a dated line
saying what was added). "The cache changes as one order" is kept with a dated update. Renamed, their matter carried
into the new ones: "Running now" and "Built: to archive, not to build" → "The truth of every active change";
"Next ready row per free area", "Recommended, as a slot frees" and "Order after that" → "The order for two chats";
"The plan's two rewrites" is kept in short (its `second-source-input` half is history: archived 2026-12-01). New: "What
the old file said and what it cost". A change now has one row, not two or four.

**2026-12-20, 03:55 (the orchestrator): the owner answered the two questions of stage 28** (kkt-26.12.20 M4, M5;
`docs/owner-checks.md` › Answered). C29 — "c29: написать": the preview's place says in words that the graphics device
is gone, not the last frame alone — **a new change `lost-device-words`, fx-graph's, after `testkit-export-engines`
(row 2)**: found-defects 1188's open half, the catalog's words (`video_fx_none`, `video_fx_lost`), a What's new line,
the UI checklist. C30 — "c30: оставить": the README's promise stays as it is and the matter is not brought to him
again; the cure of found-defects 1187 (row 9) stays our work. And his "я жду" (M3): the stage closes in the default
order — after `wand-follow` 2.4 and `testkit-export-engines`.

**2026-12-20, 09:50 (the orchestrator): the disk, and where the stage's rows stand.** The data disk stood at 100 % from 04:50 (kkt-26.12.20 M6, M7): the orchestrator had pruned nothing since the move to ZCode; 154 GB were free by 06:07 (the rule in `docs/orchestrator.md` › Disk now: `df` at the start of every turn, a floor of 60 GB). **Row 2 done:** `testkit-export-engines` (`83d0a461`) merged as orch `d5eb26c1`; its advisories and its archive (`0f56f335`) as `48b281ad`. **Row 1:** wand-follow 2.4 is built — `545e71e4` on `wand-follow-s3b`, orch in, the two archives of `follow-ups-s28` with it (`d885be5e`) — and a race of its own pass was found and cured before the merge (`f4047457`: the count that says done comes last — found-defects 1254; t4628 was red 6 of 900 runs, 0 of 2520 now). Under wine its 20 tests pass, and t4627 and t4624b skip by their own reason: the Windows container has no Vulkan driver, so the door `wand_picture` is first checked by the CI's `windows-picture` job. With the reviewer since 09:41. Tasks 3.2 (the idle check on the heavy showcase, t4626) and 3.3 (What's new, F-MSK-010, the H23 row, the OTIO lost-list row) are open; the reviewer says whether they precede the stage's finish run. **`lost-device-words` (C29):** the design `6da4f133` merge-ok, builds allowed at 09:45 — the apply is fx-graph's now; it enters stage 29 only if its sha comes before the finish run starts, else it follows the stage. **Outside the rows, built and waiting for its review:** `win-check-warnings` (features-slow: the 18 warnings of the Windows type-check are out — found-defects 1253). **For after the stage, the orchestrator's decision on features-slow's question of 09:20:** the Windows type-check takes `-D warnings`, so that the list of warnings becomes a check — a small change of `windows-test.sh` with its case in the guards.

**2026-12-20, 11:30 (the orchestrator): `win-check-warnings` is in orch.** Merged as orch `a7e3e48f` (`f518f6ed`, features-slow's; the review `docs/reviews/win-check-warnings.md` merge-ok with two advisories of words — the counts of found-defects 1253 and two blank lines in `reel_preview.rs` — which stay with features-slow for its next touch — one commit on top of `wand-follow-s4`, so that it merges once: the rows 1252–1256 of found-defects are where a second branch would meet that one). It enters stage 29. The merged tree: `cargo check --workspace --all-targets` rc 0, the four guards rc 0, `openspec validate` 76 of 76. What still stands before the finish run: wand-follow's tasks 3.2 and 3.3 (features-slow's chain of verification is running at 11:30; then the reviewer). The Windows type-check's `-D warnings` follows the stage, as decided at 09:50.

**2026-12-20, 12:10 (the orchestrator): wand-follow 3.3 and the harness's half of 3.2 are in orch** (`0fbd0606`, features-slow's `36cb1953`; the review `docs/reviews/wand-follow-s4.md` merge-ok). By the reviewer's reading the live `idle` with the three wands and D9.4's numbers on the heavy showcase go FIRST AFTER stage 29, before the archive of wand-follow: the task 3.2 stays open and the card says so; features-slow builds them on `wand-follow-s5` meanwhile (no builds while the finish run stands). The review's advisories after the stage: found-defects 1257 (the cells' key and the row's width), 1258 (the follows cache keyed by an address), 1259 (the clone at each draw); row 1254's stale sentence goes with the merge of `3beb47ce`. The owner's C31 says what is not checked yet. The finish run of stage 29 starts on this tree.

**2026-12-20, 18:00 (the orchestrator): the finish run of stage 29, and what it found.** The run on orch `2d65d36f` (12:33–14:31, 7065 s): the build 248 s; the workshop tests 2856 of 2856 (21 skipped, 706 s); live 150 of 150 (1533 s; the coverage 623 places, 543 touched, 80 with the mouse never touched); the FFmpeg 9 job 1026 of 1026 in 300 s; the Windows job under wine RED — 2840 run, 2838 passed (9 leaky), 2 failed, 20 skipped (846 s): t4649 and t4652 of `lost-device-words`. The cause (fx-graph, found-defects 1209): the tests measured the no-device words by the picture's rect; under wine no picture is ever painted and the rect is `NOTHING`, while on Linux a device stands first and the rect of the painted picture stood in for the canvas; in the product the rect went on answering where a forgotten picture had stood. The cure resets the rect with the picture and measures the words by the canvas the product notes (`preview.picture`). The wine stand on the cure: 5 of 5 (t4648–t4652). The cure is `71ad3c16`; the review `2598646e`. **The Windows job alone on the final code** (the probe merge `28d1f320`: the code of the final tree — after it only documents changed): the first run 17:51–17:59 — `2840 tests run: 2839 passed (4 leaky), 1 failed, 20 skipped`, the one red `kt-cli::cli t727_probe_reports_conform_geometry` by the litter of its own earlier run (found-defects 1210; five folders removed from the stand's Temp); the second 18:04–18:10 — **`2840 tests run: 2840 passed (3 leaky), 20 skipped`**, 322 s (log `<notes>/wine/s29-win2-28d1f320.log`). By the review's reading the jobs suffice for the stage's merge: this job, kt-app whole on Linux (967 of 967 on the same content, the author), the live scenario `no_device_words` on the final tree, finish.sh's guards on it; what stays reading, not running: the other live scenarios and the other crates' tests — their sources are the first run's, kt-cli excepted by name: its 36 tests of `dist_guard.rs` read `app.rs` and `layout_tests.rs`, which the cure touched — they passed in the Windows job on the final tree (36 of 36) and on Linux on it: 122 of 122 (1 skipped, 102 s) (log `/tmp/kt-handover/ktcli-9da30ca6.log`).

## What the old file said and what it cost (2026-12-17)

- **Its premise.** "Three at a time" — since 2026-12-15 two chats work at a time (kkt-26.12.15 L5).
- **Rows of changes that are archived.** `second-source-input` (2026-12-01; it stood in two rows to 2026-12-06),
  `marker-kinds` (2026-12-01; "running (features-slow)" in two rows), `magic-wand-mask` (2026-12-01), `chapters-from-markers`
  (2026-12-01), `picture-check` (2026-11-30), `preview-canvas-and-gizmos` (2026-11-30), `rest-is-said` (2026-11-30;
  "running"), `ripple-and-trim-modes`, `mass-edge-edits`, `edge-rate-stretch` (2026-12-08), `cache-graphs` (2026-12-08),
  `fx-graph-outputs` (2026-12-09). They were done; the file went on listing them as "running" or "next".
- **A change that waited on another one already merged — days with no build.** The "Needs first" column kept the old
  dependencies after they were built:
  - `auto-ducking-by-role`: after `durable-history-and-mix` and `marker-kinds`, both in S26 (2026-12-01) — ready for
    sixteen days, the row still says "after";
  - `pro-keyer`: after `chroma-key-upgrade`, in S25 (2026-11-30) — seventeen days;
  - `multicam` ★, `title-word-effects` ★, `real-3d-groups`, `frame-format-variants` (also after `preview-canvas-and-gizmos`,
    2026-11-30), `geometry-fx-flex` (the same), `temporal-barrier-3dnr`: after `shared-events`, archived 2026-11-29 —
    eighteen days, two of them with the old file's ★;
  - `pause-detection` (its Delete): after `ripple-and-trim-modes`, archived 2026-12-08; `arm-build`: after
    `determinism-relaxed` 2, in S26; `track-stream-stage` 6: after `durable-history-and-mix`, built; `fx-buffer-and-relief`
    stage B: after `fx-graph-dag` 5.1 and `shared-events`, both archived; `cache-blob-store` 2.x: after
    `disk-cache-during-play`, built 2026-12-07.
- **Rows whose owner question is answered.** The old file's one open question — "except `flatpak-flathub`'s dependence on
  `hw-encode-context`" — was void when it was written: `hw-encode-context` was archived on 2026-11-04, and
  `project-extension-ktren` (the MIME file) is in since S26. `speech-voiceover` 0.4 ("the owner's answers Q1–Q5") is
  answered by the old file's own column since 2026-11-30 (Q83–Q87: G13, G15, G16, G19) — to be checked against the
  design's Q1–Q5 once, then ticked.
  `program-loudness-levels` 0.2 (D9's open question) is answered in substance by K4 and K5 of kkt-26.12.09 — the task
  is to write them in.
- **A change named in many rows, and twice as a row of its own.** Counted in the old file's tables: `marker-kinds` in
  nine rows, `cached-final-render` in seven, `durable-history-and-mix` in seven, `motion-driven-params` in six,
  `second-source-input` in five, `determinism-relaxed` and `chroma-key-upgrade` in four, `deadline-thread-priority` and
  `track-stage-preroll` in three — mostly as another row's "after", long after they were built. Rows of a change's own
  that stood twice: `marker-kinds` ("running" in two tables) and `hdr-sources-to-sdr` (stages 1–4 and stage 5, one
  change). A reader could not tell which row was true; each change has one row now.
- **Built and not archived — the cost is the length of the list.** Sixteen changes (twenty-three per cent of the active
  list) have nothing to build; ten have been ready since S25, 2026-11-30 — three releases. The owner counts "the other
  specs" and sees them. The branch `archive-disk-chroma` (2026-11-30) holds the archives of `chroma-key-upgrade` and
  `ui-disk-calls`, made and never merged.
- **The measurement tasks of six changes lay in six rows** (idle checks, live scenarios, one probe), each "a run, not a
  slot", with nobody to run them together. One day of the machine closes all six (row 3).
- **Numbers gone stale in the changes' own tasks** (not this file's to edit; for their authors): see the breaking order
  above.
- **The test blocks** of the two "Tests" sections predate 2026-12-16; the blocks since then are added there.
- **"Stale heads: none left"** (the old "Findings", re-read on 2026-11-25) is not re-verified: the proposals of the
  thirty-nine unbuilt changes were written against trees three to four weeks old.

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

**2026-12-17 (spec), against orch `8be2b311`:**

- The count is 70 active changes, not 69 (M3's row): 70 folders beside `archive/` (202 archived).
- By tasks: 16 built and unarchived, 10 nearly done, 5 started, 28 designed, 11 untouched. A quarter of the list the
  owner counts is finished.
- master is stage 27 (kt26.12.08-d83b48d6): nine days of orch are unreleased; among them `wand-follow`,
  `cached-final-render`, `partial-repaint` and the gate of 1187.
- One day of the machine closes six changes (row 3 of the order): every idle check and live scenario they lack wants
  the same heavy showcase.
- `geometry-curves` 2.3 is two tests and the key of two changes (`point-tracker` 1.2, `edit-analysis` 4.1).
- Two branches hold work that never reached orch: `archive-disk-chroma` (2026-11-30 — the archives of
  `chroma-key-upgrade` and `ui-disk-calls`) and `arm-build` (2026-12-01 — a first aarch64 measurement under qemu). The
  first is stale in part (`ui-disk-calls` has its task 4 open); the second belongs in `arm-build` 1.2's design.
- No guard reads this file: none of `features-index.py`, `live-coverage.py`, `specs-user-path.py`, `ktprompts-index.py`,
  `dist-check.py` nor any other script of `src/scripts` names it. Nothing checks a row against `openspec/changes/`, and
  the counts above were made by hand. One loop in `specs-user-path.py --check` would hold them: a change named in a
  table of this file that is not in `openspec/changes/`, and an active change with no row.

> Kept from the old file as it stood (spec-features' audit of 2026-11-25, by reading on `36d751a7`); not re-read on
> 2026-12-17. The state of each row is in `docs/found-defects.md`.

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

**2026-12-17:** `controls-vegas-tile` and `project-extension-ktren` of this table are built (table A); its last row
(23.976, 29.97 and 59.94) is `fractional-frame-rate` 3 and 5.2 (table D); the seven waves W1–W7 and
`datamosh-hand-keyframes` are in tables D and E, none of them built.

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
t4540–t4550 (from spec-engine's block t4500–t4599, its free tail) are `program-loudness-levels`' revision for kkt-26.12.09 K4 (the orchestrator, 2026-12-09).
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

**2026-12-21, 06:40 (the orchestrator): the CI after the owner's push of stage 29, and what it is.** The run of master `ddbc7f7f` (his file `fails/26.12.20/ci-fail.txt`, the tail of `windows-test`; kkt-26.12.20 M9): two jobs red, `test` (Linux) and `windows-test`. Read, reproduced and registered — found-defects 857–860.
- **`test`: t4501 is a race of the product, not a slow runner.** 8 copies of its binary on 2 CPUs: 2 hangs in 60 launches, each until the 600 s deadline; the same time alone, 1.15 s. A probe printed the state: a seek while playing inside a pass of the audio-render thread — the pass pushes the old place's bursts after the seek, the consumer has drained the flush, the ring stays full — and the test's fake device never frees it (its gate by what it heard before the seek). In the program: up to 341 ms of the old place after a seek. Ordered: features-slow — the fix in the engine and in the test's device, a test that forces the race, the stand's 2000 runs; then the CI's `test` command under a runner-like stand (4 CPUs) for the rest of the job's reds.
- **`windows-test`: the first complete run on the real runner.** On 12-17 the job ran no test (row 856); what was green before was the wine stand's. Twelve reds, three causes: ten kt-gpu tests that build a context on WARP and meet the engine's refusal (858); the `pow` of UCRT, the numbers of row 1191 (859); `t4455` died by an access violation with no stack in the log (860). Ordered: fx-graph — the doors of kt-gpu's tests (858) and the `pow` class (859) after the propose of `video-device-recovery`; the job keeps WER's evidence for 860 (a dump, the event log) — the next push of master, and only that, tells the module and the line.
- **What the owner can give:** the `test` job's log (its artifact `nextest-log` of the failed run) — the names of its other reds stand nowhere else.
- **Archived since (the audit's list A, the owner's M8 з4):** `geometry-curves` and `ui-disk-calls` — orch `dab94fb7`; review `docs/reviews/archive-a.md` merge-ok. Their rows of the table (`geometry-curves`, `ui-disk-calls`) and of the order (rows 4 and 5) are history until the next rewrite of this queue; 52 changes are active, 228 archived. `loop-play-latency-hold` waits for the owner's answer (its probe moves to owner-check C17), `windows-picture-icd-registry` for a green run of the CI's `windows-picture`.
- **The audit's list D, walked by trial merges (the same morning):** `windows-check-refuse-warnings` (`99c2b2b1`) merged as a propose — orch `1dafa88d`, review `docs/reviews/windows-check-refuse-warnings.md` merge-ok as a propose; its apply in stage 30 after found-defects 858–860, with A1–A5 (the real runner and the third caller, the guard's slice to the first exit, t4653's `option_env!(RUSTC)`, vendor/eframe's `missing_docs`, two words). The six review files of other reviewers' branches are on orch (`2cec0551`). Four branches conflict with orch and want an executor: `autosave-rest` `563d51fa` (`app.rs`, `idle_tests.rs` — the fix of found-defects 1110: first whether its class is alive, a live `edit_drag` on today's tree), `arm-build` `c7a0eeb6` (`packaging/Dockerfile`), `dot-memo-popups` `adfa432e` (`docs/found-defects.md` alone), `archive-disk-chroma` `41fe05b2` (to drop, as the audit says).
- **Found-defects 857 is fixed in orch (`398d4eab`, 09:05):** features-slow's `seek-in-pass-857` (`2534281f`, rows `2e024ed0`) merged by the review's word (`docs/reviews/seek-in-pass-857.md`, merge-ok `6a419355`): the fill loop reads the generation around each push, t4813 lands a seek inside a running and a start's pass, t4501 by the stand 2000 launches and 0 hangs, kt-engine whole 729 of 729. Advisories A1–A5 are words owed at the next touch of the rows; A5 — the Internal table's rows are of several widths by history (253 rows of six cells under a header of five, and others of three to eight): one shape for every row by script is NOT ordered. Row 1260 (a pass the device keeps up with never ends) is open. **The CI's `test` job then has one known red cured; the rest of its reds wait for the job's log or for order B** (the CI's `test` command under a 4-CPU stand on the fixed tree, features-slow's, running). fx-graph's rows 858–860 stand at `501c04ad`, at the review's.

- **Found-defects 858, 860 and 1212 are in orch (`d5d47727`, 10:45):** fx-graph's `windows-test-real-runner` (`501c04ad`) merged by the review's word (`docs/reviews/windows-test-real-runner.md`, merge-ok `068abbdf`; the conflict in the rows resolved by the reviewer's file, A1 and A2 taken in row 858). The orchestrator's wine stand on that commit (10:32, 17 tests): 16 green - the ten of row 858 (by the no-adapter door: the container has no Vulkan), t4656, t4657, t4658 - and one red: **row 859 is NOT cured** - `t4181` fails at its own line of the classes (`math.rs:174`: left `(2, 700, 700)`, right `(2, 2, 700)`): `bound()` gives 700 to every `pow(` under `cfg!(windows)`, the line expects `pow(2, x)` at two, as the sweep measures it (1 ulp at the worst, on the stand and on the runner). The row says so; ordered to fx-graph as one commit with A3-A8, from orch after the row; the stand repeats t4181 on it before its merge. Row 1212 (t3239's flake) is ordered with it. Lesson: a line that reads differently under `cfg!(windows)` is said green by the stand alone - its result is written into the row before the merge stands, and its red is either cured on the branch or named in the row as open.
- **The propose `video-device-recovery` is in orch (`00460698`, 12:02) with its review (`b1efff94`):** merge-ok as a PROPOSE (`docs/reviews/video-device-recovery.md`, `c34abb46`): A1-A8 are to be taken into the design and the deltas before the apply's first line of code - A1 the class of what a process keeps on a device is not walked to its end (the stream front and its holder, the compute host, `shadow_dev`), A2 the doors into the device are eight of more than twenty, **A3 the place blinks as designed - the class the owner forbade at C33**, A4 the block is built by the callback's thread, A5 the stand-in's counters are the process's (a third live scene is the orchestrator's word), A6 `DeviceLost { message }`, A7 the headless rebuild's trigger, A8 row 332's note - and A9-A13 words (A13: What's new and the owner's check say that a real loss of the window's own device, where the preview shares it - Vulkan, DX12, Metal - still ends in the crash window, D11). The design's revision is ordered to fx-graph as one commit of documents after `windows-test-followup`; the reviewer reads it; the apply is stage 30 by the orchestrator's word, its rows from 1214 (1213 is `dot-memo-popups-port`'s, in flight).
- **The audit's list D, closed a little (12:05):** `archive-disk-chroma` (`41fe05b2`, an archive of ui-disk-calls and chroma-key-upgrade of 11-30, both archived since by another way) is dropped - the commit stays in the repository's store under its sha until git prunes it. `autosave-rest` (`563d51fa`, the fix of found-defects 1110 - the live `edit_drag` red on its first try) conflicts with orch in `app.rs` and `idle_tests.rs` (`git merge-tree`); the fix's names stand in no file of today's tree, and the executors' lesson of 2026-12-20 - a dirty project asks a frame every 30 s - says its class is alive: ordered to features-slow after `pass-head-1260`, by content on a fresh branch, with a live `edit_drag` first.
- **The owner's answers of 12:20 (kkt-26.12.20 M10) - four decisions, taken at once (12:55):** (4-A) `video-device-recovery` is applied as proposed, and What's new and owner-check C32 say that a real loss of the window's own device still needs the program's restart (the review's A13); the window recreated in the same process is a change of its own, opened when a trace of a real loss exists. (The CI job's log) the ask is withdrawn - he has nothing to push, and no push is asked for a log: the job's Linux command ran here twice under the CI's flags (2857 of 2857), its one known red (857) is cured, the rest is read at the push that closes stage 30. (1) **`loop-play-latency-hold` ARCHIVED** (`openspec/changes/archive/2026-12-21-loop-play-latency-hold`; its `transport` requirement deployed by text - additions only, dry run in a temporary copy first; the "why" is in `openspec/specs/transport/design.md`); its wine probe on a machine with a sound device is owner-check C17's now, found-defects 16 stays open until his answer; 53 active, 228 archived. (2) F-RES-009 ("it does not open my file") is proposed first, F-CLR-001 and F-CLR-002 after it: ordered to features-slow as a documents turn after `pass-head-1260` (`/tmp/kt-handover/order-features-slow-1250.md`); the two colour cards are ordered to fx-graph after the device's apply - their apply comes after hdr's 16-bit path. (3) `point-tracker` is proposed anew on top of the wand (its design's revision 4) - the same documents turn. features-slow's queue after it: `autosave-rest` by content, then s5. The reviewer's re-check of the propose's tip `ae424720`: merge-ok (`0cfb776c`; its C1-C3 are added to fx-graph's order of the design's revision).
- **The port of `dot-memo-popups` is in orch as a PROPOSE (`712b57c1`, 14:02) with its review (`3c0ca9fb`):** fx-graph's `dot-memo-popups-port` `0761e429` (the branch `dot-memo-popups` `adfa432e` carried onto orch by content: the change's folder, phase 1 with nothing built of the product - the doc comments of `hint()` and `hint_when`, kt-app's rule 10, t4613's floor of 66 and its door `BARE_POPUPS = 7`, the `preset_factory` line of five catalogues; rows 947, 1200-1203 and 1213), merge-ok as a PROPOSE (`docs/reviews/dot-memo-popups-port.md`, `12249c6e` + `ba5cde34`: the port is the old branch's content to the line; A7-A9 of 12-17 taken by letters); the conflict in the rows resolved by the reviewer's file. `cargo check -p kt-app --all-targets` on the merged tree rc 0, validate 76 of 76, six guards rc 0; 54 active, 228 archived. Four advisories in words are for the apply (rows 1200-1203 six cells under five columns; the design's header with its date; the floor equals the count; the follow-up's brief names the wrong owner of 1213). The apply (phase 2) waits for the orchestrator's word - stage 30, with `video-device-recovery`'s apply and `windows-check-refuse-warnings`'s.
- **2026-12-22, the night and 02:25 - the disk and the chats.** The app was restarted about 00:35 and again about 01:35: each restart cut the three chats' turns and dropped the queued orders (`fault.command.inputDiscardedOnRestart`, `interrupted`); both times I resent the same orders - fx-graph: the tail of order 4 (arm-build-port `7c40d789` → `c82a7801` → `3afc64b2`: the measurement under qemu, 10 of 495 audio cases moved, 13 of 14 tests hold; row 1214) and `windows-test-followup`; features-slow: `pass-head-1260` (a WIP commit `60608427` of item 1, parked unverified, to be unfolded into one commit) and then order D (F-RES-009 + point-tracker r4); the reviewer: `arm-build-port`. **The disk, by the owner's words of 02:05 and 02:25 (kkt-26.12.22):** 52 GB free at 00:37 on the data disk → 105 GB at 02:25 (fx-graph's cross build 21 GB, features-slow's `incremental` 11 GB, the image `kinetren-build:aarch64` 2.7 GB, Docker's unused build cache 26 GB by his "в.1. удалить"); the root disk 16 → 36 GB free (`/tmp` of the agents 8 GB, uv and pip caches 9.6 GB by his "в.2. удалить"; snap and the journal his hands). Standing: fx-graph's script `aarch64-test.sh` let its 21 GB build run at 78 GB free - `NEED_GB` is ordered by the fact; the executors get no `rm` in their commands (a prompt waiting for the owner's click stood two chats for twelve hours on 12-21).

- **`arm-build-port` is in orch (`ac3ab4c2`, 02:44) with its review (`5f4dc7eb`):** fx-graph's `15de0380` (six commits from orch `ec1929e5`: the design's revision 3; the instrument made anew - `src/packaging/Dockerfile.aarch64` and `src/scripts/aarch64-test.sh` as `windows-test.sh` is, with the door of its own target and of the disk's floor - a first run takes 24 GB - and its seven `-e` keys in t3686 and the guard; the measurement under qemu - 10 of 495 audio cases moved, nine within their classes and one out, frames not measured; rows 1214 and 1215), merge-ok as a PROPOSE + INSTRUMENT + MEASUREMENT (`docs/reviews/arm-build-port.md`: two findings of the sha sent were cured by the author at `3afc64b2` before the review's word; A1-A9 and the words are for the apply - tasks 1.1-1.4 wait for the owner's word about a runner; **the next rows start from 1216**). The conflict in the rows resolved by the reviewer's file. `cargo check -p kt-cli --all-targets` on the merged tree rc 0; validate 76 of 76; seven guards rc 0. Not run on the merged tree: t3685, t3686, t834, t835 - they ran 4 of 4 on the author's tree, which lacks orch's WER steps; their first run on the merged tree is the finish run of stage 30.
- **2026-12-22, 16:52 - the owner: "я уже могу пушить мастер? и почему опять работа встала? чаты опять ничего не делают."** (kkt-26.12.22 M3; the CI he pasted at about 03:00 is the same run of master `ddbc7f7f` of 12-20). The stall was the orchestrator's: at 03:08 my turn ended with a question to him (A or B) and no waiter, and four finished branches - fx-graph's `windows-test-followup` (03:41), mosh-sharp's two proposes (04:08), features-slow's `pass-head-1260` (04:55) - stood twelve hours; the app had not restarted. Two rules went to every chat at 16:58 (`docs/orchestrator.md` › In ZCode): a chat ends its turn by sending its report to the orchestrator, and a question to the owner stops nothing that does not depend on it. **Stage 30 closes early, the same day, as a bugfix stage** - the two CI jobs' reds first; the applies and the features are stage 31's.
- **`pass-head-1260` is in orch (`52a361a2`, 17:55) with its review (`94d5eee1`):** features-slow's `5886e6d5` (`a188ff9c`: the review's A2 as asked - the gates `Pushing` and `Committing` and the seeker's door, t4814 of three scenes; `abd2ab23`: the cure of found-defects 1260 - `PASS_SPAN`: a running pass ends by its time too and is not followed by the sleep, SLOW across passes, t4815 and t4816; the bench 12 → 59 passes a second at 19 ms; rows 1260 fixed and 1262-1264 open), merge-ok, no finding (`docs/reviews/pass-head-1260.md`, `356d6b7c`: A1-A6 in words; its A5 - the three open rows - is the orchestrator's verdict, the next bullet).
- **`windows-test-followup` is in orch (`b0a95913`, 17:59) with its review (`32588b41`):** fx-graph's `31d64d43` (`356c03a1`: the second half of found-defects 859 - `bound()` narrowed to `pow(10, x)`, the class line `(2, 2, 700)` under Windows and `(2, 2, 2)` on Linux, computed by hand in the review; the review's A1, A2, A4-A8 of `windows-test-real-runner`; `725082b8`: the cure of found-defects 1212 - `_why` knows three dead letters of `/proc`, the stand-in of t3239 kills its supervisor in `finally`). **The orchestrator's wine stand on the commit before its merge (16:54-17:22, 18 tests): 18 green - t4181 PASS at 0.099 s, the ten kt-gpu tests of the CI's Windows column (by the no-adapter door: the container has no Vulkan), t4656, t4657, t4658; two leaky** (t4658's and t2337's stand-ins). Merge-ok on the stand's word (`docs/reviews/windows-test-followup.md`, `aac9e6e4`: B1-B3 words). The conflict in the rows - 857 and 858-860 adjacent, each rewritten by its own branch - resolved by the reviewer's file and checked by a script: five lines differ from orch's file, the branch's rows 858, 859, 860, 1191 and 1212. On the merged tree `32588b41`: `cargo check --workspace --all-targets` rc 0, seven guards rc 0, validate 76 of 76. **Both red jobs of the CI now have their known causes cured in orch; what the real runner says is read at the owner's push that closes the stage.**
- **The orchestrator's verdict on the three open rows (the review's A5):** 1263 (a pass in flight at a pause raises the pressure again; t4534) is cured BEFORE the finish run - it reddened one of two whole-crate runs on the author's tree, and the stage exists for a green CI: ordered to features-slow at 17:59, the branch `pause-race-1263` from `5886e6d5` (one atomic read at a burst; t4534 names the row; 2000 direct runs; kt-engine whole twice under the CI's load; the review's A1-A4 and A6 in a second commit of words). 1262 (a press waits up to 300 ms in the start's window; its cure is a design's - the ring committed in two halves) and 1264 (a rare gap after a seek, by reading; the consumer's compare of generations) wait for the owner's word.
- **The disk before the finish run (17:38-17:55): 102 → 141 GB free on the data disk.** features-slow's target gave 33 GB by `scripts/target-prune.py` (4695 stale artifacts; 749 units of the current tree kept; under the heavy lock, in its documents turn, which builds nothing), fx-graph's `debug/incremental` 11 GB (its chat idle since 03:41). `win-container` (53 GB), the logs and `dist-out` untouched. The void docs worktree `features-slow-docs-9c4f2b1` and its branch `point-tracker-r4` (no commit of its own; its two drafts saved as a patch in the orchestrator's notes) are removed.
- **fx-graph's chat does not resume** (`guard.runtimeInitializationFailed`: the window bound to it does not answer the app's request of its runtime preferences; `OpenSession` does not cure it, a new chat cannot be created from a session, a fork of it fails). The order of the design's revision of `video-device-recovery` (`/tmp/kt-handover/order-fx-graph-vdr-design.md`; rows from 1216) stands in its file until the owner opens that chat. mosh-sharp's two proposes - `f-res-009-propose` `be49091f` (F-RES-009; rows 1300-1305) and `point-tracker-r4-mosh` `43a47417` - are at the reviewer's; documents, their merge follows his word and is not needed for the close.
- **The cure of 1263 is in orch (`1fc63400`, 19:18) - read by the orchestrator, not by the reviewer:** features-slow's `pause-race-1263` (`d5b6454d`: one read of the play at a burst - behind the burst's stand the pass reads `transport.is_playing()` once more and its checks run only while the play runs - and every raise reads the play once more behind itself and takes a sign back that landed behind a pause's release, the three raises through one closure `press`; t4534 makes certain of the race instead of meeting it; `7e611cc5`: row 1263 fixed, rows 857, 1260 and 1264 - the review's A1, A2, A4). The author's numbers: red on the loop before - 199 of 200 on 32 CPUs with 100 copies, 200 of 200 on two CPUs with 8; green after - 2000 of 2000 and 2000 of 2000; kt-engine whole twice as the CI's job runs it (four threads on four CPUs, `KT_REQUIRE_GPU=1`) 732 of 732 both; check rc 0, clippy 0 in the touched files, eight guards rc 0. **Why the orchestrator's reading:** the reviewer's chat was held - I interrupted its turn while a message of mine stood queued for the end of it, and from then every send to it is refused (`heldQueueDispositionRequired`; the cure, by a rule of the app, is the owner's click in that chat). The diff was read before the commit landed (twenty-five lines of the engine); on the merged tree: `cargo check -p kt-engine --all-targets` rc 0, seven guards rc 0, validate 77 of 77, kt-engine whole as the CI runs it - its numbers in the stage's paragraph. **The reviewer reads the branch after the stage; a finding of his is a commit of stage 31.** The conflict in the rows (857 next to 858-860, 1264 next to 1300-1305) resolved by rows with a script: four lines differ from orch's file - the branch's rows 857, 1260, 1263, 1264. Rows 1262 and 1264 stay open for the owner's word.
- **mosh-sharp's two proposes are in orch (`02ad786d`, `bf581c41`, 18:44) with their reviews (`7554b279`):** `why-it-does-not-open` `be49091f` (F-RES-009; rows 1300-1305 open; tests t3690-t3699, t4902, t4903) and `point-tracker` revision 4 `43a47417` (tests t3520-t3531, t4904-t4906), merge-ok as PROPOSES (`docs/reviews/why-it-does-not-open.md`, `docs/reviews/point-tracker-r4.md`, `78264faf`: no finding; A1-A4 and A1-A5 are the applies' - the first waits for the owner's answer and the design's A1-A4, the second for wand-follow s5 and its archive). **One question to the owner, shown at 18:46:** after a change of the system's FFmpeg a new decoder is visible only after a new launch of the program - to accept (said in What's new and in his check; recommended) or to order a reload of the libraries in a live process (a change of its own). 55 changes are active. Two more proposes of hers - `color-wheels` (`36970f4f`) and `color-curves` - wait for the reviewer.
- **The finish run of stage 30 (orch `5628c2b2`, 19:36–21:30):** the workshop tests 2863 of 2863 (627 s); live 150 scenarios green (1545 s; the merge message says 152, the count of `scripts/live/`'s files: corrected here for the record) - `render_cache` on its second try alone, **found-defects 1349** (the scenario's, by reading: it waits for any change of the status line behind a hover and met the Smoothing checkbox's hint; with the row the journal's check is green and the scenario alone on the final tree is 1 of 1 on its first try); the FFmpeg 9 job 1031 of 1031 (299 s); the Windows job under wine 2847 of 2847 (332 s; six leaky) - the ten kt-gpu tests and t4181 green for the first time in that job. `finish-status` says `live red` by the second-try journal alone, read before the row stood (orch `876e3f41`). The disk before it: 84 → 135 GB at 20:06 (features-slow's idle debug tree, 50 GB, by the rule of the floor). No builds ran in the chats while it ran. **Stage 30 closes on it as a bugfix stage** (`docs/orchestrator.md` › In ZCode, "Stage 30, where it stands"); the applies and the features are stage 31's: `video-device-recovery` (after its design's revision by fx-graph - whose chat does not resume until the owner opens it), `windows-check-refuse-warnings`, `dot-memo-popups` phase 2, `why-it-does-not-open` (after the owner's answer), `point-tracker` (after wand-follow s5), `autosave-rest`, the colour proposes; and the reviewer's reading, when his chat is opened: `pause-race-1263` after the fact, the C33 design (`wand-follow-c33` `47aa1676`), `color-wheels` (`f-clr-001-propose` `a50c97e7`), `color-curves` (`f-clr-002-propose` `9138eb71`), the stage's documents.

- **2026-12-22, 21:38–22:19 - stage 30 in master and the chats back.** master `5a79c188` = orch `c678da1c` (21:38); the release `kt26.12.22-5a79c188` (the tarball 21:42, the zip 21:47); orch `d32fb9fa` carries both in the stage's paragraph. **The owner pushed at about 22:11** (the run 51145633501, read from here by the public API - jobs, steps, artifact names; a job's log is his to drop into `fails/`). His answers of about 22:15 (kkt-26.12.22 M4-M7): the two clicks - fx-graph's chat took the order of the design's revision of `video-device-recovery` at about 22:15 (rows from 1216), the reviewer's chat took its queue at about 22:16 (the cure of 1263 after the fact, the stage's documents, `wdo-design-a1a3a4` `4117197f`, the C33 design `wand-follow-c33` `47aa1676`, `color-wheels` `a50c97e7` and `color-curves` `9138eb71`, then s5); «принять» - a decoder that appears after a change of the system's FFmpeg is visible after a new launch of the program: said in What's new and in his check by the apply's first commit (tasks 8.1, 8.2), the row stays open on the reload; «лечить» - rows 1262 and 1264 are ordered at about 22:17 as two branches after features-slow's s5 work (`start-window-1262`, `flush-generation-1264`). mosh-sharp's `wdo-design-a1a3a4` (the design by the review's A1, A3, A4 - the walk's table grew from 26 to 44 rows; row 1307 new: a media whose file vanished after the project opened is watched by nobody) waits for the reviewer; her rows are 1300-1307 (1349 is the orchestrator's).

- **The review of the stage's documents (`docs/reviews/stage-30.md`, `5c20da4b`, merged as orch `8c90333a`): merge-ok, A1-A8 in words - taken here and in the stage's paragraph (orch `6798e541`):** A1 the merge went with the `live` line red in `finish-status`, an exception by the stage-29 precedent, said to the owner before his push; A4 150 live scenarios, not 152 (the merge message in master keeps the wrong number); A5 the merge message lists 860 among the fixed and the open: it is "built, not understood" - its WER evidence comes with the `windows-test` job; A6 for the next message: a `cfg!(windows)` line is computed by hand and green on the wine stand, the real runner's word is the CI's; A7 the time of `52a361a2` is 17:55. **Ordered for stage 31 by A2, A3, A8:** `finish.sh` runs `second-tries.py` again and rewrites the `live` line when a row stands; the step of `render_cache` waits for the expected words (found-defects 1349); three lines in What's new for the cures of 857, 1260 and 1263. **The CI run of master `5a79c188` (51145633501), read from here at 22:31:** `flatpak`, `windows-build`, `ffmpeg9` green; `test` and `windows-test` in their tests; **`windows-picture` red at its FFmpeg step, exit code 2** - by reading, the copied step's last line lists `…/ffmpeg-win/9.0.2/bin`, a folder `7z e` does not make (it extracts flat; `windows-test`'s step lists `9.0.2` and is green): found-defects 1350, a one-line cure of the workflow, ordered at once.

- **2026-12-22, 23:03-23:26 - the CI of master `5a79c188` completed (run 51145633501, 19:11-19:56Z); the owner: «там тесты опять поддохшие» with the job's log (kkt-26.12.22 M8).** Green: `test` (the Linux job, 44 min — the hang of t4501 is cured on the runner too), `ffmpeg9`, `flatpak`, `windows-build`. Red: `windows-picture` at its FFmpeg step (row 1350, our one line; the cure `a5bb54ff` waits for the reviewer) and `windows-test` — 2847 tests, 2844 passed, 20 skipped; the ten kt-gpu tests and t4181 are green on the real runner now. Three red: `t4455` — the crash of row 860 again, `0xc0000005` at 1.008 s, the same stderr line, and WER kept nothing though the step set what it meant to; `t1980` — row 1351 (the real runner's UCRT costs what the wine stand costs: tremolo 2.60, auto_pan 2.54, chorus 11.50 and 16.55 against Linux's bounds); `t4813` — row 1352 (the stand ran past the scene's end on the slower runner; the author saw it in t4814's stand at 4 of 400). Ordered at 23:26: rows 1351 and 1352 to features-slow ahead of 1262/1264 and D10 (its two queued orders point at their files; the first now begins with these two cures); row 860 to fx-graph after its design revision (`order-fx-graph-860-catcher.md`: an in-process catcher behind an env var, the no-device path read for what outlives the harness, the stand under wine under load). Both jobs turn green only with the owner's next push of master. Lesson: a red under wine by the platform's libm is Windows' too (1192 read it as the stand's own).
- **2026-12-22, 23:15-23:41 - the design of `video-device-recovery` revised; the two small fixes merged by the orchestrator's reading; the reviewer's chat held again.** fx-graph's revision `71c0b4a1` (= orch `be1eebf7` + 1; seven documents; A1-A13 and C1-C3 taken; validate 79/79, eight guards rc 0, 279 cites checked by a script; nothing built; tests t4673-t4675 reserved, next t4676; the apply's rows from 1216) waits for the reviewer: his chat completed its turn at 22:50:29 with my message of 22:43 queued, the queue was not promoted, and every send is refused with `heldQueueDispositionRequired` (23:32, 23:34; `OpenSession` did not cure it) - the owner's hand in that chat is the only way; the message for the revision goes first after it. The two small fixes were read by the orchestrator and merged on the stage-30 precedent: `1cc47d2e` (`windows-picture-ls-1350` `a5bb54ff`: the job's FFmpeg step lists `9.0.2` itself; found-defects 1350 fixed - the first green job only with the owner's next push) and `fe1576d7` (`render-cache-wait-1349` `051ef380`: the step waits for the switch's own words; found-defects 1349 fixed), both conflicts in found-defects resolved by rows (1349 replaced; 1350 between 1349 and the orchestrator's 1351-1352); guards rc 0, validate 79/79; `render_cache` alone on orch `fe1576d7` 1 of 1 green (23:36-23:38, 100 s; no second try). The orchestrator's one line on the merged step: its message is an assertion (the ok line read "did not name" under "ok"); the run repeated on that tree, 1 of 1 green. The reviewer's after-the-fact reading of both is owed. fx-graph took the row 860 order at 23:31 (`fault-record-860` from `37bf418b`: a catcher in the process behind an env var the job sets, the no-device path read, the stand under wine by request). features-slow's two queued orders (22:17, 22:40) point at their files, which now begin with the CI cures (1352, 1351) ahead of 1262/1264 and D10. Lessons: a message queued to a chat that was ever held is not promoted at the turn's end - send to the reviewer only when `ReadSession` says `idle`, never queue to it; the jobs of a run are read from the API or the log's Summary and FAIL blocks, not from the run's page.
- **2026-12-22, 23:58 - 2026-12-23, 00:01 - `wand-follow-s5` delivered and read by the orchestrator; it waits for the reviewer.** features-slow: `wand-follow-s5` = `bd3a151a` = orch `c678da1c` + 9 commits (it holds orch `00276697`; a trial merge into it is clean, tree `17f2c272`): the counters `WandFile`/`WandReel`/`WandBuild` with their time (`kt_time::work::timed`, t4810; the pass counts in `lay`, t4812), `showcase --wands` (t4811), kt-app's memo per wand (found-defects 1259) and the thumbs' answer kept by the project's identity (1258), the field probe of the row's percentage, the live scenario `idle_wands` (six runs: the first red by the showcase's key on the intro; two green OVER A BLACK PREVIEW - the scenario did not hold the picture; the cause by reading is found-defects 1266: a key off the frame grid gave the pass and the plan two ticks for one span; the cure `video::inner_tick` + `refs_of`, t4825 red before and green after; the last run green WITH the picture), D9.4's numbers on the heavy showcase (15.6-19.4 ms an instance's frame under llvmpipe, 0.7-1.1 ms a file's frame, one renderer build a run), rows 1266 fixed, 1267-1268 open. The author's numbers: kt-time 38/38, kt-cli 124 + 1 skipped, kt-app 967/967, kt-engine as the CI's test job 734/734. **The orchestrator's reading of the Rust (284 lines in ten files), 2026-12-22 23:59 - 2026-12-23 00:01:** one finding - W1: the Diagnostics line "Work per second" names its eighteen kinds by the catalogues' words and the three new ones by raw identifiers (`app.rs`, `draw_load_section`: `w.name()`), which a person reads beside translated words; ordered with 1267 (three keys in the five catalogues). Nothing else found: the pass's tick and the plan's `clip_inner_tick` agree in form (a continuous moment, floored to the reel's own grid when it has one); the counters cost an atomic add a block; the memo keeps at most eight wands' shapes. **Not merged:** the reviewer's chat is still held (three sends refused, the last at 23:41); s5 is not blocking - D10 branches from `wand-follow-s5` while it is unmerged. Ordered at 23:59 (`order-features-slow-1267.md`, after the CI cures and before 1262/1264; its first writing said 00:03-00:10 - times by count, ahead of their commit `71a54850`; corrected here): found-defects 1267's cure on the feature's branch (a test red first: a reel of 24 fps in a project of 30 fps), the number 1269 (the pass counts 56-57 instance frames where the author counts 65 - to be explained by a number; D9.4's cost a frame stands on it), and W1. features-slow's order of turns: the CI cures (1352, 1351) - 1267/1269/W1 - 1262/1264 - D10.
- **2026-12-22, 23:07 - 2026-12-23, 00:25 - `why-it-does-not-open` (F-RES-009) apply, stage A delivered; stage B ordered.** mosh-sharp: `why-it-does-not-open-apply` = orch `d85f57d3` + commits, tip `2d8e64c5`; a trial merge into orch is clean (tree `7d0a564b`). Built: 0.7, 1.1 (the fixtures `sine48k_gap.mkv`, `testsrc_vfr.mkv`), 1.2 (the FFmpeg 9 container), 2.1-2.6 (kt-ffmpeg: the cause is a type - `FfError::{NoFile, NoDecoder, Unreadable}`; the decoders' table of 21 codecs; the FIFO behind a gap), 3.1-3.3 and half of 3.4 (kt-media: the copies' trait; kt-engine's `Card::NotOpened`), 6.1, 6.2. Every test red with its final text against the old product's lines, then green: t3690, t3691, t3693, t3694, t3696; t3692 red by compilation alone (nothing to name on the old tree); t3695 a guard, green on both. Whole crates under the lock: kt-ffmpeg + kt-media 183/183; `cargo check --workspace --all-targets` clean; in the FFmpeg 9.0.2 container t3690-t3695 6/6. Not run: kt-engine whole (another chat's whole-crate run held the lock), kt-app's and kt-cli's tests (stage B), live, Windows. The apply's decisions that differ from the design (for the reviewer at the end, with report C): EISDIR is a sixth code of `NoFile`; 21 codecs, not twenty; D9 - the silence goes into the FIFO as zeros to the end of the read and the anchor does not move, a gap longer than the read keeps its frame in `pending`, a `drained` flag (the first try brought the sound after a gap 4032 samples early - caught by t3694); `asetpts`'s `T`; the plate's tag in its own measure; kt-media's own `StreamKind`; the tests in `lib.rs`; two carrier lines in kt-app until stage B; the stand-in's decoders' list by a parameter; `Probe::default()`. Rows: 1308 open (a reload of the FFmpeg libraries in a living process - a separate change, not ordered), 1309 open (a MONO file 3 dB quieter than the same signal in stereo: swresample raises mono at its centre level 0.7071 - the loudness is the owner's to decide; asked of mosh-sharp for report B: old or new, what a person hears, the one parameter and what it touches), 1310 ordered (an `AVCodecContext` leaks on a failed `avcodec_open2` - old). Stage B ordered at 00:25 (sections 4, 5, the rest of 6, 9.4, 9.5, the other half of 3.4). The disk at 00:25: 145 GB free - the orchestrator deleted his own idle `target/debug` (39 GB) while three chats build.
- **2026-12-23, 00:59 - 01:02 - the CI cures of found-defects 1352 and 1351 delivered and merged by the orchestrator's reading: `5e64c1e8`.** features-slow: `ci-runner-1351-1352` = orch `00276697` + `1476df04` (1352: t4813 judges no frame past the scene's end - the check of each mark runs to the next, the last to `from + (end - target)`; the device stays listening, as the scene's consumer keeps up with the render thread; the author's stand under load, the test on two CPUs and the whole crate in the neighbouring threads: red 3 of 400 in the load's first minute before, 2000 and again 2000 green after; on one CPU the stand says nothing, as the row says) + `dbd2ddd2` (1351: t1980 has bounds of its own on Windows - `BOUNDS_WINDOWS`, the stand's measurement of 2026-12-17 times one and a half, rounded up to the half: tremolo and auto_pan 4.5, chorus 18 and 26.5, compressor 9 and 8.5; judged on the runner and under wine alike; every other kind keeps its common bound; one `cfg!(windows)` line, `audio_fx_cost.rs:131`, evaluated by hand in the report). Tests only, two rows fixed. The author's numbers: kt-engine whole as the CI's test job 732 passed, 3 skipped, on the tree with both cures, and three more whole runs as the stands' load; guards rc 0, validate 79/79. The orchestrator's wine stand on `dbd2ddd2` before the merge (`ci1351-1352-dbd2ddd2.log`): both binaries whole, 9 of 9 green in 2.7 s - t4813, t4814, t4501, t1980 among them. Not merged by the reviewer: his chat is held (the click of the owner's is waited for); his after-the-fact reading is owed. Not verified: the runner itself - with the owner's next push of master. Found by the author, not fixed: the doc of `under_wine()` (`kt-time/src/lib.rs:35`) says a measurement under wine is the stand's and not a platform's - for the cost of libm that is now known false (ordered with 1267). The lesson of its commits: a row written `|  1351 |` (two spaces) is not found by its number - it rebuilt both commits before the report. features-slow's next turns by the orchestrator's word, 01:01: 1267, the number 1269 and the three words (W1), then 1262/1264, then D10.
- **2026-12-23, 01:35 - 01:53 - the reviewer is back (the owner's click in his chat promoted the message of 22:43 at 01:35:06): the two small fixes read after the fact.** `05baa223` on `claude/spec-review-r62`, merged as orch `92015c7a` (`docs/reviews/fixes-1350-1349.md`): `a5bb54ff` merge-ok - the copy's five command lines equal the original's, checked by a script; A1 the class is named and its cure is not built (the guard reads the pin and the folder alone; the next edit of the original will part silently); A2 a comment that says more than the guard holds; A3 a line number of master and of the branch; not verified - the job's seven steps after FFmpeg never ran on the runner. `051ef380` merge-ok - A1 three more members of the same figure among the live scenarios; A2 a green alone proves less than was said; A3 the words waited for. Registered by the orchestrator: found-defects 1353 (the guard and t4645's 34th case - stage 31's first commits) and 1354 (three live steps - stage 31); row 1349's run by the orchestrator is said for what it shows, its "not verified" is the first try under a finish run's load. The reviewer's next: s5 `wand-follow-s5` (`bd3a151a`); then, one at a time and only when his chat is idle: the design revision of `video-device-recovery` (`71c0b4a1`), the CI cures (read after the fact), the catcher and the cure of 1216 when they come, the apply after its report C.
- **2026-12-23, 01:55–19:22 — the cure of 1216 proven under wine; catcher and cure merged by the orchestrator's reading; the finish run stopped by a red the guards would have shown; the reviewer: merge-ok before the master merge.** fx-graph's `com-apartment-860` = `e915c83b` = the catcher `bbb6d7c4` + 1: the stand `com860-cure` (01:55–02:03) — the COM trace 5 of 5 (the first audio thread: our `CoInitializeEx(0, 0)`, then cpal's STA request → RPC_E_CHANGED_MODE, no `CoUninitialize`, no «Mismatched»; the second thread: our join, where before there was none), kt-time t4676/t4677/t4679 3 of 3, t4455 alone without wine's audio driver 40 of 40 green, no record. The application restarted at about 02:00 and cut four chats' turns; the owner's «продолжай» at 18:15. orch `c57a5a83` (18:20) = the merge of `e915c83b`, read by the orchestrator (guards rc 0, validate 79/79). **The finish run launched at 18:27 on it and was stopped at 19:00:** fx-graph at 18:57 — t4117 red, `fault-watchdog` is in no table; by the orchestrator's runs in orch's tree kt-cli whole on `c57a5a83` had t4117 (two assertions) and t3686 red; three lines of the tables — orch `222f3707`, **found-defects 1355** — kt-cli whole 123 passed, 1 skipped (19:10). **The reviewer (19:08, `9f4d8668`, `docs/reviews/fault-record-860.md`): merge-ok `e915c83b`** — the catcher and the cure read before the merge into master; its A1 (APTTYPE 3 is the thread's own first STA, `MainSta` — the record's words are wrong), A2 (the MTA's qualifier is read and dropped; `implicit` is the second thread's signature of 1216), A5 (the thread's name as the first statement of `start_with`'s closure; in `Actor::new` it would name the creator) and A6 (a developer's phrase in the person's channel, `audio_out.rs:413-415`) are ordered of fx-graph before the push as three small commits; A3 (the head is written last), A4 (4.5 KB of the handler's stack) and A7 (a comment's half) — rows, stage 31; the anchor thread — a reserve by the reviewer's word, not of this push; the documentation promises neither that an MTA outlives its last initialized thread nor the contrary. The finish run restarts on their merge.
- **2026-12-23, 19:16–19:32 — the reviewer's other three verdicts: s5, the design of `video-device-recovery` and the CI cures read after the fact — merge-ok each; orch `11fdbf06`.** `8ea7bafb` (`docs/reviews/wand-follow-s5.md`): **s5 `4b200441` merge-ok** — the counters are held by the meter's own mechanism (`Meter.over`, `wait_quiet` compare every key of `work`); the cure of 1266 is one rule for the pass and the plan (`inner_tick` = `clip_inner_tick`'s rule), the routes equal on every branch read; W1 taken. Advisories for the feature's branch (features-slow, with builds, after this push): A1 two sentences false after W1 (`design.md:719`, kt-app's `CLAUDE.md:17`; «while C33 waits» is not the owner's — C33 is of where the state is shown; `design.md:728` «in»); A2 eleven messages of `idle_wands.py` are failure phrases printed under «ok» (the class of row 1349's cure) — as the template, the scenario re-run; A3 the block on which the pass failed is not counted (`wand_follow.rs:1056-1084`, count before the `return`); A4 the memo on the ninth wand (`maskctl.rs:508-510`); A5 `kt-time/src/lib.rs:36` «3–17 %»; A6 the usage of `--track-wand` and `--wands` — alternatives; rows 1257–1259 count six cells (row 1261). s5's tip is now `31a12143` (= `4b200441` + t4826, green on the old code, and row 1267 «not a defect — refuted by the scene»; committed without a build, as ordered; read by the orchestrator, its first run after the finish run); **s5 is not of this push** — it merges after it. `486c3cc0` (`docs/reviews/video-device-recovery.md`): the design's revision `71c0b4a1` merge-ok, A1–A13 taken; A14 (`specs/video-plan/spec.md:30-33`, the kept scenario split) and A15 (`tasks.md:6`, the rows: the next free row at the apply — 1219 now, 1216–1218 taken) go into the apply's first commit, by my word after the push. `3aa980ba` (`docs/reviews/ci-runner-1351-1352.md`): `dbd2ddd2` merge-ok after the fact; A1–A4 are words (`program_player.rs:405` reads as a flake; the margin's claim is the stand's; «3–17 %»; `under_wine()`'s doc) — features-slow's next commits. Row 1192 points at 1351.
- **2026-12-23, 19:29–20:00 — the catcher's words and the anchor in orch for this push; the stands under wine; the finish run.** fx-graph's `com-anchor-860` = orch `dbfbebe2` + five commits (`f997e1a7` A1 and A2 — the record names APTTYPE 3 as the main single-threaded apartment and keeps the MTA's qualifier; `9d3ca257` A7; `3346ccdf` A5 — `rest::Actor::name_here`, the audio-output thread names itself as its first statement, t4680; `9de71efd` A6 — the person is told nothing of the apartment; `e655322c` THE ANCHOR — the first `apartment::join()` starts the thread `com-anchor`, an actor that joins the MTA before the first thread of ours does and parks for the process's life, the first join waits for its answer at most 2 s, `anchor()`, the trace's `c`, t4681; rows 1216 (fixed by reading, the anchor added), 860, 1217 (A3) and 1218 (A4) opened), merged as `f60d9211`. **The anchor is in this push by the orchestrator's decision** — the reviewer's word was «a reserve»; the enumerator is a static of the process and its apartment must live as long. Then three lines of the orchestrator: `da44a52c` (t4681 waited by its own clock — t1671 red on Linux; `test_deadline()`), `aed30393` merged as `0e92c38f` (W1: t4681 judged the two seconds of `ANCHOR_WAIT`; it now asks `anchor()` to the test's deadline), `fbd7277a` (`aed30393` did not compile for the Windows target — E0308 at `apartment.rs:306`; found by the stand, the module is Windows alone). **Numbers on `fbd7277a`:** Linux — `cargo check -p kt-app --all-targets` rc 0, kt-time + kt-cli whole 161 passed, 1 skipped, eight guards rc 0, validate 79/79. **The wine stands** (`stand-860-anchor.sh`: the COM trace five times, kt-time t4676/t4677/t4679/t4680/t4681, t4455 alone): on `da44a52c` (19:47–19:50) 5 of 5 and t4455 40 of 40 green, no record; on `fbd7277a` (19:57–19:58) 5 of 5 and 20 of 20. **The trace, 10 runs of 10:** the anchor's `CoInitializeEx(0, 0)` creates the process's MTA («creating new apartment, model 0»); the first audio thread enters it in the same millisecond («entering the multithreaded apartment», its count 1 → 2); cpal's request of a single-threaded apartment on that thread meets the change-of-model warning and its `CoCreateInstance` of the enumerator runs in the MTA; the second audio thread enters the same apartment with its count back at 1 — the anchor's; no `CoUninitialize` of ours, no «Mismatched». t4681 is «leaky» by design — the anchor stands at the exit. Not verified: the runner; a Windows machine with a working device. The reviewer reads the five commits before the merge into master (`order-review-anchor-860.md`). **The finish run starts on orch `fbd7277a` right after this commit** (`finish-s30a-run2.log`).
- **2026-12-23, 19:59–20:29 — the reviewer's word on the anchor: F1, taken by the orchestrator; the finish run #2 stopped and started again.** `11c0c2a9` + `f17e2fb8` (`docs/reviews/com-anchor-860.md`): NOT merge-ok on the tree for ONE place — the anchor's commit `e655322c` had silently brought back A6's hunk (`ctl.report("COM apartment: CoInitializeEx answered …")`, `audio_out.rs:415`) and the sentence that says it is reported: A6 of `9de71efd` was incomplete at birth (row 1216 and kt-app's `CLAUDE.md:9` still said «goes through `OutputCtl::report`») and the anchor's commit aligned the code with the documents; merge-ok after the hunk. The five questions answered: the first join's wait is a fraction of a millisecond on a healthy machine and at most 2 s under a load, and a thread that waited in vain joins alone — the cure as before the anchor; a parked actor is outside `rest::busy()` (`rest.rs:219`), so the anchor troubles neither the dump nor `wait_quiet`; no «thread after close» guard is broken (t3636 reads the nice of all; `left_behind()` writes only what `shutdown::join` was given); the implicit MTA is the documentation's for Windows (t4681 asserts it there); A4 stays row 1218. W1 read after the fact — it holds. B1 (an anchor that never answered makes every later `join()` wait its 2 s — keep the `JoinHandle`, `is_finished()` → `anchor_answered(None)`), B2 and B3 (words) — stage 31, with (B) of the 19:22 report: row 1219. **The cure `ba4a731e`** (the orchestrator): the hunk out, `apartment_joined()` takes no `ctl`; row 1216 and `CLAUDE.md:9` say «the person is told nothing — the HRESULT rides the trace»; A7's exactness kept in a third form — t4679's second scene says that its sentence holds by construction with the anchor standing and what the scene alone proves. The reviewer's file merged as `cad7f100`; its reading of the hunk asked at 20:26. Numbers on `cad7f100`: Linux — `cargo check -p kt-app --all-targets` rc 0, kt-time + kt-cli whole 161 passed, 1 skipped; the wine stand `com860-anchor-f1` (20:25–20:28): kt-time's five tests 5 of 5 (t4679 and t4681 «leaky» — the anchor stands at exit), t4455 20 of 20, no record, the trace as in the two stands before. **The finish run #2 (started 20:01 on `e1939859`) was stopped at 20:20 by the verdict and starts again on `cad7f100` right after this commit** (`finish-s30a-run3.log`).
- **2026-12-23, 20:29–22:07 — the finish run #3 read (orch `1b81d8ab`, 20:29–22:02, 1 h 33 min): the workspace ok (2864 of 2864), `live` red by a second try alone (`edit_drag` — found-defects 1356), `ffmpeg9` red by one test that is not of this push (`kt-media` t3826 — found-defects 1357; **the job run again alone on the same tree at 22:02–22:07: 1031 of 1031 passed, t865 included**), `windows` ok (**2852 of 2852 under wine — t4455, t1980, t4813 and the anchor's five tests green in the job's whole load**), `rebuild` not-run (optional).** Run #2 (20:01–20:20) was stopped by the reviewer's F1 and cured by `ba4a731e`; the reviewer: merge-ok (`4a506cd5`, merged as `7ac351e3`). The owner's decision asked before the merge into master, by the rule «no stage red»: (а) merge with the two lines said, as in stages 29 and 30, and he pushes; (б) the whole run again (about 2 h 15). Disk: 124 GB free at the end.
- **2026-12-23, 22:23 — the bugfix push after stage 30 in master: master `db4d3885` = orch `c83f794a`** (72 commits; the tree of master is the tree of orch), merged by the orchestrator in the main checkout at the owner's word «сливать» (22:22) after the question of 22:12 with the two red lines of finish-status said — `live` (1356) and `ffmpeg9` (1357, the job rerun alone 1031 of 1031). What it carries: the cures of 1350, 1351 and 1352; the catcher (860) and the cure of 1216 with the anchor, the reviewer's words taken and F1 taken; the three lines of the guards (1355); the reviewer's six files of verdicts. **The proof of the cure of t4455 is the owner's push and its CI** — at the push: read the WHOLE log of the `windows-picture` job (its seven steps after FFmpeg never ran on the runner) and t4455's line; if t4455 is red again, the catcher's record names the place. The main checkout shows `r72-run.log` deleted in its working tree — not the orchestrator's, not of the merge. The executors' words on builds given at 22:20 (s5 and its advisories; (B) and B1 with row 1219; stage B's verification and 7.1–7.2).
- **2026-12-23, 22:41–23:43 — the owner's push of master `db4d3885` (run 51421728551) is read as far as the public API allows: four jobs green, two red — found-defects 1358 and 1359.** Green: `test`, `flatpak`, `windows-build`, `ffmpeg9` (kt-media's t3826 did not flake there). Red: **`windows-picture`** at «The loader the tests will load, by its bare name» — the job's annotation says it in one line: the tests would load `C:\Windows\SYSTEM32\vulkan-1.dll`, not the job's pinned one: the runner's image ships a Vulkan loader, and the search order takes the system folders before PATH (**1358**; the job is `continue-on-error`, its cure to be designed); **`windows-test`** at its Tests step (exit code 100 — tests failed; which tests is in the log and the artifact `nextest-windows-log`, the owner's hands — asked at 23:05, **1359**; no WER file was written, as before). Into orch since the push: fx-graph's (B)+B1 (`794047e6`, merge-ok) and its W1/W3 (`326ce55d`, merge-ok); **s5** (`06d4c770`, merge-ok `a9ecf224`) and its row 1270 by the reviewer's (а) (`311c81ca`, read by the orchestrator — the reviewer reads it with the next batch). The anonymous API limit ran out at 23:16 (reset 23:41): the jobs' annotations (`check-runs/<job id>/annotations`) are public too and name a `::error::` line without the log.
- **2026-12-24, 00:15–00:23 — the owner's two job logs read (run 51421728551): `windows-test` red by two tests, `windows-picture`'s cause confirmed — found-defects 1359 (read) and 1360–1363.** `windows-test`: 2852 run, 2850 passed, 2 failed — `kt-time t4677` (**1360**: the test demands of an export of kernel32 what only wine has — an entry in the table of functions; the record itself is right) and `kt-media t1460` (**1361**: no compaction ran — twelve writes of one length fell into one tick of the clock and kept their identity; the limit of `ensure_media` is **1362**, for the owner's word). **`t4455` passed on the real runner** (the previous run: `ABORT`): the cure of 1216 with the anchor holds; `t1980` and `t4813` passed; the anchor's tests `t4679`, `t4681` and `t4680`'s body passed there. The catcher's record was not needed — nothing died natively. `windows-picture`: the image is `windows-2025-vs2026` 20261213.340.1 (Windows Server 2025, 10.0.26100); the job's own `vk/vulkaninfo.exe` says «Vulkan Instance Version: 1.4.335»; the guard: «LoadLibraryExW(vulkan-1.dll, 0, 0) loaded: `C:\Windows\SYSTEM32\vulkan-1.dll`» (**1358**, ordered to fx-graph at 23:47 — the cure by reading; the proof is the owner's next push). Found on the way (**1363**): the stage «Windows tests under wine» runs without `KT_FAULT_RECORD=1`, which the job sets — the stage reproduces the job's tests, not their environment. The owner's word of 00:15 on row 1309 (mono files 3 dB quieter): **В.2** — a separate small change after stage 31. Ordered: fx-graph — 1360 first (its own test), then 1358; features-slow — 1361, then 1262/1264 and D10; mosh-sharp — 1309 by В.2 after stage B's verification. The first wine run with the catcher on (23:52–00:13) died in its build without a word (`nextest`: «command … exited», no line of an error, no kill in the journals): to run again.
- **2026-12-24, 00:49–00:52 — the wine run with the catcher on (`catcher-on2`, orch `73fe9ade`): 2857 of 2858, and its one red is the orchestrator's own merge — found-defects 1364.** All the Windows tests under wine with `KT_FAULT_RECORD=1` — the job's environment, which no finish run had: 2857 passed (18 leaky: with the catcher on, its own `fault-watchdog` thread parks for the process's life and ten more tests wear the mark; 8 before), 1 failed. The red: `kt-app i18n_tests::t933` — «Cyrillic outside the declared test data: `scripts/live/idle_wands.py:14`»: two Cyrillic letters in comments of features-slow's `d33823cb`, which the orchestrator merged at 23:28 (`311c81ca`) by reading — the second time after row 1355 that a merge by reading skipped the tests that read the sources; the next push's `test` job would have been red. Cured on orch (the letters → `(a)`); the proof — t933 green on orch. The first attempt (23:52–00:13) died in its build without a word; the second took the build apart (`cargo test --no-run`, rc 0 in ten minutes). The owner's words of the night: 1309 → **В.2**, 1362 → **В.2** («b.2», 00:47) — the change `media-identity-fresh` ordered to features-slow.
- **2026-12-24, 00:49–00:59 — the orchestrator's two cures on orch (1363, 1364); the owner's word on 1362; the reviewer's batch.** orch `6301386c`: the two Cyrillic letters of `scripts/live/idle_wands.py` → `(a)` (row 1364 — the orchestrator's merge by reading, `311c81ca`). orch `1fcc9df8`: finish.sh's stage «Windows tests under wine» sets `KT_FAULT_RECORD=1` as the job does (row 1363); t3686 keeps the line. Run on orch after the four merges that followed the push (none had run the tests that read the sources): **kt-cli whole 124 of 124; kt-app's `i18n_tests` 19 of 19, t4455 green**. The owner: 1362 → **В.2** («b.2», 00:47) — the change `media-identity-fresh` ordered to features-slow (`order-features-slow-1362.md`), after 1361. The reviewer: `d33823cb`, `6301386c`, `1fcc9df8` with three questions (`order-review-1363-1364.md`). Disk 107 GB.
- **2026-12-24, 01:08–01:17 — the reviewer: merge-ok `d33823cb`, `6301386c`, `1fcc9df8` (`1b154f91`, `docs/reviews/fixes-1270-1363-1364.md`, merged as `c87e2161`).** W1 (the leaky marks) accepted — the discriminator is the names of the LEAK lines; W2 yes; W3 — its line for `docs/orchestrator.md` is taken as written. Its W-1 on `idle_wands.py` (`ui_frames` has no budget of its own) is found-defects 1365, for features-slow's next touch of the scenario. fx-graph: `3b9a153e` = the cure of 1360 (t4677 asks Windows by `RtlLookupFunctionEntry`; the orchestrator's stand under wine with the catcher on: kt-time 5 of 5, t4455 twice green) — for the reviewer. Its second cut of 1358 (`0ebc465f`) was returned by an experiment on a 3 MB archive on nextest 0.9.146 and the runner's 0.9.154: the destination of `--extract-to` must exist; the remapped root must hold `Cargo.toml` even for `list`; an existing destination without `--extract-overwrite` is an error — and with it a file outside the archive stays — the third cut is waited for. features-slow: `be24e838` = the cure of 1361 (kt-media 140 of 140 on Linux; the orchestrator's stand under wine: t1460 and t3826 green) — for the reviewer.
- **2026-12-24, 01:19–01:27 — the two cures of the red `windows-test` merged; the tests that read the sources green on orch.** The reviewer (`795cb5a3`, `docs/reviews/cures-1360-1361.md`, merged as `bf91f0f9`): merge-ok `3b9a153e` and `be24e838` — W-A (a comment for `base == 0` in `function_entry`) and W-B (t1460's message names a write that kept the previous identity) with the next touch. Merged: **`t4677-1360` → `6eca724c`** (row 1360 fixed by reading, proven on the runner alone; the orchestrator's stand under wine with the catcher on: kt-time 5 of 5, t4455 twice green) and **`t1460-1361` → `efdac75a`** (row 1361 fixed; kt-media 140 of 140 on Linux, the orchestrator's stand under wine: t1460 and t3826 green; the conflict of `docs/found-defects.md` — its row 1361 against the orchestrator's rows 1362–1364 — resolved by taking orch's rows with its 1361). On orch `bf91f0f9` after the merges, by the new rule: kt-cli whole 124 of 124, kt-app `i18n_tests` 18 of 18, kt-media `t1460` green on Linux. Rows 1362–1364 had carried their number twice (the orchestrator's scripts; seen by features-slow's trial merge) — cured by `a77af332`. What the next push waits for: 1358's third cut (fx-graph; the first two were returned by the orchestrator's reading and by its experiment on a 3 MB archive — nextest 0.9.146 and the runner's 0.9.154). Disk 126 GB.
- **2026-12-24, 01:35–01:47 — the third cut of the 1358 cure merged; the quiet phase; the finish run of this push.** fx-graph's `326d3e06` (+ a merge of orch → `b7cacd09`): the junction `D:\kt` first, the archive unpacked by `nextest list` into `bin/extracted` (made by `mkdir -p`, `--extract-overwrite`), the job's loader copied beside the test executables and judged by its full path, the tests with `--extract-overwrite` — on the orchestrator's three places, each proven on a 3 MB archive on nextest 0.9.146 and the runner's 0.9.154 (`/tmp/kt-handover/arch-try-0105`, `nextest-0.9.154`): the destination of `--extract-to` must exist; the remapped root must hold `Cargo.toml` even for `list`; an existing destination without `--extract-overwrite` is an error, and with it a file outside the archive stays. The reviewer (`302c070e`, `docs/reviews/windows-picture-1358.md`, merged as `e8438ee6`): **merge-ok `b7cacd09`**; four words for the next touch of the job, ordered at once as a fourth small cut (fx-graph): W-1 the step's comment names the product's call (`LoadLibraryExW(name, 0, 0)` of kt-gpu); W-2 a check AFTER the tests that the copy survived the second unpack — without it a lost copy would turn the job green on the system loader; W-3 a leading phrase «what stands now» in row 1358; W-4 an assert in t4645 that every step name the guards anchor on (`WP_*`, `WT_*`) occurs once in `ci.yml`. **Merged `e7c479d6`.** On orch after it, by the rule: kt-cli whole 124 of 124, kt-app `i18n_tests` 18 of 18, the eight guards rc 0, validate 79 of 79. **The finish run of this push starts now** on the tree after this bullet (the quiet phase announced to the three executors at 01:43: no cargo, nextest, docker or live check until «builds allowed»). The fourth cut is CI-only (the workflow and the guards that read it) — it merges after the run with kt-cli whole on orch as its proof; the run has no stage that judges the `windows-picture` job. Disk 134 GB.
**Blocks since 2026-12-16** (`docs/orchestrator.md` › In ZCode): fx-graph rows 1200–1249, tests t3200–t3299 and
t4640–t4799; features-slow rows 1250–1299, tests t4800–t4899 (what is left of t3700–t3799 and t4620–t4639 stays its
own); mosh-sharp rows 1300–1349 (1150–1199 are no longer its block; 1300–1305 hold the two proposes of 12-22), tests
t3600–t3699 (t3690–t3699 taken; and t4551, t4552) and t4900–t4999 (t4900–t4906 taken); the reviewer keeps spec-engine's
and spec-features' blocks (t3300–t3599, t3800–t4099, t4100–t4499, t4500–t4599) and rows 1050–1149. The numbers the two
sections above reserve for changes stand: those changes have not started.
