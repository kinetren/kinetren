# Kinetren

> Until 2026-10-21 the program was called Kinotrain (full rename — change
> `kinetren-rename`). `.kt` files with the former root key `kinotrain` open only through
> the import door; the `kinotrain` data directory moves to `kinetren` on the first start.

A non-linear video editor. The code base is a cargo workspace in **`src/`**.

The rewrite from C++/Qt (v1) is complete with full parity; the old code is removed from the working tree and is available in the git tag **`cpp-reference-final`** (behaviour cross-check: `git show cpp-reference-final:<file>`). **Current contracts and the reasons behind decisions — OpenSpec: `openspec/specs/<cap>/{spec,design}.md`**, overview map — `docs/architecture.md`.

## Read first

1. **Read this file whole.** It holds the rules for every agent — "Invariants" and "Rules for agents" among them: the build and the tests, `heavy.sh`, the disk, commits, the class rule, What's new. They are mandatory.
2. **Before editing a crate, read its `AGENTS.md`** (`src/libs/*/AGENTS.md`, `src/apps/*/AGENTS.md`; the plugin crates under `src/plugins/` have none and read `src/libs/kt-plugin-api/AGENTS.md`) and the specs it names (`openspec/specs/<cap>/spec.md`, `design.md` next to it). For interface work: the UI checklist in `src/apps/kt-app/AGENTS.md`, the section "UI/UX is made FOR THE USER" — its "Checklist before closing ANY UI item" (items 1–27) and "Classes the owner repeated, numbered" (items 28–43).
3. **Before any UI/behaviour change — `docs/user-feedback.md`:** what the owner asked for, in his words, and what he decided. A limit, mode or look set at his request is not changed without a new request; one set before 2027-01-02 (the rounds of that time are not kept) is named by the checklist of `src/apps/kt-app/AGENTS.md` or by a comment at its place.
4. **The orchestrating session follows `docs/orchestrator.md`.** An executor's brief carries the rules it needs; `docs/found-defects.md` is the one list of what was seen and not fixed.
5. **OpenSpec.** Work is a change: propose → apply → archive. The steps are the skills `.agents/skills/openspec-*/SKILL.md` (propose, apply, archive, sync, update, explore); the commands of `.agents/commands/opsx/` are the same steps for a tool that loads them, each pointing at its skill. A tool that does not load them as commands or skills reads the file and follows it. `openspec` needs Node ≥ 20 (`~/.nvm/versions/node/v24.21.0/bin`).
6. **Where you stand.** The main checkout is `master`: never edit or commit there. A session works in its own worktree under `.claude/worktrees/<name>`, on its own branch, by absolute paths. `master` takes a branch only by a merge made by the orchestrator or the owner.
7. **Every heavy command goes through `src/scripts/heavy.sh`,** and the GUI binary is never started outside `scripts/live-check.sh` (the reasons are in this file, "Rules for agents").

## Build and tests (Rust)

```bash
cd src
cargo test                 # fast synthetic tests (no FFmpeg/audio hardware)
cargo test                 # conformance on real fixtures is on by default
                           # (feature ffmpeg of crate kt-media; needs the ffmpeg binary
                           #  to generate fixtures, src/fixtures/gen.sh)
cargo clippy --all-targets
cargo run -p kt-app        # GUI — a person starts it; an agent never does ("Rules for agents")
cargo run -p kt-cli -- …   # headless render/export
cargo run -p kt-cli -- probe <project.ktren> <from_s> <to_s> [--time]
                           # "what sounds at this spot" (R.43): effective events
                           # AFTER morpher layers, the prefetch order, foreign media in it
                           # and the engine build cost. The first thing to ask
                           # on a complaint "sound/picture here comes from another event".
                           # --time: does the audio render keep up with real time
                           # (judge SPEED only on a RELEASE build — debug
                           # is 9 times slower, item 301)
cargo run -p kt-cli -- chapters <project.ktren>
                           # the Chapter markers as a YouTube description list on stdout, each
                           # break of YouTube's rules on stderr (chapters-from-markers)
cargo run -p kt-cli -- pause-scan <project.ktren> <step_s> [--size WxH] [--wait-s N]
                           # seeks every step and composes as a paused preview does: a moment
                           # that never comes out complete is a frame that retries for ever
cargo run -p kt-cli -- trace [<dir>] loading|loop|during <a> <b>|slow|frame <id>|summary|machine|dump|chrome <out.json>
                           # the structured trace of ONE run (structured-telemetry): why the preview
                           # was Loading, pass by pass over a loop, what ran in a window, the slowest
                           # frames' critical path. The owner's file: <data>/trace (send the folder).
                           # `--trace DIR` on any kt-cli command records that run's trace there
cargo run -p kt-cli -- showcase <out.ktren> --sources <dir> --heavy
                           # the project of the idle-load guard: ten releases of a composition
                           # under Slowed, VHS Tape and Camera ISP, and a dense edit
cargo run -p kt-cli -- preview <project.ktren> <from_s> <to_s> [--size WxH]
                           # plays a range through the real player against a wall-clock
                           # output device: V-fps and V-skipped as the performance panel
                           # counts them, and a frame's time stage by stage. On a RELEASE
                           # build, with the footage in /dev/shm: on a busy disk two runs
                           # differ by hundreds of incomplete composites
python3 scripts/subset-fonts.py  # CJK/Arabic font subsets from the translation catalogs
./scripts/live-check.sh    # live scenarios on a virtual screen (Xvfb+openbox):
                           # the real kt-app, real gestures, screenshots in
                           # target/live-out; finish.sh runs them itself
./scripts/release-build.sh # release tarball: dist profile (strip+LTO) in an
                           # Ubuntu 22.04 container → runs on glibc >= 2.35; inside
                           # "ldd without libav*" and the GLIBC_ ceiling are checked
./scripts/release-build.sh --target windows  # (make windows) the portable Windows zip,
                           # cross-built with mingw in the `windows` stage of the same
                           # Dockerfile; inside, the PE imports are checked (no av*/sw*,
                           # no mingw runtime DLL); no FFmpeg DLL is ever packed
./scripts/target-prune.py  # drop the STALE artifacts of target/debug (cargo names what the
                           # tree needs; the rest goes). A fresh build is ~14 GB, but every
                           # core edit leaves new copies of ~96 test binaries: one agent day
                           # grew a worktree's target to 142 GB. finish.sh runs it; a
                           # session runs it after every committed stage too (in ZCode the
                           # orchestrator prunes the sessions' targets: docs/orchestrator.md,
                           # "In ZCode")
./scripts/windows-test.sh  # (make windows-test) the workspace tests for Windows under
                           # wine; the windows-latest CI job runs the same archive.
                           # A test build for Windows is 49 GB and the disk has room for
                           # one, the orchestrator's: the tests under wine are run there,
                           # on the committed sha (docs/orchestrator.md, "In ZCode")
./scripts/windows-test.sh --check
                           # that the workspace and its tests TYPE-CHECK for Windows, in
                           # this tree's target/win-check (about 1 GB; it goes when the
                           # branch is done): how a session proves a Windows change
```

System requirements for the full build (kt-media/kt-app): FFmpeg dev packages (libavcodec/format/util/swscale/swresample), `clang` (bindgen), `libasound2-dev` (cpal/ALSA), the `ffmpeg` binary in PATH (export and fixture generation). The crates kt-time/kt-model/kt-fx/kt-cache and the kt-engine core build and test **without** any of this.


## Workspace map

```
src/apps/kt-app     eframe GUI: timeline, preview, cpal output, translation catalogs i18n/;
                     the code is the LIB kt_app (app-lib-bench): `kinetren` is the thin executable
src/apps/kt-bench   the benchmarking binary: decode-frames / ledger-probe / audio-quantum, ns+allocations
                     per op through a counting allocator (app-lib-bench; the memory research's sites)
src/apps/kt-cli     headless render (determinism, golden tests, CI)
src/libs/kt-alloc   the process allocator: jemalloc by default, `KINETREN_ALLOC=system` the way back;
                     Windows keeps the system allocator (kkt-26.12.25 z4)
src/libs/kt-time    90 kHz ticks, ranges, fps/audio-burst grids (no dependencies)
src/libs/kt-model   timeline model, commands, undo
src/libs/kt-otio    OpenTimelineIO (.otio) exchange DOORS: import/export, schemas+passthrough,
                     metadata["kt"]; the PROJECT file is our own `.ktren` (a `.kt` of an earlier build comes in through import) (kt-model::project_file, R.70)
src/libs/kt-media   MediaSource trait, bridge to kt-ffmpeg, SyntheticSource, sidecar index DB
src/libs/kt-text    title rasterization: harfrust+ab_glyph, vendored Noto Sans (R.52)
src/libs/kt-cache   burst cache + coverage (the only truth about "warmth")
src/libs/kt-fx      AudioFx/VideoFx: slowedreverb, gain, video FX
src/libs/kt-crash   the native-crash report: an async-signal-safe handler writes a raw report
                     (thread, stack, threads, mappings), a healthy process symbolizes it (segv-crashes)
src/libs/kt-engine  render graph, MediaWorker scheduler, transport, prefetch, export
src/libs/kt-plugin-api  the plugin contract (plugin-api-stage1): manifest + param passport, the
                     FX/transition/generator kernels, the registry by family; depends on kt-time and serde
src/libs/kt-plugins-builtin  the assembler: the closed list of built-in plugin ids and `install()`;
                     a normal dependency of kt-app and kt-cli only, a dev-dependency of core tests
src/plugins/*       the effects a person picks, one crate per family: fx-audio-{dynamics,modulation,
                     tone}, fx-video-{color,distort,stylize,blur,tape}, transitions-{basic,styled,volume},
                     generators-{basic,test}; a plugin's id is its file tag. An edit here rebuilds
                     the family, the assembler and the binaries, no core crate (t977)
```

The core keeps what is not an effect a person picks: the Geometry node, CamMotion, LayerMix, the
crossfade and the title. Every picked effect is a plugin. Since `plugin-api-barriers` this includes
the barriers: each declares its kernel and a GPU pass graph.

Every libs/ crate, apps/kt-app and apps/kt-cli have their own `AGENTS.md` with invariants and non-obvious decisions. Read it before editing the crate.

UI parity with the old Qt editor: U1–U4 done — markers/region/loop/punch-out/copy-paste chains/volume rail/stereo waveforms/filmstrip/meters+fader/media bin/FX editor with automation/render dialog/autosave. E5 ported all 10 video FX, H1 — the morpher system (morph tracks, placement, FX batches, bake; tests 35–36). I1 brought the perf panel to the v1 level and beyond: a 5-series FFmpeg activity graph (Total/Open/Read/VDec/ADec from the live kt-ffmpeg::iostats counters), no-read drops (prefetch thrash) in the cache churn, cache occupancy against the real limit, "pinned legends" with callouts, "×N" log dedup, threshold warnings. Functional parity with v1 is CLOSED (in v1 a third of the panel metrics were dead zeros — we do not reproduce them, see test 37).

## Time model

- The unit is the **tick = 1/90000 s** (`kt_time::Tick`). 90 kHz divides every frame rate (24/25/30/60) and the audio-burst step.
- Audio: **48 kHz stereo f32 interleaved** right after decoding and all the way to the output. Audio burst = 1024 frames = 1920 ticks ≈ 21.3 ms. Tick↔sample: `samples = ticks * 48000 / 90000` — exact (15/8).
- Video: a frame on the project fps grid; the burst index is aligned to the `90000/fps` step.
- The project format holds only ticks, no milliseconds.

## Invariants (breaking any of them is a regression; each has a test)

The full text of each invariant, its scenarios and mandatory tests are in `openspec/specs/<cap>/spec.md`;
reasons and history are in the `design.md` next to it. Here — one line each, to remember.

1. **Audio inside the engine is always f32 48 kHz/2ch.** FX and the mix never see the file's sample rate — `audio-render`.
2. **FX state is touched only by the audio render thread, and so is the final mix it keeps.** No mutexes around FX, no access from prefetch/meters (the meters' probe keeps a store of its own); prefetch fills only the pre-FX cache. The render thread keeps the final mix of what it rendered (after effects, track stages, reels) per burst, keyed by the scene hash of the events heard there, and hands a covered range out again with no decode and no effect run; leaving it, the effects are brought back to the continuous play before anything is kept (kept-mix-settle) (owner, kkt-26.11.07b: "variant A" — a covered range keeps its sound like a prerender in VEGAS) — `audio-render`.
3. **A model edit does not destroy FX state.** Chains are diffed by clip id: the same chains → the same state objects, parameters → `set_params`, buffers are zeroed only on seek — `audio-render`.
4. **The cache is the only truth about coverage.** Coverage bars = `BurstCache::coverage()`; quality and the decode scale step are part of the key and part of the ORDER (prefetch, composite, export and the bars all ask the same thing). What the bars draw bright plays without work: the executor's kept composites and the kept final mix, as their owners report them — `video-plan`, `media-index`.
5. **A decoder instance is owned by exactly one thread.** **Live playback** owns no sources: playback and prefetch go through the MediaWorker priority queue with generation cancellation, and playback never blocks. **The offline path** (thumbnails and effect cells among it) opens its OWN short-lived source under three conditions: it **does not share** it with anyone, it **promises no tempo** and its job is **finite and cancellable**. Breaking any of them — back to the queue — `media-index`.
6. **The cpal callback is the master clock.** The playhead advances by the frames the callback HANDED OUT; starvation gives silence but does not stop time (except before the first frame); no allocations and no locks in the callback. The device plays only while there is sound to play: a thread of its own starts it on Play and pauses it a second after, closing it only when a pause fails or keeps calling back (kept-mix-settle, play-start-and-prefetch D5) — `transport`.
7. **There is one composition code path.** `frame_plan` is shared by preview and export; the GPU (`dyn VideoGpuExec`) is its one executor, held to stored frames by the `FrameTol` tolerances; with no device the preview has no picture and says so, and an export refuses; geometry series are fused in one pass, the chain plan is built by `plan_chain` — `video-plan`, `video-fx`.
8. **Timeline scroll/zoom produces no decode requests.** Waveforms come from the peak pyramid, thumbnails from the sidecar, reel previews from the cache keyed by `content_hash` with a disk tier — `media-index`, `compositions`.
9. **Export is fully in-process.** libavformat/libavcodec of the system FFmpeg, an encoder cascade with a real open check; no temporary files, no external binary. The one exception: our own binary, started once, meets a libva driver first, so a driver that faults cannot end the render — `export`.
10. **The binary does not link against libav*.** FFmpeg loaded at run time, the major version from `avcodec_version()`, one binary for FFmpeg 6/7/8/9: Linux by SONAME (`ldd … | grep -c libav` == 0), Windows from ONE folder found by the search plan or downloaded on a click (the PE imports name no av*/sw* DLL and no mingw runtime) — `media-index`.
11. **Determinism, in three levels** (determinism-relaxed; owner, 2026-11-30: "we relax the byte-for-byte strictness of the rule"). Exact everywhere: inputs, keys, integer kernels, the file text. The same bytes run to run on one machine and build, and between two forms of one path there. Across machines, builds and libms: within the kind's class of ONE stored reference (`AudioTol` for sound, `FrameTol` for pictures), re-stored only by a change that leaves the class, with its measurement. No wall clock in offline paths — `video-plan`, `export`, `audio-render`.
12. **Video display is not quantized by the audio callback, the UI does not heat the system.** The display position is interpolated (`video_playhead()`), repaint only while something moves, no allocations in draw paths — `transport`, `ui-timeline`.

## Rules for agents

- **Everything written into the repository is English** (owner, 2027-01-02): code comments and doc comments,
  scripts, CI comments, specs, docs, proposals, registries, test and guard messages, commit messages. The owner's
  words are recorded as faithful English translations with the pointer kept exact (the claims file and its item
  id, e.g. `kkt-26.12.05` H29); a quote of a request or a decision is never pasted into the code. The only
  translated-by-design text is the product speaking: the UI catalogs (`src/apps/kt-app/i18n/`) and the localized
  packaging metadata (`src/packaging/`); test data that mirrors localized product content stays as the product's
  example project names it. Guarded by `src/scripts/lang-en.py --check`.

- **Before any UI/behaviour change — `docs/user-feedback.md`**: the history of the user's requirements in his own words (what he asked for, which decisions he made, what he repeated). A limit, mode or look set at his direct request is not changed without a new request. After every round of remarks the list is appended THERE, before work starts.
- Before editing a crate — its `AGENTS.md` and `openspec show <cap> --type spec` for the capabilities named in its first line; the `design.md` next to it — reasons and what was rejected. Before architectural changes — `docs/architecture.md`. Work is done as an OpenSpec change (`/opsx:propose` → `/opsx:apply` → `/opsx:archive`); `openspec` needs Node ≥ 20 (`~/.nvm/versions/node/v24.21.0/bin`).
- **Before implementing a new FEATURE (not a defect) — `docs/features/`**: reconnaissance of other editors (what Vegas/Premiere/Resolve/FCP/AE can do, which non-obvious detail makes it work, what our verdict is). No note for the feature — create it first, then write code; the rules are in `docs/features/README.md`, the check is `python3 src/scripts/features-index.py --check`.
- A newly found defect/subtlety → document it right away: a scenario with a test goes into the capability's `spec.md`, the "why" into its `design.md` (or the crate's `AGENTS.md` if it is a code-writing rule), and close it with a regression test where possible.
- **An old file stopped loading — the fix goes into IMPORT, not into the reader** (owner's
  decision, R.67): `File → Import older Kinetren project…` → `kt-otio legacy_import.rs`,
  a table of fixes with the version each was added for; dropping support for a version removes
  its fixes. The reader does not learn new old forms; the plain "Open" rejects such a file naming
  its version and the import menu item. Spec — `project-format`.
- **A model change the OTIO export cannot express goes into "What OTIO export loses"** (owner,
  CORE section of `ktprompts_v26.10`: "any agent that adds any new feature that breaks otio must
  record it in a separate list"): a row in that section of `docs/ktprompts/v26.10-index.md` — since
  which change, what the model has, what the `.otio` export does with it (drops, flattens, writes
  into `metadata["kt"]`). The project lives in `.ktren`; OTIO is only a door, supported last.
- **The owner's claims files are indexed** (R.71): every `docs/ktprompts/<name>.txt` (verbatim) has
  `<name>-index.md` — a row per numbered item with its source line, a state from the closed set
  (`done` R.NN + a live test / `partial` / `no` → capability or note / `question` / `future`) and a
  stage. A new claims file gets its registry before any of its items is taken; a round that closes
  an item moves its row. Guarded by `src/scripts/ktprompts-index.py --check` (t823) and `finish.sh`.
- **A new UI scenario (test ≥ t783 in kt-app) carries a `- **PATH**` line** — the mouse steps and
  what the person sees after each; guarded by `src/scripts/specs-user-path.py --check` (t799)
  and `finish.sh`. A live scenario takes a screenshot per step (`kt_live.step`), `finish.sh`
  prints their list after the version, and a report on UI work carries them. Runs use OUR
  fixtures, not the owner's projects ("item 1 but not on my projects", R.67).
- **Commit every complex stage AUTOMATICALLY** (owner's requirement, 2026-09-22): a tasks.md section / round stage is finished and the check is green → commit at once, without being asked; the message in English (owner, 2026-10-21), the first line — the stage and what was done. Uncommitted work at the end of a session is a process defect.
- **`master` changes only by a merge from a branch** (owner, 2026-11-01: "I forbid any agent to
  make edits in master directly without a merge from a branch"). Every session works on its own
  branch in its own worktree (`.claude/worktrees/<name>`); `master` receives that branch by a merge
  COMMIT, never a fast-forward (owner, 2026-11-09: "so that in master there is one commit per change,
  and all the intermediate ones sit in a loop at the side"): `git merge --no-ff`, so `git log --first-parent
  master` reads one commit per change and the intermediate commits sit on the side loop. The merge
  itself is done or ordered by the orchestrating session or the owner. A commit made on `master`
  itself is a process defect.
- **Every heavy command goes through `src/scripts/heavy.sh`** (owner, kkt-26.12.09 K1/K6; found-defects 849: the
  machine went down out of memory three times, the third from a build run beside heavy.sh, which took the whole desktop
  with it): `scripts/heavy.sh cargo nextest …`, `scripts/heavy.sh cargo build …`, `cargo check` and clippy too. It runs
  the command in the user slice `kinetren-heavy.slice` (the machine's memory less 10 GB, no swap) and a slice per
  session (14 GB), runtime properties only, with `oom_score_adj` 1000 so a global OOM ends heavy work, never the
  desktop. finish.sh, live-check.sh, release-build.sh and the container tests enter it themselves (t3685).
  CARGO_BUILD_JOBS and NEXTEST_TEST_THREADS follow the session's bound when unset. When `sccache` is on the PATH,
  `heavy.sh` makes it the rustc wrapper: the dependencies' artifacts are kept by the hash of their inputs, so a new
  worktree's first build compiles only its own crates (every worktree keeps its own `target`; `KT_NO_SCCACHE=1` runs
  uncached). A script or a stage that exits 75 did NOT run: `heavy.sh` found no room for its container beside the
  other sessions' work.
- **The GUI binary is never started by an agent** — not `cargo run -p kt-app`, not `target/debug/kinetren`, not
  even with `--version` (2026-11-08, 16:40: the orchestrator ran `target/release/kinetren --version` to print the
  version; the GUI has no `--version`: it took the word for a file, opened its window on the owner's desktop with
  his real data folder `~/.local/share/kinetren`, appended to his journal and load report and asked GitHub for
  updates). The program runs only through `scripts/live-check.sh` (its own virtual display and XDG folders); the
  version comes from `finish.sh`'s `VERSION:` line or `git describe`. `~/.local/share/kinetren` is never touched
  by a test or an agent.
- **Nobody pushes** (owner, 2026-11-01: the orchestrator never pushes; `git push` is his). A branch is handed
  over by its sha.
- **The disk is short** (owner, 2026-10-30 and 2026-11-01). A worktree's `target` is ~14 GB fresh
  and grows with every core edit. So:
  - `scripts/target-prune.py` runs after every committed stage (in ZCode the orchestrator runs it over the sessions'
    targets: a command in a chat of its own can wait on the owner's click — `docs/orchestrator.md`, "In ZCode");
  - a worktree whose branch is merged is removed (`git worktree remove`);
  - no `--deep`-style rebuilds just to measure.
- **A merged feature or visible fix writes its line into What's new in the same merge** (owner,
  2026-11-01): `docs/guide/whats-new.md`, the section of the current month (`## ktYY.MM`, newest
  first). The line is in human language: what a person can now do or no longer suffers from,
  not a change name, not a test number. Internal work a person cannot notice gets no line.
- **An IMITATION of a physical effect is not a SIMULATION of it** (owner, 2026-11-01).
  - An imitation reproduces the LOOK by image operations (the current VHS: an RGB shift, scan
    lines, jitter).
  - A simulation models the PROCESS and its causes. The VHS one writes a signal to a tape and
    reads it back with heads on a drum, so heads, wear and tracking are its parameters. The ISP
    one goes from a sensor's mosaic to YUV.
  - A request for a "real" effect is a simulation. Its note in `docs/features/` names the
    physical chain step by step and which parameters are physical quantities. Its interface is
    a device-like panel, not a column of sliders.
  - An imitation is never offered as the answer to such a request, nor renamed into one.
  - **A simulated device that records picture AND sound simulates both** (owner, 2026-11-03:
    "agents … did not think that the vhs tape also needs a paired audio filter, and datamosh
    too"). The tape, the codec, the phone: the audio half is a paired effect on the linked
    audio, driven by the SAME device state (one tape, one deck, one stream), so a dropout, a
    head clog or a broken keyframe is seen and heard at the same moment. A new simulation
    effect is not done until its pair exists or its note says why the device has no sound.
- **A problem is a CLASS, examined in every subsystem** (owner, R.8 item 17, repeated 2026-11-07:
  "any problem we discuss MUST BE CHECKED AGAINST OTHER SUBSYSTEMS/CASES/PLACES").
  His example names one place; the defect is the mechanism behind it. A change taking a complaint
  first states that mechanism, then walks EVERY subsystem, window, panel, effect and path where it
  can act the same way, and writes the list of what was checked and found into its `design.md`;
  the report names them. A change named after one widget or one effect is a sign of looking
  "through a crack", not a revision. (This is not "squeeze everything": a limit he set stays.)
- **The program at rest costs nothing, and this is tested** (owner, 2026-11-07: "WHY ARE THE AGENTS NOT
  ORDERED TO TEST THIS?!?"). A change that touches the UI, the preview, the engine or an
  effect is measured for processor load on a pause, with the mouse moving over a static place, and
  with an effects window open, on a project that carries heavy effects, not on an empty one. A
  green test says nothing about load. No interface action waits for a picture: a slow effect costs
  frames, never the Undo.
- **Caches are allowed where they pay** (owner, 2026-11-01): a memo or a disk tier is a normal
  tool, not a last resort. It must be keyed by what determines the result (content hashes,
  revisions — never a guess that can go stale silently), bounded in size, and invisible to
  determinism (invariant 11: the same bytes with and without it on one machine). A durable store is salted by the
  code that makes it (its source, comments left out) and its stored references: an edit or a re-store moves the salt,
  never a guess about which edits matter (determinism-relaxed D4).
- **No co-authorship in commits** (owner, 2026-10-21): agents MUST NOT add `Co-Authored-By:` or any other AI/agent attribution lines to commit messages, tags or PR texts — "these are junk lines". Commits are authored as the repository's configured identity (`log <log@kinetren.com>`, set in the local git config); do not override it.
- **A test waits for what must happen with `kt_time::test_deadline()`** (test-stability, t1671): a ten-minute guard against a hang, no claim about speed. A wall-clock limit of its own is allowed only where the limit IS the check, and the list in t1671 names it with its reason. A red under load is a cause to find, not noise to rerun: a retry of a test is not a fix. A live scenario reads a CONSEQUENCE with `app.until(…)`, `app.wait_gone(…)` or `wait_playhead`, never the dump right after a gesture.
- `cargo test` must be green on every commit; all tests named in the `TEST` lines of the specs (running tNNN numbering) are regression tests and must not be weakened/removed without an explicit decision of the user.
- Do not add a dependency on FFmpeg/audio hardware to kt-time/kt-model/kt-fx/kt-cache/the kt-engine core. GPU (wgpu) lives ONLY in kt-gpu; kt-engine knows only the `VideoGpuExec` trait (the executor is injected from kt-app/kt-cli).
- **The dev profile builds with `opt-level = 1`, dependencies with 2** (item 301). `[profile.dev.package."*"]` covers ONLY dependencies: our own crates were built unoptimized, and on a dense edit the audio render in dev went past 100 % of real time (112 % against 10 % in release) — the ring drained, callback underruns grew. With level 1 the same spot takes 18 %. Overflow checks and `debug_assert!` do NOT depend on the level and stay on. **Still judge SPEED on release**: measure with `cargo build --release -p kt-app` and `kt-cli probe … --time`.
- **Work ends with `./scripts/finish.sh` and the version in the report** (requirement item 7 round 12). `cargo test` builds a SEPARATE test binary and does NOT rebuild `target/debug/kinetren` (the kt-app package binary; that is the program's on-disk name since 2026-10-22) — the one the user runs: twice because of this he got a stale program and took defects as unfixed. The script rebuilds kt-app/kt-cli, prints the version `vYY.MM.DD-hash` and cleans old tarballs out of `target/dist-out`; `--release` adds a tarball, `--deep` removes the regenerable `target/release` and `target/dist-container`. **One finish.sh at a time on the machine** (owner, 2026-11-01): a machine-wide lock (`$XDG_RUNTIME_DIR/kinetren-finish.lock`, held by `flock -o` around the run) makes a second run wait and say who holds it; three parallel runs made each several times slower. `KT_FINISH_NO_LOCK=1` skips it. **When an orchestrating session runs the work in stages,
  `finish.sh` runs once per STAGE on the merged tree, by the orchestrator** (owner, 2026-11-03:
  "finish.sh must be run after every stage, not at the end of every separate request"): an
  executor ends with the tests of its specs, `cargo test` of what it touched, clippy, its own live
  scenario — not finish.sh; target-prune is the session's, in ZCode the orchestrator's. **`--ci-green <run id>`** (the
  owner, 2026-12-30: «yes, I agree with 1 and 4» — one commit carried the Linux suite four times): after his push and a green
  CI run on master's sha, the finish run may go as `finish.sh --ci-green <run id>` — the script itself asks the public
  runs API and refuses before the first stage unless the run is green on this tree's `HEAD`; the workshop stage then
  keeps its 0 s line in the cost table naming the run, and the rest of the run (build, live scenarios, the CI's
  container stages, guards) is as usual. It runs in the worktree standing on that sha — never in the main checkout,
  whose `.claude/worktrees` the walking guards read as sources. The orchestrator's
  instructions: `docs/orchestrator.md`.
- **The dev profile keeps `debug = 1`** (change ci-speedup, D8): line tables and function names,
  as the release profiles. Full debug info took the target from 14 GB to 27 GB, and an edit that
  relinks the test binaries waited on the disk. `"line-tables-only"` is not enough: a crash report
  needs the function's module path (t1072).
- The program version is `kt-version` (build.rs, commit date + hash). The manifests keep `0.1.0`: semver does not accept `v26.08.27-…`. The debug title shows the full version, release — the short `ktYY.MM`.

## Editing a crate — which tests are mandatory

The "crate → mandatory tests" table moved into the specs: `openspec show <cap> --type spec`
gives the capability's requirements and scenarios, each scenario has a `TEST tNNN (path)` line.
Capabilities by behaviour: time-model, transport, audio-render, video-plan, video-fx, audio-fx,
transitions, automation, morpher, compositions, generators, media-index, export,
project-format, durability, ui-timeline, ui-reach, ui-controls, telemetry, plugins. Every crate `AGENTS.md` states in its first
line which capabilities cover it. **Any UI change** — kt-app `reach_tests.rs`
(`ui-reach`) and `layout_tests.rs` (`ui-timeline`); any text in the UI — `font_tests.rs`/`i18n_tests.rs`.

All together: `cd src && cargo test --workspace` (plus `cargo clippy`).
