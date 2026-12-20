# Review: lost-device-words — the design, 6da4f1336bee34eb36d20189e5e99e99148fc2e5 (fx-graph's branch, on orch `d5eb26c1`) — 2026-12-20

Reviewer: spec. Scope: the propose phase — five files, +507: the proposal, the design, the tasks and the delta of
`openspec/changes/lost-device-words/`; no line of code, no run. Read against the brief (`brief-fx-graph-lost-device-words-26-12-20.md`),
the owner's M4 (`docs/ktprompts/kkt-26.12.20.txt:17`: "c29: написать"), found-defects 1188, the UI checklist 1–43
(`src/apps/kt-app/CLAUDE.md:365-453`), the five catalogs and the code at orch `d5eb26c1` — the commit changes no code. A trial merge
into orch `d5eb26c1` is clean.

**Verdict: merge-ok 6da4f1336bee34eb36d20189e5e99e99148fc2e5 — as a design; builds allowed.** Every line of code the design cites says
what the design says; each of the brief's eight states is a scenario with a test or a true reason; the delta keeps every scenario of
the requirement it modifies. No finding. Nine advisories: A1 and A2 are one line each and are to be taken into the design in the apply
commit, because they change what would be built; the rest are words.

## Verified by reading

- **The delta against main.** MODIFIED "A preview with no complete picture is an empty place under Loading"
  (`openspec/specs/ui-timeline/spec.md:1883`): its three scenarios stand under the same titles in the delta; "No picture yet…" and "A
  person opens the heavy showcase" are byte-equal to main; the sentence "A picture shown before the loss stays as it was held"
  (`:1894`) goes; "No video device, or a lost one, is no load" gets the words and t4649. The ADDED title is in no main spec. "The GPU
  backend is honest; device loss is announced once" (`:662-674`) needs no move: it says "no picture" already, and from this change
  that is true in full. The old fact stands in two places of the main specs, both in the plan: `:1894` and
  `openspec/specs/video-plan/design.md:950-952` (task 4.4).
- **One branch, two ways to it in the product.** `compose` is `video_executor_ready() || gpu_building.is_some()`
  (`src/apps/kt-app/src/app.rs:8633`); the other case is `:8768-8777` and `:8779-8782`. No device: `init_video_gpu` warns and
  returns (`:948-951`, `:978`) or the build fails (`:1021`) — `gpu_building` is set at `:977` alone, in the first frame of `ui()`
  and before any panel (`:13264-13289`), so a device on its way never stands one frame under the branch. Lost: the poisoning is
  written inside a compose (`src/libs/kt-engine/src/player.rs:2202-2205`). A new `KtApp` builds its engine again and holds no picture
  (`app.rs:1223`, `:1643`), so no third state carries one into the branch. A picture that lands in the frame of the loss — an ask
  answered before the executor went, taken at `:8765-8766` — is forgotten by the same lines: D1 runs after the take.
- **The doors.** `preview_texture_id` and `preview_glow_id` (`app.rs:9355-9390`); their readers: the place (`:8866`, `:8871`), the
  glow under the panels (`:2769`), the geometry dump (`src/apps/kt-app/src/timeline.rs:1520`, `:1524`), the detached preview — the
  same `draw_preview` in another viewport (`app.rs:2358-2379`). `PreviewDisplay`'s `Drop` takes the renderer's lock
  (`src/apps/kt-app/src/preview_display.rs:66-73`) as its `sync` does (`:32`, `:50`), in the UI pass where D1 runs;
  `sync_preview_filter` returns at once when the key is `None` (`app.rs:9376-9377`).
- **What is drawn only with a picture.** The outline, the safe zones, the masks, the geometry and the handle controls, the geometry
  button and the title drag are inside the block `app.rs:8866-8983`. The background (`:8863-8864`), the click area, the menu, the
  hint (`:8795-8815`), the canvas's gestures (`:8857`) and the viewer's corner (`:8984`) are outside it.
- **The texts of the centre.** One text is chosen at `app.rs:9047-9071` — the sound device's wait, the catch-up, Loading — at
  `shown.center()`, 16 px, grey 230. The owner's words for the place are his remark on the catch-up
  (`docs/ktprompts/kkt-26.11.10b.txt:3`); two texts follow them already.
- **What the design says of the tests.** `gpu_building` holds `RenderState` (`app.rs:464`); `egui_kittest` has no feature
  (`src/apps/kt-app/Cargo.toml:73`); no test sets the flag — `reach_tests.rs:5083` and `:7427` count constructors. t3634's first
  phase is the no-executor state (`src/apps/kt-app/src/ui_wait_tests.rs:767-800`). t4615's fake executor is the harness's way to a
  loss (`src/apps/kt-app/src/idle_tests.rs:2321-2335`); t2533 stands an executor and walks the image shapes
  (`src/apps/kt-app/src/layout_tests.rs:21569`, `:21611`); `widgets::elide_galley` is at `src/apps/kt-app/src/widgets.rs:2365`.
- **The catalogs.** No `[preview]` table in any of the five — only `[preview.zoom]` (`src/apps/kt-app/i18n/en.toml:2650`) — so the
  section is new and legal; a table with a child has its precedent in `[fx]` (`en.toml:649`) and `[fx.graph]` (`:2523`). The forms
  of the build (`src/apps/kt-app/build.rs:142-171`) hold: no placeholder, 57 and 55 characters, no ASCII comma, semicolon or
  question mark in the Arabic. The deny-list of t3759 (`reach_tests.rs:10366-10375`) meets none of the words. By script every character of
  the two zh-Hans sentences and of the two Arabic ones is already in its catalog: no subset to rebuild. The keys with the same
  matter carry `{0}` or the panel's form — `msg.video_fx_gpu_lost`, `msg.video_device_missing` (`en.toml:1126-1127`),
  `perf.video_fx_lost`, `perf.video_fx_none` (`:1248-1249`).
- **A device lost at rest** (D6) is as the design says: kt-gpu's callback writes a line and nothing else
  (`src/libs/kt-gpu/src/errors.rs:74-79`; the sink at `app.rs:13596`), and at rest no frame is asked — `changed` is false
  (`app.rs:8611-8626`) — so a wake alone would not bring the words; the frame must be asked. Rows from 1206 are free (the last row
  is 1205), and 1200–1249 is fx-graph's block (`docs/orchestrator.md:373`).

Verified by script, in an export of the tip (`/tmp/spec-r62-ldw-cptxmk`): `openspec validate --all --strict` 80 of 80; the MODIFIED
requirement against main, by a diff of the two blocks. The live coverage report, run read-only in an export of orch's tree: "the
program publishes 621 places, scenarios touch 541, with the mouse never touched 80 (declared limit 80)" (`src/scripts/live-coverage.py:156`).

## The eight points of the brief

1. **The class the delta creates against the design's walk.** The MODIFIED requirement loses no scenario (above). Six scenarios stand
   for the eight states: 6, the texture, is the second clause of "A device lost in the middle of a session" and of t4648's checks,
   with no line of its own in D3 (A5); 7, the place, is "The words at any size, in every language". The states that reach the branch
   in the product are two and both are walked (above). One thing inside the place is not walked: the sound device's wait, which is
   written at the same centre (A1).
2. **The words and the place.** K2 is the owner's remark on the catch-up, applied to two texts already; the third is of a kind. Of
   the checklist: 3 — nothing moves; 7 — measured, the one helper; 9 and 10 — not a hint and not an overlay, but a state's text where
   Loading is; 13 — no new strip; 33 and 34 — it says what the person cannot see and why the place stands still; 26 — each scenario
   a `PATH`, the live scenario a screenshot a step. The cause is the head of the line, so an elision keeps it; at 16 px the English
   is some 400 px and a portrait canvas is narrower — there the line will end "Graphics device lost — the…", which t4652 measures.
   Five languages, the existing keys and the glyphs: as above. The two nouns differ (A7).
3. **The section and R.49.** `[preview]` is legal and new. Nothing under `cfg(test)` is planned in `app.rs`; its first column-0
   `#[cfg(test)]` is at `:14295`, below `draw_preview` and `init_video_gpu` (`:13287`), so the catalog scanners will see the new
   product lines (A8 keeps it so).
4. **The words with no device are beyond the letter of C29.** His question (M3) and his answer (M4) were of a loss. They follow
   from his rules 33–34 (`CLAUDE.md:434-435`) and from the brief's state 2, which asked for one decision with its reason; the design
   gives it (`design.md:116-120`). They should be named as a second thing he will see, in C29's check line (`docs/owner-checks.md:63`)
   — What's new's line says it already (`design.md:227-230`) (A4).
5. **The controls with the picture gone.** As in a preview that has shown nothing: by the code none of them is drawn without a
   picture (`app.rs:8866-8983`), so the person loses nothing he has today in that state. The modes are not switched off — `geom_ctl`
   keeps its value and the place's menu offers it (`:8812-8813`); the edit stays in the inspector and the timeline; the canvas zooms
   and pans (`:8857`). Rule 34 is met by the words. One line to add to D1: "the mode is not switched off".
6. **`KT_VIDEO_DEVICE=none`.** No guard lists the app's debug envs. The lists are `CLAUDE.md`'s "Debug env" (`:253-265`; task 4.5)
   and a features note where one speaks of the place — none does. The live runner hands its environment to the program
   (`src/scripts/live/kt_live.py:373`), as `device_wait.py:25` does with its own. `scripts/live/no_device_words.py` is the
   neighbours' form (`main(out)`, `app.step`), and the scenarios carry their `PATH` (the delta `:87-91`).
7. **The row of a loss at rest.** 1207 is fx-graph's (1200–1249); 1206 is free too. It does not block: before this change the
   rest case was the same and said nothing at all, and its cure is a hook in kt-gpu and one forced ask — another change, as the
   design says. It is the one case where the owner's "the last frame does not stay" stays untrue, so it must be said where he
   reads (A3).
8. **Found-defects 1188** (`docs/found-defects.md:140`). "Fixed" is right for the half this change closes — a loss a compose meets:
   the picture is forgotten in that frame. Open after it: a loss at rest, row 1207. The texture is not left open by itself: at the
   first frame after that loss is noticed, the same branch forgets it. The limit goes into the row's words (A3).

**The three decisions the author asked about.** No test for the state on its way: the reason is true (above), and t3634 keeps the
asks — accepted. The debug env for the live scenario: one read in one place, the line in `CLAUDE.md`, the precedent of
`KT_METER_DEMO` (`CLAUDE.md:264`) — accepted. The loss not shown live: accepted with one line in the apply report — the look is one
code path and one style, the owner's rule that an item closes with a live scenario (`CLAUDE.md:402`) is met by the no-device
scenario for the look, and the loss itself is held by t4648 in the harness alone.

## Advisories

- **A1. One text in the centre.** D2 and task 2.2 (`design.md:80-106`, `tasks.md:38-41`) put the words at `shown.center()` under
  `!compose`. The sound device's wait is painted at the same centre on a Play while the device opens, whatever the video state
  (`app.rs:9047-9071`, `:3885-3887`): with no device and a slow sound device two grey texts stand on one another. **Fix:** the words
  are the last choice of that one chain — the device's wait first, the words otherwise (Loading never stands under `!compose`); one
  sentence in D2 and "the last else of the block" in 2.2.
- **A2. The live coverage is at its limit.** 80 untouched of 80 today. Two new probe names; the no-device scenario can aim at
  `preview.no_device` alone, for `preview.device_lost` never stands in the state it shows. Task 3.1 (`tasks.md:51-54`) names the
  first only: without a second aim the guard is red by one, and D7's "the declared limit does not move" (`design.md:221-222`) is
  false. **Fix:** in 3.1 the negative aim — `has_probe("preview.device_lost")`, absent there; the guard counts it
  (`live-coverage.py:63-72`).
- **A3. A device lost at rest** (`design.md:197-204`): the picture stays, with no words, until the person's first click. **Fix, in
  words:** row 1188 — "fixed for a loss a compose meets; at rest the picture stays until the next ask: row 1207"; the What's new
  line (`design.md:227-230`) — after "while you work", "a device lost while the program rests is said at your first click"; C29's
  check line (`docs/owner-checks.md:63`) at the close of the stage. And one line in D6 on the cure's shape: the callback calls a
  hook; the hook wakes and makes the next frame ask once.
- **A4. The no-device words are beyond the letter of C29** (point 4): say so in C29's check line.
- **A5. State 6** (`design.md:144-145`) names no scenario and no test, while the design's head (`:3-5`) says each state is one.
  **Fix:** "*Scenario:* the first; *Test:* t4648 — the handles are `None`."
- **A6. What's new line 12** (`docs/guide/whats-new.md:12`, the same month's section) ends "the place stays as it is" — with the new
  line under it the section says two things. **Fix:** "nothing is loaded and nothing is asked for; the place says why".
- **A7. Two nouns on one screen** at the first start of a machine with no device: the bell says "No video device…"
  (`en.toml:1126`), the place "No graphics device…" — the guide's noun (`docs/guide/whats-new.md:12`). A decision, not a defect;
  one noun for one thing would be cleaner, and in English the catalog's own is "video device".
- **A8. R.49 for the apply phase** (`CLAUDE.md:275`): the fake that answers `DeviceLost` stays in the test files (t4615's,
  `idle_tests.rs:2321-2329`); no `#[cfg(test)]` above `draw_preview` or `init_video_gpu` in `app.rs`.
- **A9. D1's lines run every frame under the branch** (`design.md:46-56`): give the buffer back once, when it is not empty — the
  composer keeps one spare (`src/libs/kt-engine/src/compose_queue.rs:126-128`), and an empty `Vec` each frame replaces it.

## Not verified — what the apply phase alone tells

- The words' widths and the elision (t4652); the five red runs; that the tests not changed stay green with a galley painted in every
  harness frame that has no executor (the design's rule for a red: the cause is found before an assertion moves).
- The detached window in the harness; the live scenario; the loss seen in a window — not planned (D7).
