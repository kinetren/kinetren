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

## Re-check: the cure of the two reds under wine (found-defects 1209) — read by the orchestrator's trial commit a824547fb1e9bd8e3d55511595e0a8ca88486b2d ("not to be merged"), from orch `2d65d36f` — 2026-12-20 17:55

**The content is merge-ok: three files, +19/−6.** The author's commit takes this verdict when its diff against `a824547f` under `src/` is empty — at
17:42 the author's working tree is — and row 1209 carries what the end of this section lists. Lines below are the trial commit's.

**What was red, and its class.** Stage 29's first finish run (orch `2d65d36f`, 12:33–14:31, `/tmp/kt-handover/finish-s29-run1.log`): the workshop, live
and the FFmpeg 9 job green; Windows under wine red by two tests of this change — t4649 (`idle_tests.rs:2400`, 0.6 s) and t4652 (`layout_tests.rs:37`,
600 s to the deadline). The class is the tests' MEASURE on a machine where no picture ever stood. `KtApp::preview_img_rect` has one write, inside the
block that draws a picture (`src/apps/kt-app/src/app.rs:8991`), and is `Rect::NOTHING` from the constructors (`:1302`, `:1723`); no `cfg` stands in
`app.rs:8600-9120`. The canvas is laid out every frame (`img_rect`, `:8883`) and the words stand at the centre of `img_rect ∩ rect` (`:9010`) — the
red run itself shows them painted, `[[613.5 245.0] - [988.5 263.0]]`, one row. t4649's `shown` read the field (with a device: the stale rect of a
picture from `rest_harness()`'s first frames stood in for the canvas); t4652's ground `canvas_on` waited for the field before it removed the executor,
and had no door. The wine container and a Linux host with the Vulkan hidden are one machine here: fx-graph's `ldww-red-nodev.log` — the old tests
on the old product, Linux, no device — has the same two reds with the same words and numbers (t4649 0.08 s, t4652 600.0 s). Before that run the two
tests had never run without a device on Linux: the change's own no-device log (`ldw-adv-nodevice.log`) held t4615 and t4650 alone. No product code
reads the field — the one reader outside the test files is `src/apps/kt-app/src/maskctl.rs:764`, under `#[cfg(test)]` — so a person without a video
device sees the words: by the code and by the harness, not by a run in a real window.

**The cure, by place.**
- **`canvas_shown`** (`src/apps/kt-app/src/layout_tests.rs:31-38`): `field_probe::rect_of("preview.picture")`, cut by `preview_rect`. The product
  notes `preview.picture` at `app.rs:8885` on every frame in which the preview's place is drawn — before any condition on the picture — and the note
  reaches a test's map before the dump's switch (`src/apps/kt-app/src/widgets.rs:1250-1259`: the `cfg(test)` insert stands above `if !on()`), so it
  is there without `KT_GEOM_DUMP` and without a device. It is what the live scenario of these words already measures by
  (`src/scripts/live/no_device_words.py:32`, `:64`). With a picture the note and the field are one number: `:8883` feeds both `:8885` and `:8991`.
- **The three tests** — t4649 (`idle_tests.rs:2392-2394`), t4648 (`layout_tests.rs:21684`), t4652 (`:21762`, `:21767`): the same assertions, measured
  by the canvas the words are placed in. None weakens: the words inside the canvas, one row, within 4 px of its centre; cut exactly when wider than
  the canvas less its margin; t4648's "no image painted", the notice once, the words after an edit — unchanged.
- **The reset** (`app.rs:8798-8800`): under `!compose`, after `preview_key = None`, `preview_img_rect = Rect::NOTHING`. A person's program does not
  change: nothing outside `cfg(test)` reads the field — not the detached window, not the glow (its rect is the local `img_rect`, inside `if let
  Some(tex_id) = self.preview_texture_id()`, `:8890-8903`, and under `!compose` there is no texture), not the geometry dump (its notes are the local
  rects; `preview.frame` is noted only with a picture, `:8993`). So `NOTHING` can make nothing worse there: the field stops answering where a picture
  that is gone stood.

**The runs, read.** Red: the finish run's log (wine) and `ldww-red-nodev.log` (Linux, no device). The reset shown to act: `ldww-red-oldtests-newproduct.log`
— the three tests with their OLD measure against the reset, with a device: all three red at the field. Green, the author's: `ldww-green-dev.log` 5 of
5; `ldww-green-nodev.log` 5 of 5; `ldww-nodev-require.log` — under `KT_REQUIRE_GPU=1` without a device t4649, t4651 and t4652 pass (they need none)
and t4615's third scene, t4650's halves and t4648 fail with the flag's words; `ldww-ktapp-whole.log` — the whole of kt-app on Linux with a device:
967 run, 967 passed, 3 skipped (970 by count). The orchestrator's wine stand on `a824547f` (17:34–17:37, `--no-capture`, t4648–t4652): 5 of 5 —
t4649 3.5 s, t4652 0.66 s; t4648 and t4650 by the halves that do not run there, each with its printed reason.

**For the stage's merge — the jobs, not the whole run.** What differs between the first run's tree and the final tree reaches kt-app alone: one product
line no product code reads, and two test files. No crate depends on kt-app (no `Cargo.toml` names it but its own and the workspace's list), and the
FFmpeg 9 job runs `-p kt-ffmpeg -p kt-media -p kt-engine -p kt-cli` (`src/scripts/ffmpeg-test.sh:56`). Enough for the master merge, then: the Windows
job wholly on the final tree; kt-app wholly on Linux on it (with a device — made: 967 of 967 on this content — and the five without); the live scenario
`no_device_words` on it; the guards of `finish.sh` on it (documents change, and only its guards make a run red); the stage's version by `git describe`
of the final tree. What then stands by reading and not by a run — the other live scenarios and the other crates' tests, whose sources are those of the
first run — the stage's report says so. A whole `finish.sh` on the final tree is the letter of `docs/orchestrator.md:35-42` ("on the merged tree when the
stage's last change is merged"); it wants room first: the first run's test build took 37 GB in 25 minutes, and the disk stands at 76 GB with the floor
at 60.

**Advisories.**
- **A6. The reset is held by no test in the final tree.** All three readers of the field in the no-picture state now measure by the note: take the line
  out and every test stays green. **Fix, one line in t4648 beside its neighbours** (`layout_tests.rs:21679-21681`): `assert!(app.preview_img_rect ==
  egui::Rect::NOTHING, "the rect of the picture is kept after the loss")` — red without the line (the lost picture's rect stands), green with. Or, if
  the line is left as it is, a sentence in row 1209 that it is tested by nothing.
- **A7. "THIS frame"** (`layout_tests.rs:31`): the note is the last one taken (`widgets.rs:1274`, "last noted"), kept across frames and cleared by
  nothing but a test's `clear_seen` — true while the preview's place is drawn every frame, as in these three tests. **Fix:** "as the product laid it out
  in the last frame the place was drawn".
- An observation, no fix asked: t4652's ground no longer waits for a picture, so on a machine with a device its scene may be "no picture ever" too; the
  passage from a picture to the words is t4648's (`:21651`, "a picture came") and t4649's with a device.

**What row 1209 is to say, for the author's sha:** the class (the tests' measure; the field is the picture's rect, written only with a picture; the wine
container and a Linux host without a device are one machine); the two reds of the first run with the log's words; the cure in its three places; the runs
above; what stays unverified under wine after it — t4648 (a picture before the loss), t4650's halves, t4615's third scene, a loss in a real window, a
card.

**Read on the way, no verdict yet (17:52): the author's commit `71ad3c16473d4ec9f2629fb95954c9f781b43ebe` stands on `lost-device-words-wine`** (17:50, from
orch `2d65d36f`): four files, +20/−6 — the trial commit's three files with no line of difference under `src/`, and row 1209
(`docs/found-defects.md:563`; six cells, as its neighbours 1188 and 1207). The row's figures are the logs': the Summary line, both messages with the
log's lines, the 375 px, the three runs. For its sha, three things: the class cell opens "the STAND, in the tests' measure — not the product" — it is
the tests' measure and not the stand, as that cell itself says three sentences later ("Reproduced on the host without wine"); the Verdict cell's "Under
wine: owed — the orchestrator's run on the sha" may name the stand already made on the trial commit, 5 of 5; and the row says neither that the reset
is tested by nothing (A6) nor what stays unverified under wine after the cure — t4648, t4650's halves, t4615's third scene.

**Verdict for the author's sha — merge-ok 71ad3c16473d4ec9f2629fb95954c9f781b43ebe (17:57).** The sha is the tree read above: its three files of code are
the trial commit's, with no line of difference under `src/`, and row 1209 stands at `docs/found-defects.md:563` (six cells, as 1188 and 1207). The
commit message's figures are the author's logs': `ldww-final-nodev.log` — 6 run, 6 passed (t4649 0.046 s, t4652 0.218 s; the three device-needing
halves print their lines); `ldww-final-nodev-require.log` — under `KT_REQUIRE_GPU=1` three pass and the three doors fail by their assert;
`ldww-wincheck.log` — rc 0, no rustc warning; `ldww-check.log` — rc 0; `ldww-clippy.log` — kt-app 8 in the product and 20 in the tests, rc 0. By
script on the merged tree (a trial merge into orch `2d65d36f`, tree `7778965f` — the tree of the orchestrator's merge commit `28d1f320`): in a full
export `openspec validate --all --strict` 76 of 76 and the four guards rc 0. Nothing of the author's text report is needed for this verdict.

**Advisories for this sha.**
- **A6. The reset is held by no test** — as above: one assertion in t4648 (`layout_tests.rs:21679-21681`), or a sentence in row 1209.
- **A7. "THIS frame"** (`layout_tests.rs:31`) — as above.
- **A8. Row 1209's words** (`docs/found-defects.md:563`). Its class cell opens "the STAND, in the tests' measure — not the product": it is the tests'
  measure and not the stand — the cell itself says "Reproduced on the host without wine". **Fix:** "the TESTS' measure — not the stand, not the
  product: the wine container and a host without a device are one machine". Its Verdict cell's "Under wine: owed — the orchestrator's run on the
  sha" may name the stand made on the trial commit (5 of 5, `ldw-probe-a824547f.log`) and, once green, the whole Windows job on `7778965f`. And the
  row does not say what stays unverified under wine after the cure — t4648 (a picture before the loss), t4650's halves, t4615's third scene: one
  clause.

Read on the way, no verdict: the branch moved to `0d28b6b0` (17:54) — row 1209 names the fix's commit; one row of documents and nothing else.

## Re-check: 4e28ef4aed0fda451c84ca2548ec3407daebb3ef — A6–A8 taken, found-defects 1210 fixed, row 1211 written (fx-graph's `lost-device-words-advisories-2`, from orch `967d1ff9`) — 2026-12-21 07:20

**Verdict: merge-ok 4e28ef4aed0fda451c84ca2548ec3407daebb3ef.** No finding. Five advisories, words and numbers: a place cell the commit itself moved,
a line number, one sentence of the walk that is not true of t290, two figures of row 1211, and the width of the walk.

One commit over orch `967d1ff9`; three files, +16/−5 (`docs/found-defects.md`, `layout_tests.rs`, `cli.rs`). The trial merge into orch `1a024cbd` is
clean (tree `b99fd2d2`) and its net change is these three files. In a full export of that tree: `openspec validate --all --strict` 76 of 76; the four
index guards rc 0. Rows 1209–1211 stand in order at `docs/found-defects.md:567-569`. A review by reading: no build, no test; the author's logs under
`fx-graph-24a283/src/target/fx-notes/ldwa2-*` and the orchestrator's stand's log were read.

**A6 — taken.** `src/apps/kt-app/src/layout_tests.rs:21681`, in t4648's row of assertions after the loss:
`assert!(app.preview_img_rect == egui::Rect::NOTHING, "the rect of the picture is kept after the loss")`. The reset it holds is `app.rs:8800`. By
the author's logs: without the line (the patch of `71ad3c16` taken out, `ldwa2-app-reset.p`) one run, 0 passed, that message at `:21681:5`
(`ldwa2-t4648-red.log`); with it t4648, t4649 and t4652 3 of 3 (`ldwa2-t4648-green.log`).

**A7 — taken.** `layout_tests.rs:31-33`: "as the product laid it out in the last frame the place was drawn".

**A8 — taken.** Row 1209's class cell opens "the TESTS' measure — not the stand, not the product: the wine container and a host without a device are
one machine". Its Verdict cell says the reset was tested by nothing until A6, and what the stand gave — 5 of 5 on `a824547f`
(`ldw-probe-a824547f.log`: `5 tests run: 5 passed`), the whole job on the final tree 2840 of 2840 (`s29-win2-28d1f320.log`); both read again
here — and names what stays unverified under wine: t4648, t4650's halves, t4615's third scene.

**Row 1210 — fixed, and the fix holds by reading.** t727 (`src/apps/kt-cli/tests/cli.rs:488-505`) clears its folder before its scene (`:493`), asks
`demo` with `--force` (`:496`; the flag is read at `src/apps/kt-cli/src/main.rs:1731`) and takes the folder away at its end (`:504`). t151, t290,
t3722 and t3374 took the clearing line (`:69`, `:167`, `:1925`, `:1982`) and keep the removals they had (`:151`, `:1974`, `:1997`; t290's stands on
its no-device door alone, `:279-283` — A11). My own walk of `cli.rs` agrees with the row's class cell as to its count: 14 tests call `demo` on a
folder named by the number of the process — six clear before the scene (t387, t388, t389, t829, t831, t4355), three force and remove at the end
(t740b, t746, t748b), four cleared nothing and were the row's "remove at the end" (t151, t290, t3722, t3374), and t727. The three families that
stand in the stand's Temp after each green job return by a door ahead of their removal: t947 (`:1211-1213`, `:1225`; removal `:1234`), t3821
(`:1896-1897`, `:1901`, `:1910`, `:1912`; removal `:1915`), t4355 (`:2101-2102`; removal `:2139`) — and since 12-17 the stand's Temp holds only
their folders, one set a job (the one set of 12-09 holds four families more, from before their doors); no `kt-cli-t727-*` is newer than 12-20 18:06.

The author's numbers, read in the logs: the whole of kt-cli 122 of 122, 1 skipped, 340.5 s (`ldwa2-ktcli-whole.log`); the five touched tests 5 of 5
(`ldwa2-ktcli-5.log`); clippy's lines none in the touched ones (kt-app 8 and 20, kt-cli 5, 4 and 4, as on orch); `windows-test.sh --check` rc 0
with no rustc warning (its four lines are the build script's i18n notes); `cargo check --workspace --all-targets` rc 0; the whole of kt-app 967 of
967, 3 skipped, 218.8 s (`ldwa2-ktapp-whole3.log`) — with `DISPLAY` empty, as row 1211 says. Nine `kt-cli-t727-*` stand in this host's `/tmp`, as the
row says.

**The orchestrator's stand on this sha** (`ldwa2-t727b-4e28ef4a.log`, 07:10–07:13): `kt-cli::cli t727_probe_reports_conform_geometry` PASS in
5.951 s, 1 of 1 (leaky), exit 0; no new `kt-cli-t727-*` in the stand's Temp. The first run of the morning (`ldwa2-t727-4e28ef4a.log`, 06:43–07:07)
selected nothing — `Starting 0 tests across 330 binaries`, exit 4: the row's filter reached the tool without `-E`. Only t727 of the row's five ran
under wine; the other four clear first and remove at the end, and need no stand for it by reading.

**Row 1211 — read.** A row of what was found and fixed by nobody; its two places in the code are as cited (`app.rs:1042-1045` — the harness gives
the player `kt_gpu::offline_engine()`; `kt-gpu/src/lib.rs:197-199` — `GpuContext::new_headless()`); its A/B is in the logs (`fx-x-A.log`: SIGTERM at
39.466 s with `DISPLAY=:0`; `fx-x-B.log`: PASS in 1.453 s with `DISPLAY` empty). Its figures of the stood run are not (A12). The cure it names is a
decision of the orchestrator's: `DISPLAY` cleared for the tests by `heavy.sh`, or a headless instance that opens no display.

## Advisories

- **A9. Row 1210's place cell still says `cli.rs:486-498`** (`docs/found-defects.md:568`): the commit moved the test by its own four lines above it.
  **Fix:** `cli.rs:488-505`.
- **A10. Row 1210's class cell: "t3821 through `showcase_sources`, `:697`".** The helper begins at `:685`; its folder and its clearing are at
  `:701-702`. **Fix:** the number.
- **A11. Row 1210's class cell counts t290 among "four remove at the end but do not clear first".** t290 removes its folder only where no video
  device stands (`cli.rs:279-283`); on a machine with a device it ends at `:296` and leaves `kt-cli-t290-<pid>` in `/tmp` — four of 12-20 stand there
  now. The clearing line it took cures the red of a repeated number; the litter stays. **Fix, in the row's words:** "three remove
  at the end, t290 by its door alone — it leaves its folder where a device stands"; and one removal at t290's end at the next touch of the file.
- **A12. Row 1211's figures of the stood run — "44 of 967 in 6.5 minutes, 54 tests past 360 s" — are not what the logs say.**
  `ldwa2-ktapp-whole.log` (20:02:57, `DISPLAY` set): 782 passed, 18 standing at the signal after 133–146 s, 167 not run, rc 124 at 20:12:27.
  `ldwa2-ktapp-whole2.log` (20:13:18): 44 passed of 967; nextest's own lines name 9 tests past 360 s and 18 at the signal after 640 s; 914 not
  run; the run ended 20:24:06. **Fix:** "44 of 967 passed in 640 s, 9 tests past 360 s, 18 standing at the signal" — and it is the second of two
  runs that stood.
- **A13. The width of the walk.** The class cell accounts for the 14 tests that call `demo` and names the three families that stood in the stand.
  Eight more tests of `cli.rs` make a folder named by the number of the process and call no `demo` — t307, t849, t964, t3810, t1603, t2086, t2808,
  t4368: t4368 clears first (`:2009`); the other seven remove at the end and do not clear (t727's shape after a killed run, if ever their command
  refuses what stands). And the row's first text said "to walk over kt-cli's tests"; the walk is over `cli.rs`. **Fix, one clause:** the eight
  looked at and said, or "not walked: kt-cli's other test files".
