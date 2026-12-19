# Build queue of the open changes

The order in which the open OpenSpec changes (`openspec/changes/*`) go to the chats, **two at a time** since 2026-12-15
(the owner, kkt-26.12.15 L5: "чет там всё рассыпалось-остановилось.. давай потихоньку в два чата тогда работать"; before
it three executors, `docs/orchestrator.md`: "три исполнителя"). The orchestrator owns the file and moves rows as work lands.

Rewritten 2026-12-17 (spec, the reviewer) against orch `8be2b311452df9aa5fad52e0df1ab2ebc09d2b36`, by reading only — no
build, no run — on the owner's word of 2026-12-16 (kkt-26.12.16, M3): "Там и другие спеки есть их тоже надо продолжать
делать. Они там могут быть не в приоритете раскиданы.. А ты эти еще не доделан...". Before it the file was rewritten
2026-11-24 (`286c406c`), 2026-11-30 (`de970e81`, `28e706ac`, `b98d5569`) and 2026-12-06 (`63a6dc64`), with block lines to
2026-12-09; its last "Running now" was stage 25's.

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

**How a slot is filled.** At most two chats work at a time: two executors, or one executor and the reviewer; a third
starts when one has ended its turn. Each change is given the AREAS it writes (below). Two changes run together only when
they share no area, or when the sharing is named here and is of different files. A change starts when what it needs
first has merged into orch. A change whose owner question is open does not start. While `finish.sh` holds the machine an
executor gets the propose phase of its next change (reading, documents, specs; no cargo) and "builds allowed" after it.

**One shared thing is allowed in parallel: the `.kt` version number.** A change that "raises the file by content"
takes the next free `PROJECT_FILE_VERSION_*` when it merges. If two land in one stage, the second renumbers at its
merge. These changes are marked **v+**; two of them at most at once.

**The releases this file names.** S25 = kt26.11.30-30d5a54c, S26 = kt26.12.01-c74a16e6, S27 = kt26.12.08-d83b48d6
(master stands there), S28 = orch since `b4bd621d`, not released. "In" in the tables says which release carries a
change's merged work.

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

## The truth of every active change (2026-12-17, orch `8be2b311`)

Seventy changes are active in `openspec/changes/` (the count of M3's row was 69; 202 are archived). "Tasks" is
done/total, counted from each `tasks.md`. **Sixteen are built and wait only for their archive; ten are nearly done; five
are started; thirty-nine have a design and no line built — twenty-eight of them with their proposal ticked, eleven with
no task ticked at all.** "Needs first" is one of: nothing; a run (whose); the owner (what of his); a machine (which);
after `change` (an unmerged change). ★ is the owner's "build now" of kkt-26.11.20 as the old file marked the row.

### A. Built — the archive is all that is left (16)

None of the sixteen needs a chat or a run: each stood in a release whose `finish.sh` ran green, so its last line
("the version in the report") can be ticked with that release's version and `openspec archive` follows.

| Change | Tasks | What is left | In | Needs first | Areas |
|---|---|---|---|---|---|
| `bin-alt-playhead` | 3/3 | the archive | S27 | nothing | TIMELINE-UI (`timeline.rs` `BinLanding`), SHELL (`app.rs` drops), catalogs, the guide |
| `chroma-key-upgrade` | 13/14 | 4.4 the finish line | S25 | nothing; an archive of it stands on the branch `archive-disk-chroma` (2026-11-30), never merged | COLOR-FX, MODEL, UI |
| `click-in-its-place` | 2/3 | the archive | S25 | nothing | TIMELINE-UI |
| `controls-vegas-tile` | 5/5 | the archive | S25 | nothing | UI-CONTROLS |
| `detached-windows` | 8/9 | 2.2 the finish line | S27 | nothing | SHELL |
| `determinism-relaxed` | 14/15 | 4.3 the finish line | S26 | its deltas' "two ulps" read as t4181's classes before the archive (`docs/reviews/win-gpu-export.md`, (b)) | TESTS, the testkits, `kt-plugin-api/src/math.rs` |
| `durable-history-and-mix` ★ | 9/9 | the archive | S26 | nothing | CACHE (`mix/`), AUDIO, PLAYER |
| `one-scrollbar` | 2/3 | the archive | S25 | nothing | TIMELINE-UI |
| `project-extension-ktren` | 6/6 | the archive | S26 | nothing — G10's "nearest release" was stage 26's | MODEL (a constant), SHELL doors, packaging |
| `stage24-reds4` | 3/4 | the archive | S25 | nothing | DURABILITY, MEDIA-INDEX, UI-CONTROLS, the plan |
| `stage24-reds5` | 4/5 | the archive | S25 | nothing | DISTRIBUTION, GENERATORS, TELEMETRY |
| `timeline-gestures-f1-f5` | 6/6 | the archive | S25 | nothing | TIMELINE-UI |
| `toolbar-more-menu` | 2/3 | the archive | S25 | nothing | TIMELINE-UI |
| `track-graph-picture` | 4/5 | the archive | S25 | nothing | AUTOMATION, VIDEO-FX |
| `ui-classes-12-05` | 10/10 | the archive | S27 | nothing | kt-app only |
| `undo-per-gesture` | 2/3 | the archive | S25 | nothing | TIMELINE-UI |

### B. Nearly done — one or two tasks, or runs only (10)

| Change | Tasks | What is left | Needs first | Areas | Whose |
|---|---|---|---|---|---|
| `disk-cache-during-play` | 11/12 | 5.1: 2.3 again with the cost apart from the gain (the first lap only, the cache emptied before each run) | a run: the heavy showcase, the cache emptied | CACHE (`render_cache.rs`, `mix_disk.rs`), STREAM (segments), EXPORT (encoders), AUDIO | mosh-sharp (the owner's I2, kkt-26.12.06) |
| `geometry-curves` | 4/6 | 2.3: 838's class — a transition's, a camera's, a layer's formula (t3273), a generator's value edit (t3274); then the archive | nothing unmerged; a small branch | MODEL (curves), the plan | any; not beside `motion-driven-params` 1 |
| `llvm-gate-1187` (archived 2026-12-17, `80e81f65`; its What's new line went again at `52fd41e1` — 1187 open) | 8/8 | 3.1 the three stands in the FFmpeg 9 container; 3.2 What's new; 3.3 the archive | a machine: the FFmpeg 9 container on the committed sha; the gate is in orch (8be2b311) | kt-gpu | mosh-sharp |
| `loop-play-latency-hold` | 13/16 | 1.3 a probe on wine; 3.5 the owner's repeat; 4.2 the "why" after the archive | the owner: a wine machine with a sound device (the build container has none) | TRANSPORT, PLAYER | the orchestrator's build; the owner's check |
| `partial-repaint` | 15/19 | 5.1 live `idle` with the damage area printed and a `KT_FULL_PAINT=1` run before it (t4489); 5.3 row 847 closed or narrowed; 5.4 the finish line; 5.5 is a change of its own | a run: live `idle` on the heavy showcase | vendored eframe, kt-app (`preview_display.rs`, `app.rs`) | features-slow or fx-graph |
| `save-frame` | 16/18 | 3.2 idle on a project with heavy effects; 3.3 the finish line | a run | kt-engine `still`, kt-app, kt-cli `frame`, MODEL (stills) | the lane that built it |
| `space-hold-steady` | 8/10 | 3.2 live `idle` unchanged; 3.3 the finish line | a run | kt-app transport keys | the lane that built it |
| `track-stage-preroll` ★ | 12/16 | 2.6 the green list; 3.1 the pre-roll's cost by `kt-cli probe --time` on a release build; 3.2 the idle check; 3.3 What's new | a run: a release build for 3.1 (stage 28's) | kt-engine audio (`TrackStage`), PLAYER | mosh-sharp |
| `ui-disk-calls` | 4/5 | 4: live — the eight scenarios of 907, `ffmpeg_download`, `recover`, `welcome`, `masks` | a run: the live rig | kt-app, kt-text, kt-media, the live scripts | features-slow |
| `wand-follow` | 7/10 | 2.4 S3b: a composition instance's wand and a wand under a time-warping effect follow; 3.2 idle; 3.3 What's new and the rows | nothing unmerged; a run for 3.2 | kt-fx (`track.rs`), kt-engine (the follow job), kt-model (`Seed.follow`), kt-app | features-slow (the owner's H23, kkt-26.12.05) |

### C. Started — some of its build is merged (5)

| Change | Tasks | What is built, what is left | Needs first | Areas | Whose |
|---|---|---|---|---|---|
| `cached-final-render` | 7/14 | 1.1–2.2 and 3.1 are merged (3.1 in c67921a3, 2026-12-09, unticked); left: 2.3 (`Tenant::Render`), 3.2 the spans, 4.1–4.3 the window and kt-cli, 5.1 the draft | nothing unmerged (1068 and `export-into-surface` are in); 2.3 and `cache-blob-store` 2.2–2.4 meet in `cache_folder.rs` (the cache order below) | EXPORT, kt-ffmpeg (`muxer_impl.rs`, `nal.rs`, `gop.rs`), CACHE, DIALOG | mosh-sharp; the owner's A16 |
| `deadline-thread-priority` | 9/16 | sections 1–2 are merged (3be73279, S26); left: 3.1 the panel's line (t4178), 3.2 the pass's processor wait from `schedstat`, 3.3 D8 on a bare-metal host, 3.4 idle, 4.1–4.3 the close | 3.1–3.2 nothing; 3.3 a machine: a bare-metal host (steal under 2 %); 4.3 the owner's check (D9) | kt-time `prio`, the new `kt-prio`, PLAYER, `render_cache.rs`, kt-app `audio_out.rs`, `bg.rs`, the performance panel | mosh-sharp (found-defects 933) |
| `flatpak-flathub` | 12/22 | stages 0–1 and 2.1, 3.1–3.2, 4.2 are merged; left: the manifest (2.2–2.5 — its file `com.kinetren.Kinetren.yml` is in the tree, the task unticked), `flatpak-check.sh` and CI (3.3–3.4), GPU in the sandbox (4.1, 4.3–4.4), the Flathub PR (5.2) | the owner: his machines for 4.1 (Intel/AMD and NVIDIA in the sandbox), his PR for 5.2 | packaging, CI | the orchestrator's |
| `hdr-sources-to-sdr` **v+** | 13/20 | stages 1–4 (the 8-bit path) are merged (b714b7a2, S25); left: section 5, the 16-bit path, 5.1–5.6 (six sessions) | after `track-stream-stage` (3/16) and `scopes` (2/11): it doubles what they write; 5.5b an HDR surface | all the core crates; 5.5b vendors egui-wgpu | mosh-sharp; the owner's A25, B4 |
| `program-loudness-levels` | 12/18 | 1.1–4.3 and 5.4a are merged (S27 and 7f7fb098); left: 0.2 the owner's answer to D9's question; 5.1–5.5 the revision of 2026-12-09 (kt-model, kt-engine, kt-otio, kt-app, the guide) | 0.2: K4 and K5 of kkt-26.12.09 are to be read as the answer and written into `docs/user-feedback.md`, or asked in one line | kt-fx (the meter), kt-engine, kt-model, kt-app (the meters, the Loudness panel, the render dialog) | features-slow; the owner's K4, K5 |

### D. Designed, nothing built — the proposal and the answers are ticked (28)

| Change | Tasks | Needs first | Areas | The owner's word |
|---|---|---|---|---|
| `arm-build` | 3/9 | nothing unmerged (`determinism-relaxed` is built); a machine: an aarch64 runner. An unmerged branch `arm-build` (2026-12-01) holds a first measurement under qemu | the Dockerfile, release scripts, CI | D5 (kkt-26.11.22): Linux aarch64 first |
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
| `motion-driven-params` **v+** | 2/12 | nothing unmerged — `second-source-input` is archived (2026-12-01); not beside `track-stream-stage` 1.2–2.2 | MODEL (`CurveSource::Outer`, `autoplan.rs`), `video.rs`, `video_stream.rs`, AUDIO, FX-UI (`automation.rs`) | B7; fx-graph's next after `dot-memo-popups` |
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


## The order for two chats (2026-12-17, orch `8be2b311`)

The rule: what is nearly done first, then the owner's stars (★ of kkt-26.11.20, and his later words: H23, I2, K4, K5),
then by area, so that the two chats of a moment never write one file. Each row says which executor, what it needs
first and why it stands there; "stands beside" names the rows it may run with. The stage's own follow-ups are kept as
the orchestrator ordered them — fx-graph: `dot-memo-popups`, then `motion-driven-params`; mosh-sharp: `win-gpu-export`'s
F1 and F2, the stands of 1187, `cached-final-render` 3.2, found-defects 1151, 972, 1158, 1181, 1185; features-slow: the
advisories A1–A9 and A1–A5, 1047, the guard 852, then `wand-follow` and `program-loudness-levels` 5.x — and the rows
below are where those lists meet the open changes.

**The orchestrator's own, before any chat: the archive of the sixteen** (table A). It is text, it takes no slot and no
run: ten of them have been ready since S25 (2026-11-30), three since S26, three since S27. It shortens the list the
owner counts by a quarter, and it is where each delta becomes the main spec. `determinism-relaxed` goes last of them,
after its "two ulps".

| # | Row | Executor | What it needs first | Why there | Stands beside |
|---|---|---|---|---|---|
| 1 (spent 2026-12-17: the stands ran and the change is archived; the What's new line went again — the update above) | `llvm-gate-1187` 3.1–3.3: the three stands, the What's new line, the archive | mosh-sharp | `win-gpu-export`'s F1 and F2 closed (my re-read); then the FFmpeg 9 container on the committed sha — a run of the orchestrator's; the gate itself is in orch | three tasks from its archive; the gate stands in orch as a protection whose cost on a CPU adapter nobody has measured (`docs/reviews/win-gpu-export.md`, A1, A2): the stands are where it is measured, and master takes it only after them | 2, 4 |
| 2 | `wand-follow` 2.4 (S3b), 3.2 (idle), 3.3 (What's new, the rows) | features-slow | its advisories, 1047 and the guard 852 (text and small code); a heavy run for 3.2 | three tasks from its archive; the owner's H23 of kkt-26.12.05; kt-fx, kt-engine and the mask row — no file of row 1 | 1, 4 |
| 3 | **The measurement batch**: `disk-cache-during-play` 5.1; `save-frame` 3.2; `space-hold-steady` 3.2; `ui-disk-calls` 4; `partial-repaint` 5.1 and 5.3; `track-stage-preroll` 2.6, 3.1, 3.2, 3.3 (★) | the first of the two that ends its row (mosh-sharp's lane by its content: the 5.1 of `disk-cache-during-play` is its review's condition) | the machine free of `finish.sh`; a release build for `track-stage-preroll` 3.1 (stage 28's) | six changes are one run from their archive, and the runs want the same heavy showcase and the same live rig: one setup, one report, six archives — with row 2's idle check in the same sitting, seven; the largest step the list can take in a day, and it writes no source file | any row |
| 4 | `dot-memo-popups`, phase 2 (tasks 1.1–3.3) | fx-graph | the design's F1–F5 closed (the re-read of `docs/reviews/dot-memo-popups-design.md`), then "builds allowed" | the stage's own first for fx-graph; small; kt-app only (`fx_registry.rs`, `node_editor.rs`, `morpher_editor.rs`, `ffmpeg_setup.rs`); it closes row 1200 and rule 10's question | 1, 2, 3, 5 |
| 5 | `geometry-curves` 2.3 (t3273, t3274), then its archive | fx-graph after row 4, or features-slow after row 2 | nothing unmerged; two tests | two tasks from its archive, a small branch — and two designed changes wait on exactly this task: `point-tracker` 1.2 and `edit-analysis` 4.1 (row 838's class) | 3, 4, 6, 8 — not 7 (both write kt-model's curves) |
| 6 | `cached-final-render` 3.2, then 4.1–4.3 and 5.1; 2.3 last | mosh-sharp, after row 1 | nothing unmerged (1068 and `export-into-surface` are in); rows 1 and 3 first | started — 1.1–2.2 and 3.1 are merged; the owner's A16; EXPORT and DIALOG, which no row around it writes; 2.3 waits for `cache-blob-store` 2.2–2.4 (the cache order below) | 5, 7, 8 |
| 7 | `motion-driven-params` 1–2 | fx-graph, after row 5 | nothing unmerged — `second-source-input` is archived since 2026-12-01; not beside `track-stream-stage` 1.2–2.2 or row 5 | the orchestrator's own next for fx-graph; three designed changes stand behind it: `simulated-elements` (23 tasks), `track-stream-stage` 1.2–5 and, behind that, `hdr-sources-to-sdr` section 5 | 6 — with a text merge in `project.rs` if both land in one stage; not 8 (kt-model) |
| 8 | `program-loudness-levels` 0.2 and 5.1–5.5 | features-slow, after row 2 | 0.2 — the owner's answer to D9's question: K4 and K5 of kkt-26.12.09 are to be read as it and written into `docs/user-feedback.md`; if they are not, one line to him before 5.x | started — twelve of eighteen tasks are merged; the owner's K4 and K5 (kkt-26.12.09, his later words) are eight days old; kt-model, kt-engine, kt-otio and the Loudness panel | 5, 6 — not 7 (kt-model) |

**How the two at a time follow it.** Rows 1 and 2 start together (mosh-sharp and features-slow, each behind its
follow-ups). fx-graph is the third chat: it takes row 4 when one of the two has ended its turn, and row 5 right after
it — beside row 3 or row 6, never beside row 7. Row 3 goes to whichever frees first with the machine free. Rows 6 and 7
are a pair (mosh-sharp and fx-graph). Row 8 waits for row 7 to end and takes fx-graph's seat beside row 6; if row 6
ended first, a plugins row of the list below takes the other seat. No pair this paragraph names writes one file; the
two that would (5 with 7, 7 with 8) are kept apart.

**After the eight**, by area ("ready" = needs nothing unmerged; **v+** — two at most at once):

- **The owner's other star.** ★ `title-word-effects` **v+**: ready since `shared-events` (2026-11-29); MASKS and kt-text,
  beside anything but another MASKS change. ★ `multicam` **v+**: ready since the same day; MODEL and TIMELINE-UI — beside
  an EXPORT, DIALOG or plugins row, not beside row 7 or 8.
- **Ready, plugins and effects — no shared file; the rows for a slot that frees between two big ones.** `fx-lens-and-camera`;
  `fx-looks-w2` (not beside it in `fx-video-blur`); `transitions-w5`; `voice-presets` (not beside `presets-everywhere`);
  `title-motion-slots` (not beside `timecode-is-text`); `speed-ramp-presets`; `fx-buffer-and-relief` stage A;
  `pro-keyer` (ready since `chroma-key-upgrade`, S25); `temporal-barrier-3dnr` for events (not beside `track-stream-stage`);
  `datamosh-hand-keyframes` on his word.
- **Ready, the interface.** `fx-preset-change` → `presets-everywhere` → `voice-presets`; `memory-breakdown` (SHELL);
  `pause-detection` (all of it since `ripple-and-trim-modes`); `scopes` (GPU `engine.rs`: not beside `real-3d-groups`);
  `told-before-render` (S); `timecode-is-text`.
- **Ready, the model and the file.** `auto-ducking-by-role` **v+** (ready since S26); `real-3d-groups` **v+**;
  `geometry-fx-flex` **v+**; `frame-format-variants` **v+** (it stands before `edit-versions`); `project-scale` 1, then
  2–3 **v+**; `fractional-frame-rate` 1 crate by crate **v+**, its 2 in a quiet window between stages.
- **Ready, the library and the hosts.** `download-library` **v+** — it stands before stage B of `subtitles-and-text-editing`
  and of `speech-voiceover`, and before `wasm-plugin-host` 3.1; `wasm-plugin-host` (before `openfx-host`);
  `cache-blob-store` 1.1–1.2 (a new file and a kt-cli command — its bench's numbers decide stage 2).
- **Ready, with a machine or the owner in front.** `deadline-thread-priority` 3.1–3.2 now, 3.3 a bare-metal host;
  `cpu-second-executor` 1.1 now, 1.2 a card; `arm-build` (an aarch64 runner; the owner's D5; the branch of 2026-12-01
  holds a measurement); `flatpak-flathub` stages 2–5 (his machines for 4.1, his PR for 5.2); `loop-play-latency-hold`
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

**Blocks since 2026-12-16** (`docs/orchestrator.md` › In ZCode): fx-graph rows 1200–1249, tests t3200–t3299 and
t4640–t4799; features-slow rows 1250–1299, tests t4800–t4899 (what is left of t3700–t3799 and t4620–t4639 stays its
own); mosh-sharp rows 1150–1199, tests t3600–t3699 (and t4551, t4552) and t4900–t4999; the reviewer keeps spec-engine's
and spec-features' blocks (t3300–t3599, t3800–t4099, t4100–t4499, t4500–t4599) and rows 1050–1149. The numbers the two
sections above reserve for changes stand: those changes have not started.
