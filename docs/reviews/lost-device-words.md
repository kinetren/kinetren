# Review: lost-device-words — the apply phase, bf2d66240c119906b3868b852f58df6152873779 (fx-graph's branch, on orch `297836b2`) — 2026-12-20

Reviewer: spec. Scope: one commit, 18 files, +748/−133 — `src/apps/kt-app/src/app.rs` (+49), the two test files (+196, +173), the five
catalogues, the live scenario `scripts/live/no_device_words.py`, found-defects 1188 and 1207, What's new, the change's design, proposal, tasks and
delta, the two main designs, kt-app `CLAUDE.md`. Read against my design verdict `6da4f133` (`docs/reviews/lost-device-words-design.md`, nine
advisories) and the owner's C29 (kkt-26.12.20 M4: "c29: написать"). A review by reading: no build, no test, no GUI. The author's turn ended
without its report, so its facts were read where they stand — the logs `ldw-*.log` under `fx-graph-24a283/src/target/fx-notes/`, the live run's
four screenshots under `src/target/live-out/no_device_words/` (three of them looked at). The author's tree is clean at the sha. Orch's tip moved
while I read — `02208dbc`, then `8a0640c2` (one document, on no file of this commit); a trial merge into `8a0640c2` is clean (tree `72956926`).

**Verdict: merge-ok bf2d66240c119906b3868b852f58df6152873779.** No finding. The `!compose` branch forgets the picture once and safely by reading;
the words are the last choice of the centre's one chain; every one of the eight states is a scenario with a test or its reason; the five new tests are
red on the old product lines for the reasons the design names and green after; no old test is touched; the nine advisories are taken where each was
asked. Four advisories, all words or a test's printout — none is a reason to stop a run, and none holds the archive (task 5.5).

## Verified by reading

- **The product — three places in `app.rs`, nothing else.** (1) `init_video_gpu` reads `KT_VIDEO_DEVICE` once, before the build: `none` — the bell's
  `msg.video_device_missing` with the switch's name as its reason, and no engine (`:948-954`); no other read exists in `src/` (by grep), and without the
  switch the line is not taken. (2) The `!compose` branch (`:8775-8795`): `texture`, `glow_texture`, `preview_display`, `preview_on_display`, the bytes and
  the key — forgotten in that order (`:8786-8794`). `PreviewDisplay`'s `Drop` frees the display's two registrations under the renderer's write lock
  (`src/apps/kt-app/src/preview_display.rs:66-73`), once: the field is `None` after it, and every later frame the same lines are no-ops — a repeated loss
  and a loss before the first frame (nothing held) cannot panic by reading. The bytes go back only when they are there: `give_back` REPLACES the
  composer's one spare (`src/libs/kt-engine/src/compose_queue.rs:126-128`), so an empty `Vec` each frame would cost it — A9 is taken (`:8790-8793`).
  With the key `None` both doors answer `None` by themselves (`:9398-9403`, `:9430-9435`) and `sync_preview_filter` returns at the key (`:9419`): the
  docked place, the detached window, the glow under the panels and the geometry dump need no line of their own. (3) The words are the last `else` of the
  centre's block (`:9065-9114`): `if show_overlay || device_wait { the sound device's wait > the catch-up > Loading } else if !compose && shown.is_positive()
  { the words }`. `Poisoned` — `preview.device_lost`; otherwise `preview.no_device` (`:9096-9101`); `widgets::elide_galley` at `shown.width() - 48`, one
  row; the probe is the text's own rect.
- **A1 taken, and no flicker with Loading.** Under `!compose` the branch sets `incomplete_since = None` before the paint (`:8797-8800`), so `show_overlay`
  is false there: Loading never alternates with the words. A device on its way makes `compose` true (`gpu_building`, `:8640`): the words' arm is not reached.
  A Play's wait for the sound device is the first branch, with its scrim; the words stand again when it ends — t4649's second scene.
- **"Until a restart" is true.** In the product the video executor is set in `init_video_gpu` alone (`:1007`), which runs once per app (`:13307-13331`);
  `build_player` is called by the two constructors only. A new executor — a restart — clears the poisoning and moves the epoch
  (`src/libs/kt-engine/src/player.rs:1525-1541`); nothing else does.
- **The tests — what each asserts.** t4648 (`src/apps/kt-app/src/layout_tests.rs:21637-21716`): a picture is shown, the executor answers `DeviceLost`,
  the key dropped → the backend `Poisoned`; both doors and every handle `None`, the bytes empty, the key `None`; nothing asked, nothing loading; the words
  at the canvas's centre in one row; no Loading text; no image shape in the place; the notice once; after an edit the same words and still nothing. It skips
  through `no_device()` (`:21638-21640`), which prints its reason and panics under `KT_REQUIRE_GPU=1`. t4649 (`src/apps/kt-app/src/idle_tests.rs:2380-2424`):
  no executor — nothing asked, no picture, the words inside the canvas, one row, centred within 4 px; the sound device's wait said first, the words not
  standing on it; back when the wait ends. t4650 (`:2429-2494`): a device stands — the next frame asks, the words go, the picture lands, no words over
  it; lost — the picture gone, the words of a loss; it stands again — the same. t4651 (`:2499-2565`): in both states a rest past an hour with no edit, the
  autosave's clock after one, the notice once, its line's end the one frame after a loss. t4652 (`layout_tests.rs:21722-21797`): five languages — whole at
  the default size, inside the canvas, centred; 640 × 640 and a portrait project: one row, elided exactly when the whole text is wider than the canvas
  less 48 px. Every wait for what must happen is bounded by `kt_time::test_deadline()` (`step_until`); every walked test carries its PATH.
- **Red by construction, green after.** `ldw-red-final.log`: 5 run, 0 passed, 5 failed, each with the old lines' own behaviour — t4649 "a picture is
  held with no video device" (`idle_tests.rs:2394`), t4648 "the picture shown before the loss stays on screen" (`layout_tests.rs:21669`), t4650, t4651,
  t4652 "the place does not say…". `ldw-green-final.log`: 5 passed. The whole crate (`ldw-ktapp-whole.log`): 965 run, 965 passed, 3 skipped — by count
  kt-app holds 968 `#[test]` and 3 `#[ignore]`. The two test files are pure additions (196/0 and 173/0): t4615, t185, t3819, t2533, t3634 and the six
  idle tests are not touched.
- **R.49 and t933.** The diff adds no `cfg(test)` line to `app.rs`; its first column-0 `#[cfg(test)]` stands at `:14338`, below `draw_preview` and
  `init_video_gpu`. The live scenario holds no Cyrillic (by grep); t933 is green in the whole run.
- **The words.** `[preview]` with `device_lost` and `no_device` at the same place in the five catalogues (`en.toml:2650-2652`); by script: 38–67
  characters, no placeholder, no ASCII comma, semicolon or question mark in the Arabic; the noun is the catalogue's own, "video device" — A7. The cause
  stands before the dash in all five, so an elided line keeps it: the third screenshot reads "No video device — the picture and the…". t3759's deny-list
  and the glyph check are green in the whole run.
- **The live scenario** (`src/scripts/live/no_device_words.py`): the neighbours' form (`OWN_PROCESS`, `main(out)`, `Live(…, own_process=True)`,
  `app.step` first "open", `app.done()`); a PATH of three steps (`:11-15`), a step's words for each; the negative aim at `preview.device_lost` (`:47`) —
  A2; no pixel read of its own, no bare window call, so kt-cli's t3271 and t3238 are met by reading (the author ran kt-app alone). `live-check.sh` finds
  scenarios by `ls *.py`, so it is in the whole run by itself. `ldw-live.log`: 1 of 1 green, 7.3 s; the screenshots 01–04 are there, 10:20 — seen: the
  words whole in the place, cut inside the frame at 640 × 640, the same words in the detached window.
- **By script, in exports** of the tip and of the merged tree: `openspec validate --all --strict` 79 of 79 and 77 of 77; the four index guards rc 0 in
  both; the live coverage 623 places, 543 touched, 80 never touched of 80 — the limit not moved.

## The eight states against the design

The delta is `openspec/changes/lost-device-words/specs/ui-timeline/spec.md`; its lines are `spec.md:` below.

| State (D3) | Scenario of the delta | Test |
|---|---|---|
| 1 a device lost mid-session | "A device lost in the middle of a session" (`spec.md:60-64`) | t4648; t185, t3819 count the notice |
| 2 no video device at all | "No video device at all" (`:66-70`) | t4649 |
| 3 a device on its way | "A device on its way" (`:78-82`) | none of the harness, with its reason; t3634 holds the ask |
| 4 a device that stands again | "A device that stands again" (`:84-88`) | t4650; t4615's third scene |
| 5 rest | "Rest after the words" (`:90-94`) | t4651 |
| 6 the texture forgotten | state 1's second clause (A5 taken) | t4648's handles |
| 7 the place | "The words at any size, in every language" (`:96-100`) | t4652; live |
| 8 the sound device's wait first (A1) | "No device, and a Play waiting for the sound device" (`:72-76`) | t4649, its second scene |

The MODIFIED requirement keeps its three scenarios (`:22-38`). The nine advisories: A1 `app.rs:9089` and the scenario; A2 the negative aim; A3 row
1188's last cells and row 1207 (`docs/found-defects.md:140`, `:554`), What's new's last sentence (`docs/guide/whats-new.md:13`), C29; A4 the
proposal and D2; A5 D3's state 6; A6 `whats-new.md:12`; A7 the noun; A8 no `cfg(test)` in `app.rs`; A9 `app.rs:8790-8793`. D1 carries "the mode is not
switched off" (`design.md:74`).

## The brief's ten points

1. The eight states — the table above: each a scenario with a test or its reason.
2. A1 — taken; no flicker: Loading's flag is `None` under the branch, and a device on its way is `compose`.
3. The texture — the `Drop` runs once, the bytes go back once, a repeated or early loss is a no-op (above). **Not run by any test:** the `Drop` of the
   display's registration — the harness has no `RenderState`; only a live loss would run it.
4. The tests — above. One printout is missing (A1 below).
5. R.49 and t933 — clean.
6. The words — above.
7. `KT_VIDEO_DEVICE=none` — one read in one place (`app.rs:951`); without it nothing changes; the line in "Debug env" (`src/apps/kt-app/CLAUDE.md:266`).
8. Rows 1188 and 1207, What's new (`:12-13`), C29 (`docs/owner-checks.md:64` on orch): all say that a loss at rest keeps the last picture until the
   first ask. C29's first sentence keeps the question's noun ("graphics device"); the screen's words are the catalogue's — «Видеоустройство потеряно —
   картинки не будет до перезапуска». Not of this sha; one line for the orchestrator: quote the screen's Russian in the row, as C31 quotes its own.
9. The live scenario — above.
10. For master — the last section.

## The UI checklist, by the code's places

1, 8, 15, 18, 19, 22, 23, 25, 27, 36–42 — nothing to touch: no control, no window, no field, no key, no menu item is added. 2 — the words stand in a
Play too, the sound device's wait first (t4649). 3, 7 — one row inside the canvas, cut by the one helper `widgets::elide_galley` (its other users:
`bin_panel.rs:1335`, `prefs_window.rs:289`); never wrapped (t4652: `rows == 1`). 6 — the width is bounded: the canvas less 48 px. 9, 13 — no label and
no strip: the words stand where Loading does. 10 — not a hint and not a pop-up: the place's own text for a state. 11 — the dash and the ellipsis are
glyphs the catalogues already use (the glyph check green). 12 — nothing runs and nothing wakes (t4651). 14 — the words go and come with the state
(t4650). 16, 17 — the docked place and the detached window say the same (the fourth screenshot). 20 — the words do not come back once a device stands.
21 — "video device". 24 — one helper, one style; the test fake is copied (A3). 26 — seven scenarios, seven PATHs; four screenshots. 28 — the way out is
said: "until a restart". 29, 30 — the words inside the frame at the smallest window; the detached window the same. 32 — bounded as 6. 33, 34, 35 — the
place says what the person cannot see and why it stands still; the cause is the head of the line. 43 — the owner's answer was of a loss; the change
takes the class and names the wider case (A4).

## Advisories

- **A1. t4650 returns without a device and says nothing** (`src/apps/kt-app/src/idle_tests.rs:2453`): with no device the half that needs one — the picture
  landing, the loss, the picture again — is skipped in silence, and `KT_REQUIRE_GPU=1` changes nothing there. The design (`design.md:160`), the delta
  (`spec.md:88`) and the tasks say it returns; the test is mute, and a wine run would count it passed on its first assertion. t4615's third scene does the
  same (`:2364`). **Fix:** an `else` that prints the reason and asserts under `KT_REQUIRE_GPU=1`, in both tests — as `no_device()` does for t4648.
- **A2. Task 5.4 is ticked, and its deliverable has not come** (`openspec/changes/lost-device-words/tasks.md:109`): the report with the checklist by
  number. The tick stands ahead of its report. **Fix:** the report from the author's notes, or the tick out until it comes. The walk above stands in its
  place for this review.
- **A3. The fake that answers `DeviceLost` is written three times more** (`idle_tests.rs:2438`, `:2508`; `layout_tests.rs:21643`): with t4615's and the two
  older ones, six copies of one struct in kt-app's tests. **Fix, at the next touch of these files:** one `pub(crate)` fake, six calls.
- **A4. A comment says "the picture held"** (`src/apps/kt-app/src/app.rs:8798`): "no scrim and no clock stand over the empty place or the picture held —
  the panel's line and the notice say why". Since this change nothing is held under the branch, and the place says why itself. **Fix:** "over the empty
  place — which says why itself; the panel's line and the notice say it too".

## Not verified — what a run alone tells (for the stage's report)

- **A loss seen in a window.** No live scenario can make one; t4648 holds it in the harness, on the bytes path. The `Drop` of the display's registration
  (`preview_display.rs:66-73`) under a real loss is run by no test.
- **The state "a device on its way".** One expression, read; no test sets `gpu_building`.
- **A card, and wine.** Everything ran on this host's llvmpipe. Under wine nothing of this change ran; there t4648 skips and t4650's second half returns
  (A1), so a wine "passed" of the five says less than it seems.
- **kt-cli's guards that read the live scripts** (t3271, t3238) were not run by the author — met by reading; the finish run tells.
- **The detached preview in the harness:** no test; the fourth screenshot alone.
- **A device lost at rest:** row 1207, open — the one case where the owner's "the last frame does not stay" is not yet true.

## Re-check: 71462631ff94614add8414ccd89e8c9b23390fbc — A1 and A4 taken, the change archived (fx-graph's `lost-device-words-advisories`, on orch `96b44bb4`) — 2026-12-20

**merge-ok 71462631ff94614add8414ccd89e8c9b23390fbc.** Ten files, +124/−22: the two `else` clauses in `idle_tests.rs`, one comment, the change under
`openspec/changes/archive/2026-12-20-lost-device-words/`, the main spec of `ui-timeline` and its design, row 1188's Where. A trial merge into orch
`076ab53b` (the tip now) is clean: tree `c8622c1e`.

- **A1 is taken, by the code.** t4615's third scene (`src/apps/kt-app/src/idle_tests.rs:2363-2371`) and t4650's half with a picture (`:2494-2499`): each
  `if let Some(engine) = kt_gpu::offline_engine() { … }` has an `else` that asserts first — `KT_REQUIRE_GPU` not `1` — and then prints what did not run:
  `no_device()`'s form (`src/apps/kt-app/src/layout_tests.rs:24-27`). t4615's three lines of the `if` and every assertion before them are as they were;
  the `else` only adds. The author's logs say the same in runs: with a device 6 of 6 (`ldw-adv-run.log`); with the Vulkan devices hidden both pass and
  print their line; under `KT_REQUIRE_GPU=1` both fail on the assert's message (`ldw-adv-nodevice.log`, rc 100). The delta's TEST line of t4650, the
  design's state 4 and the proposal say the new truth; the design's "no scene of it changes" became "no assertion of it changes".
- **A4 is taken** (`src/apps/kt-app/src/app.rs:8799`): "over the empty place — which says why itself; the panel's line and the notice say it too".
- **A2 is answered:** the walk of the checklist by number came with the author's report (task 7.2).
- **The archive is right, by script.** The archived delta EQUAL to the main spec for both requirements, in exports of the tip and of the merged tree: the
  MODIFIED one in place (`openspec/specs/ui-timeline/spec.md:1883`; its old sentence "A picture shown before the loss stays as it was held" gone; the next
  requirement at `:1918`, as it was), the ADDED one at the file's end (`:2492-2550`; seven scenarios, seven PATHs). The spec's headings: 79 requirements
  before, 80 after, none gone; 263 scenarios before, 270 after. The diff's three hunks are that block and the file's end. `openspec validate --all
  --strict` 76 of 76 and `--specs --strict` 22 of 22; the four index guards rc 0 — in both trees. The change's folder is out of `openspec/changes/`.
- **Row 1188's Where** names the archive (`docs/found-defects.md:140`).
- **Nothing else is touched**: the stat is the ten files.

**One advisory.** **A5. An open task inside an archived change** (`openspec/changes/archive/2026-12-20-lost-device-words/tasks.md:137-140`): A3 — one fake
for the six executors that answer `DeviceLost` — is left unticked there, to be taken at the next touch of the test files. An archived tasks file is not
where the next reader looks, and `docs/found-defects.md` is the one list of what was seen and not fixed. **Fix:** a clause in row 1207, whose change adds
its loss scene to those files — or a row from 1208: "six copies of the test's executor answering `DeviceLost`; one `pub(crate)` at the next touch (the
archived task 7.3)".
