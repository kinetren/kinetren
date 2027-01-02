# Design: lost-device-words

> fx-graph, 2026-12-20. Propose phase: every line number below was read in the tree at orch `d5eb26c1`. The eight
> states of the brief are D3 — each is a scenario of the delta, and each has a test or the reason it has none.
> Apply phase (the same day): built and run; the design review's advisories A1–A9
> (`docs/reviews/lost-device-words-design.md`) are taken here — A1 in D2 and D3 (state 7), A3 in D6 and D8, A4 in
> D2, A5 in D3 (state 6), A7 in D2 (one noun), A9 in D1. The line numbers are those of the tree at orch `d5eb26c1`;
> the apply phase moved some of them in `app.rs`. The numbers of the runs are in tasks.md.
> The review of the apply (`docs/reviews/lost-device-words.md`): merge-ok, four advisories — A1 and A4 are taken in
> the commit that archives the change (A3's one fake is left for the next touch of the test files; A2 is the walk
> of the checklist in that commit's report).

## Context

**One branch for "no picture can come".** `draw_preview` (`src/apps/kt-app/src/app.rs:8557`) decides once a frame
whether a picture can be composed at all: `let compose = self.player.video_executor_ready() ||
self.gpu_building.is_some();` (`:8633`). The other case is one branch, `if !compose` (`:8768–8777`), written by
found-defects 1188: nothing is asked (`preview_asked = None`), an incomplete key is dropped, the place counts as
complete, and Loading's clock is stopped (`incomplete_since = None`, `:8779–8782`) — no scrim.

**Which of the two states it is**, `Player::video_backend()` (`src/libs/kt-engine/src/player.rs:1576`) says:
- `Poisoned { info, reason }` — an executor stands and a compose poisoned it (`:2203`: an error other than
  `TooLarge` and `Unsupported`);
- `Missing` — no executor;
- `Gpu(info)` — ready.
`video_executor_ready()` (`:1556`) is `poisoned.is_none() && exec.is_some()`. Nothing is added to kt-engine.

**The picture is three things**, and every reader goes through two doors:
- the bytes' texture: `KtApp::texture`, `glow_texture` (`egui::TextureHandle`s);
- the display's registration: `preview_display: Option<PreviewDisplay>` (`src/apps/kt-app/src/preview_display.rs`) —
  two native textures of the engine's target, freed in its `Drop` (`:66–72`);
- the bytes of the last frame: `preview_buf`, and the key `preview_key`.
The doors: `preview_texture_id()` (`app.rs:9355`) and `preview_glow_id()` (`:9387`). Their readers: the picture in
the place (`:8866`, the glow `:8871`), the glow under the panels (`:2769`), the geometry dump
(`src/apps/kt-app/src/timeline.rs:1520–1524`). The detached preview is the same `draw_preview` in another viewport
(`app.rs:2355–2378`).

**In the product the engine is built once per window.** `init_video_gpu` runs while `sw_render` is none
(`app.rs:13264–13288`); `take_video_gpu` (`:983`) hands it to the player. A lost device is not built again: the
notice's "until a restart" is true. An executor stands again through `Player::set_video_gpu` (`player.rs:1525`: the
poisoning cleared, the epoch moved) — the harness's way (t4615's third scene), and any future rebuild's.

**Where Loading is written.** `shown = img_rect.intersect(rect)` (`:8986`) — the canvas of the project inside the
place; the text at `shown.center()`, `FontId::proportional(16.0)`, grey 230, over a scrim (`:9050–9067`). The
catch-up text and the sound device's wait are written "where Loading is, in its place and style" — the owner's own
rule for texts of this place (kkt-26.11.10b K2: "write in the same place where loading").

## D1. The picture is forgotten, not hidden (states 1, 2, 6)

In the `!compose` branch, besides what 1188 wrote:

```rust
// lost-device-words (the owner's C29; found-defects 1188): the place holds no picture while none can come —
// the last frame does not stay, and every door of the picture answers none without a second thought
self.texture = None;
self.glow_texture = None;
self.preview_display = None; // its Drop frees the display's two registrations
self.preview_on_display = false;
if !self.preview_buf.is_empty() {
    let old = std::mem::take(&mut self.preview_buf);
    self.player.give_back_preview_buffer(old);
}
self.preview_key = None;
```

- **Why not drawn and the handle forgotten, both.** Not drawn alone would leave in the session's memory two
  registrations of a dead target (`PreviewDisplay.id`, `glow`) and the bytes of the last frame (8 MB at 1080p,
  33 MB at 4K), and every reader of the picture would have to remember the state. Forgotten here, the two doors
  answer `None` by themselves: the docked place, the detached window, the glow under the panels and the geometry
  dump need no line and cannot show the dead picture.
- **Why `preview_key = None`.** The key said "a complete picture of tick t is shown"; with no picture it is false.
  When an executor stands again the epoch is part of the key (`preview_device`, `app.rs:8610`, `:8617`), so the
  frame is asked anew either way (state 4).
- **Once.** The lines run on every frame of the branch: the handles are `None` after the first, the display's
  `Drop` runs once, and the bytes go back when they are there — an empty `Vec` each frame would replace the
  composer's one spare (`src/libs/kt-engine/src/compose_queue.rs:126–128`; the review's A9).
- **The mode is not switched off.** `geom_ctl` keeps its value and the place's menu offers it; the edit stays in
  the inspector and in the timeline; the canvas zooms and pans. What is not drawn without a picture is drawn again
  with the first picture of a device that stands.
- **Why this branch and not the place of the notice** (`app.rs:2142`): the notice is read once a frame in `ui()`,
  before the panels; the picture is kept by `draw_preview`. The frame that finds `!compose` is the first that
  neither asks nor waits — it is the frame that forgets.
- **At the moment of loss: no Loading and no scrim.** 1188's lines stay as they are (`:8779–8782`); D1 adds no
  state and no clock.
- **What is not drawn with the picture.** The frame's outline, the masks and the geometry controls are drawn only
  with a picture (the block that begins at `preview_texture_id()`, `:8866`). With the picture forgotten they are
  not drawn, as in a preview that has shown nothing yet: over an empty place they would point at nothing, and the
  words stand where they are. The place's background (`:8863–8864`), its click area, its right-click menu, its hint
  ("Click — play/pause, double click — detach the preview into a window" — still true: the play starts, the sound
  plays) and the viewer's corner are as they are.
- **A preview that has shown nothing yet** passes through the same branch with nothing to forget: the handles are
  `None` already.

## D2. The words

Two new keys in a new section `[preview]` of the five catalogues, beside `[preview.zoom]`
(`src/apps/kt-app/i18n/en.toml:2650`):

| key | en | ru | es | zh-Hans | ar |
|---|---|---|---|---|---|
| `preview.device_lost` | Video device lost — the picture is off until a restart | “«Видеоустройство потеряно — картинки не будет до перезапуска»” | Se perdió el dispositivo de vídeo — no habrá imagen hasta reiniciar | “视频设备已丢失 — 重启前没有画面” | “«فُقد جهاز الفيديو — لن تكون هناك صورة حتى إعادة التشغيل»” |
| `preview.no_device` | No video device — the picture and the render are off | “«Нет видеоустройства — картинки и рендера не будет»” | Sin dispositivo de vídeo — no hay imagen ni render | “没有视频设备 — 没有画面，也无法渲染” | “«لا يوجد جهاز فيديو — لا صورة ولا تصيير»” |

- **Which one.** `Poisoned` — the first; `Missing` — the second. Two states, two truths: one says the device
  worked and is gone, with what to do (a restart); the other says there is none. The driver's reason stays where it
  is — in the notice, once, and in the Performance line.
- **Why new keys, and not the catalogue's sentences.** `msg.video_fx_gpu_lost` ("GPU video renderer lost ({0}) —
  the picture is off until a restart") and `msg.video_device_missing` ("No video device, the picture and the render
  are off: {0}") carry the driver's reason in a placeholder — a Debug string such as `DeviceLost`, or a wgpu
  error's text. In a one-line place it is the first thing an elision loses, and the bell has said it. The
  `perf.video_fx_*` texts are the Performance panel's rows ("FX: …"), written for a table's column; `perf.loading`
  names a wait. No sentence of the catalogue says "the device is gone, nothing comes" without an argument.
- **One noun on the screen (the review's A7).** "Video device" — the catalogue's own: the bell's
  (`msg.video_device_missing`, "No video device, …") and the place's, so a machine with no device is not called
  "video device" in the bell and "graphics device" in the place. The guide keeps its own noun for the graphics
  hardware in its older lines ("graphics device", the Datamosh lines); its line of this change names the screen's
  words. The second halves are the bell's own: "the picture is off until a restart", "the picture and the render
  are off".
- **The last choice of the centre's one chain (the review's A1).** The sound device's wait is painted at the same
  centre on a Play while the device opens, whatever the video state (`app.rs:9047–9071`, `:3885–3887`). The words
  are the last else of that block: the wait first, the words otherwise — Loading never stands under `!compose`.
  With no device and a slow sound device one text stands, not two on one another (t4649's second scene).
- **Beyond the letter of C29 (the review's A4).** The owner's question and his answer were of a loss. The words
  with no device at all are an extension: they follow from his rules 33 and 34 and from the brief's state 2, which
  asked for one decision with its reason (D3). It is named as a second thing he will see, in his check line of
  C29 (the orchestrator's line, `docs/owner-checks.md`).
- **The cause first.** An elided line keeps its head; the first words say what happened, the tail what it means.
- **The forms** (`src/apps/kt-app/build.rs:142–171`): no placeholder; under 160 characters; no ASCII comma,
  semicolon or question mark in Arabic. English is the source; the build makes `k::preview::DEVICE_LOST` and
  `k::preview::NO_DEVICE`.
- **The deny-list of t3759** (`src/apps/kt-app/src/reach_tests.rs:10364–10375`) — self-evident and plan phrases over
  the English catalog: neither sentence meets it (read, not run).

## D3. The eight states

**1. A device lost in the middle of a session (`Poisoned`).** A compose answers with an error; the player poisons
the executor (`player.rs:2203`); the answer taken by `draw_preview` is no picture; `compose` is false; D1 forgets
the picture; the place says `preview.device_lost`. The notice is said once as today (`app.rs:2142–2150`; t185 and
t3819 count it — not changed). No Loading, no scrim, nothing asked (t4615 — not changed).
*Test:* t4648. *Scenario:* "A device lost in the middle of a session".

**2. No video device at all (`Missing`).** Decision: the place says the no-device words there too. Why: what
stands still says why (checklist 34) and a text says what the person cannot see (33) — the bell said it once at
the start and goes by itself, the Performance line is in another window; before this change the place was an empty
rectangle with no word. The same branch, D1 with nothing to forget, the second key. An extension of the
owner's letter, which was of a loss (D2, the review's A4).
*Test:* t4649 (on any machine: the scene removes the executor itself). *Scenario:* "No video device at all".

**3. A device on its way (`gpu_building` is set).** `compose` is true (`app.rs:8633`): the frames are asked, and
Loading is the truth until the device stands (found-defects 990). The words are drawn under `!compose` alone, so
they never stand in this state.
*No harness test, by this reason:* the harness has no window device — `egui_kittest` is built without its `wgpu`
feature (`src/apps/kt-app/Cargo.toml:73`), so `gpu_building`, which holds the window's `RenderState`
(`app.rs:190`, `:464`), cannot be set in a test; no test sets it today. The arm is one expression, read. Found-
defects 990's own test, t3634 (`src/apps/kt-app/src/ui_wait_tests.rs:767`), holds the ask before the device
stands and after it. *Scenario:* "A device on its way".

**4. A device that stands again.** `set_video_gpu(Some(engine))` clears the poisoning and moves the epoch
(`player.rs:1525`): `compose` is true, so the words go at the next frame; the key is `None` and the epoch is
part of it, so the frame is asked at once; the place is empty until the frame lands, and Loading stands after 180 ms
if it does not — the rule of a fresh preview (the requirement above this one). In the product this state comes
with a restart; in the harness t4615's third scene walks it.
*Test:* t4650 (the half with a picture needs a device; without one it does not run and says so — under
`KT_REQUIRE_GPU=1` that is a failure — as t4615's third scene does). *Scenario:* "A device that stands again".

**5. Rest.** The words are drawn by the frame that finds the state; they ask for nothing. No clock, no retry, no
wake is added: D1 is six lines in a branch that asks nothing, and the words are a `painter.galley` in a frame that
is drawn anyway. What woke nothing before wakes nothing now (t4615; the six idle tests of 1188 — not changed).
*Test:* t4651, the clocks of t4615 read again with the words on screen. *Scenario:* "Rest after the words".

**6. The texture.** D1: not drawn, and the handle forgotten — both, for the reasons written there. At the moment
of loss the person sees no Loading and no scrim: 1188's lines are not touched. *Scenario:* "A device lost in the
middle of a session", its second clause; *Test:* t4648 — the handles are `None`.

**7. The place itself.**
- *Where:* where Loading is written — `shown`, the project's canvas inside the place (`app.rs:8986`), centred.
  The owner's rule for this place's texts (Context). In a portrait project the canvas is a narrow column in a wide
  place: the words take the canvas's width, not the panel's, as Loading does. The last choice of the centre's one
  chain (D2): while a Play waits for its sound device, that text stands and the words do not. A fresh project's
  canvas is not on screen in its first frames: nothing is written there.
- *How:* Loading's style without its scrim — `FontId::proportional(16.0)`, grey 230, on the place's background
  (`rgb(10, 10, 12)`, grey 38 at a zoom). One line, never wrapped: the catalogue's rule is that a reordered
  Arabic line cannot be wrapped again. Measured (`layout_no_wrap`) against `shown.width() - 48`; when wider, cut
  with the one helper, `widgets::elide_galley` (`src/apps/kt-app/src/widgets.rs:2365`) — checklist 7: measure and
  decide; the truncation helper is one for all places.
- *At any size:* the smallest window is 640 × 640 (`app.rs:13615`); the detached window opens at 960 × 560
  (`:2364`) and draws the same `draw_preview` in its own viewport — the same words, by construction. No harness
  test sets the detached window today (`preview_detached` is read by no test; two of `reach_tests.rs` only count its
  constructors' lines); the live scenario of D7 detaches it (`KT_DETACH_PREVIEW`, or the double click) and
  screenshots the second window.
- *Nothing else new is drawn in the place.* Background, click area, menu, hint, the viewer's corner: as they are.
  What is drawn only with a picture is not drawn (D1).
- *For a live scenario:* `field_probe::note("preview.device_lost", …)` and `note("preview.no_device", …)` with the
  rect of the text itself — a scenario judges the words against the canvas (`preview.picture`) by it.
*Test:* t4652 — five languages, the default size whole and centred, the smallest window and a portrait project
inside the canvas, elided only when the whole text is wider than it. *Scenario:* "The words at any size, in every
language".

**8. Not touched.** The export (its own engines — `export_video_gpu()`, `app.rs:13563`, and `kt_gpu::export_engines`),
the compose thread, `video_executor_ready()` (both states are read from `video_backend()`, which is public since
the notice), the Performance line, the notice, kt-engine, kt-gpu.

## D4. The second window and the glow

The detached preview (`app.rs:2355–2378`) calls the same `draw_preview`; the glow under the panels (`:2769`) and
the geometry dump (`timeline.rs:1520–1524`) read the two doors. D1 makes the doors answer `None`, so no line of
theirs changes and none can show the dead picture.

## D5. The tests (red on the old code first)

| test | file | scene | on the old code |
|---|---|---|---|
| t4648 | `layout_tests.rs` | a picture is shown (`harness_geom_ctl`; skips where no device stands) → the executor is exchanged for one answering `DeviceLost`, the key dropped → the words in the canvas's centre, no image shape in the place, no scrim, both doors `None`, `preview_display` `None`, `preview_buf` empty, `preview_key` `None`, the notice once | red: the picture stays, no words |
| t4649 | `idle_tests.rs` | `set_video_gpu(None)` → `preview.no_device` in the place, nothing asked, no scrim. Then a Play waiting for its sound device (the review's A1): the wait is said, the words do not stand on it; when the wait ends they are back | red: no words |
| t4650 | `idle_tests.rs` | the words of t4649 → an executor stands (`offline_engine()`, or return) → at the next frame no words, a frame asked; then the picture and still no words | red by its first half: the words with no device |
| t4651 | `idle_tests.rs` | with the words standing, in both states: `next_repaint` past an hour with no edit (after a loss: once the notice's line is gone); after an edit the autosave's clock — t4615's clocks | red by its first half: the words |
| t4652 | `layout_tests.rs` | `Lang::ALL`: the default size — whole, inside the canvas, centred; 640 × 640 and a portrait project — inside the canvas, `elided` only when the whole text is wider than the canvas less 48 px | red: no words |

- The walker of image shapes is t2533's (`images`, a local function of the test,
  `src/apps/kt-app/src/layout_tests.rs:21611`) — t4648 copies it, as it is one screen.
- t4615 is not renumbered and not weakened; no assertion of it changes. Its first scene (no executor) now shows
  the words — it asserts asks and clocks only; its third scene, which needs a device, says what did not run where
  none stands and fails there under `KT_REQUIRE_GPU=1` (the review of the apply, A1). t185, t3819, t2533, t3634
  and the six idle tests of 1188 are not changed; if one fails under the new code, it is a cause to be found,
  written here before any assertion moves.
- A unit test's nextest filter needs the `::` form; an integration binary's is `test(/^t4648_/)` — with both
  slashes.

## D6. What the design found and does not cure

**A device lost at rest is noticed at the next ask.** The poisoning is written inside a compose
(`player.rs:2203`), and kt-gpu's device-lost callback only writes a line to the journal
(`src/libs/kt-gpu/src/errors.rs:73–78`, read at `app.rs:13596`). So when the device dies while the program rests,
the picture stays until the person's next input — a click, an edit, a play — asks a frame; from that frame D1
holds. The cure is not this change. **Its shape (the review's A3):** kt-gpu's device-lost callback calls a hook; the
hook wakes the UI and makes the next frame ask once — a wake alone brings nothing: at rest the key is unchanged
and nothing is composed, so the frame must be asked. **Said where the owner reads:** row 1188 — fixed for a loss
a compose meets; at rest row 1207; the What's new line says it; his check line of C29 (the orchestrator's). Row
1207 of `docs/found-defects.md` is taken in the apply phase (no row said it: the last was 1205, 1206 stays free).

## D7. The live scenario and its debug env

- **One scenario, `scripts/live/no_device_words.py`:** the program starts with no video device → the words in the
  preview's place (a screenshot) → the window at its smallest and the preview detached into its second window (a
  screenshot each) → an edit: the same words, nothing loads. On OUR fixtures, through `scripts/live-check.sh`.
- **Why a debug env.** On the live stand the UI and the preview share the display's device: the 1188 environment
  (`VK_DRIVER_FILES=/nonexistent/vk.json …`) hides the adapter from the window too, and nothing renders.
  `KT_VIDEO_DEVICE=none`, read in one place — `init_video_gpu`, before the build starts — answers what a failed
  build answers: the bell's `msg.video_device_missing` ("No video device, the picture and the render are off:
  KT_VIDEO_DEVICE=none") and no build. Precedents: `KT_METER_DEMO=1` (a look that cannot be checked without
  hardware, `src/apps/kt-app/src/meters.rs:362`) and `KT_AUDIO_OPEN_DELAY_MS` (`scripts/live/device_wait.py`). A
  line in kt-app's `CLAUDE.md`, "Debug env".
- **The lost state is not shown live, by decision.** It would need a seam in the player's or the engine's path — a
  wrapper that answers `DeviceLost` after some frames — which is product code for one screenshot of a look that
  differs from the other state by two words. The state is held by t4648, and the notices by t185 and t3819.
- **The guard `live-coverage.py --check` (the review's A2).** The live coverage stood at its declared limit, 80
  of 80. Two new probe names are two places: the scenario aims at `preview.no_device` and takes a negative aim at
  `preview.device_lost` — absent in the state it shows — and the guard counts both (`src/scripts/live-coverage.py:63–72`);
  the limit does not move.

## D8. Documents (the apply phase)

- `docs/found-defects.md`: row 1188 — fixed for a loss a compose meets; at rest the picture stays until the next
  ask: row 1207 (the review's A3); row 1207 — the row of D6.
- `docs/guide/whats-new.md`, the month's section, a person's words, no change name and no test number:
  "**The preview says when its video device is gone.** … On a computer with no video device the place says so from
  the first start. A video device lost while the program rests is said at your first click, edit or play — until
  then the last picture stays." And the line above it, of found-defects 1188, ends "the place says why" (the
  review's A6: it ended "the place stays as it is", and under it the section said two things).
- `openspec/specs/ui-timeline/design.md`: a section — the why, D1, the two states, the words.
- `openspec/specs/video-plan/design.md`, "Nothing is asked where nothing can compose": the bullet "What stays as
  found" (`:950`) says the picture stays — corrected by hand to point at this change; the bullet "Three states of
  the device, one place" (`:941`) gets the words.
- kt-app `CLAUDE.md`: the line of `KT_VIDEO_DEVICE=none`.
- The report of the apply phase walks the UI checklist, items 1–43, by number.

## What is not verified

- The loss seen in a window: no live scenario shows it (D7) — t4648 holds it in the harness alone.
- Whether the harness can draw the detached viewport: no test does; the live scenario detaches the preview, and its
  fourth screenshot is the second window with the same words.
- Under wine and on a card: the five tests and the whole crate ran on this host's lavapipe alone; no code under
  `cfg(windows)` is touched and the six idle tests of 1188 are not changed.
- A device lost at rest: row 1207, open.
