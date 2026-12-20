# Proposal: lost-device-words

> fx-graph, 2026-12-20. The owner's decision on C29 (kkt-26.12.20 M4, 03:50: "c29: написать"): the preview's
> place says in words when no picture can come — the video device is lost, or there is none — and the picture
> shown before a loss does not stay. Found-defects 1188's open half. Reviewed as a design
> (`docs/reviews/lost-device-words-design.md`): merge-ok, builds allowed; the apply phase took its nine advisories.

## Why

Found-defects 1188 (win-ui-reds) cured the false Loading: with no video device, or after the GPU is lost, the
preview asks nothing and no scrim and no clock stand. What it LEFT, in the row's words: "after a loss the picture
shown before it stays on screen (it stayed under a false Loading before; the notice says the picture is off until
a restart) — an empty place would be the honest one, but no path clear the texture today, so it is a product
decision".

The question went to the owner (C29: may the picture that was on screen stay, or should the preview's place be
cleared with words that the device is gone?). His answer: "c29: написать" — the words.

How it is today, by reading the tree at orch `d5eb26c1`:

- `draw_preview` (`src/apps/kt-app/src/app.rs:8557`) decides once a frame whether a picture can be composed at all:
  `let compose = self.player.video_executor_ready() || self.gpu_building.is_some();` (`:8633`). "No picture can
  come" is one branch, `if !compose` (`:8768–8777`), written by 1188: nothing is asked, an incomplete key is dropped,
  and Loading's clock is stopped (`:8779–8782`). Nothing else happens there. The picture held is still drawn from
  `preview_texture_id()` (`:8866`, `:9355`) — in the docked place and in the detached window (`:2360`) — and its
  glow under the panels (`:2769`).
- After a loss the bell says once "GPU video renderer lost (DeviceLost) — the picture is off until a restart"
  (`app.rs:2142–2150`) and the line goes by itself; the Performance window's line says "FX: GPU lost: …"
  (`:9625–9632`). So a person who comes back to the program sees a still frame — what a paused picture looks like —
  with nothing in the place to say it will never move again.
- With no device at all the place is an empty rectangle and silent: the bell said why once at the start
  (`:949`, `:978`, `:1021`), the Performance line says "FX: no device".

## What Changes

- In the `!compose` branch the picture held is forgotten — not drawn, and the handle forgotten: the bytes' texture
  and its glow, the display's registration (freed by its `Drop`), the bytes of the last frame, the key. One branch,
  so both doors of the picture (`preview_texture_id`, `preview_glow_id`) answer none by themselves and need no
  change: the docked place, the detached window, the glow under the panels, the geometry dump.
- The place says why — where Loading is written and in its style, one line, elided when wider than the frame's
  place: after a loss "Video device lost — the picture is off until a restart"; with no device "No video device —
  the picture and the render are off". Two new keys in a new section `[preview]` of the five catalogues:
  `preview.device_lost`, `preview.no_device` — the catalogue's own noun, the bell's. With no device at all the
  words are an extension of the owner's letter, which was of a loss: they follow from his rules 33 and 34
  (design.md, D2).
- As today, and not moved: a device on its way is Loading (found-defects 990); while no picture can come nothing is
  asked and nothing wakes the program; the notice is said once; the export, the compose thread and kt-engine are
  not touched.
- Tests, red on the old code first: t4648 (a device lost in the middle of a session: the words, not the picture,
  the handles forgotten), t4649 (no device at all: the words; and a Play waiting for its sound device is said
  first — the centre's one chain), t4650 (a device that stands again: the words go, the frame is asked anew),
  t4651 (rest after the words: no clock), t4652 (the words at any size, in five languages).
  The state "a device on its way" has no test of its own; the reason is in design.md (D3, state 3). t4615, t185,
  t3819, t2533 and the six idle tests of 1188 keep their assertions (t4615's third scene says what did not run
  where no device stands).
- One live scenario, `scripts/live/no_device_words.py`, on one debug env, `KT_VIDEO_DEVICE=none`: it starts the
  program the way a machine with no video device shows it. The place's words cannot be seen live otherwise — the
  UI and the preview share the display's device (design.md, D7).
- Documents: found-defects 1188 (fixed for a loss a compose meets); row 1207 for what the design found and does
  not cure — a device lost at rest is noticed at the next ask; a line of What's new; a
  section in `openspec/specs/ui-timeline/design.md`; the old fact in `openspec/specs/video-plan/design.md` ("What
  stays as found") corrected by hand; the UI checklist, items 1–43, walked in the apply report.

## Capabilities

### Modified Capabilities

- `ui-timeline`: "A preview with no complete picture is an empty place under Loading" is modified — its sentence "A
  picture shown before the loss stays as it was held" goes, and its scenario "No video device, or a lost one, is no
  load" says that the place tells why in words. One requirement is added: "The preview's place says in words when no
  picture can come". The requirement "The GPU backend is honest; device loss is announced once"
  (`openspec/specs/ui-timeline/spec.md:662`) already says there is no picture after a loss: it does not move.

## Impact

- Files: `src/apps/kt-app/src/app.rs` (the `!compose` branch of `draw_preview`; the words where Loading is drawn;
  one read of `KT_VIDEO_DEVICE` in `init_video_gpu`), `src/apps/kt-app/i18n/{ar,en,es,ru,zh-Hans}.toml` (a
  `[preview]` section), `src/apps/kt-app/src/{layout_tests,idle_tests}.rs` (t4648–t4652),
  `src/scripts/live/no_device_words.py` (new), `src/apps/kt-app/CLAUDE.md` (the debug env's line),
  `docs/found-defects.md` (row 1188; a row from 1207), `docs/guide/whats-new.md`,
  `openspec/specs/ui-timeline/{spec,design}.md` at the archive, `openspec/specs/video-plan/design.md`.
- No line of kt-engine, kt-gpu or the export. `video_executor_ready()` and `video_backend()` give both states the
  design needs; nothing is added to them.
- Not here: the README's sentence for a computer without a graphics card stays as it is (C30, "c30: оставить"); a
  device lost at rest (row 1207); a rebuild of a lost device without a restart — the notice's "until a restart"
  stays true, the engine is built once per window (`app.rs:13264–13288`).
