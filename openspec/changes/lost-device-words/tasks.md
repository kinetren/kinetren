# Tasks: lost-device-words

> fx-graph, 2026-12-20. Propose phase: a plan, nothing built. With "builds allowed": the tests first, red on the
> old code; then the code of design.md D1; then the walk and the runs under the lock, through `scripts/heavy.sh`.
> Numbers: tests t4648–t4652; found-defects rows from 1207.

## 1. The tests, red on the old code

- [ ] 1.1 t4648 (`src/apps/kt-app/src/layout_tests.rs`): a picture is shown, the executor answers `DeviceLost` →
      the place says `preview.device_lost`, no image shape in the place, no scrim, no Loading; both doors of the
      picture `None`, `preview_display` `None`, `preview_buf` empty, `preview_key` `None`; the notice once. Skips
      where no device stands. Red on the old code: the picture stays and there are no words
- [ ] 1.2 t4649 (`src/apps/kt-app/src/idle_tests.rs`): `set_video_gpu(None)` → `preview.no_device` in the place;
      nothing asked; no scrim. On any machine. Red on the old code: no words
- [ ] 1.3 t4650 (`idle_tests.rs`): the words → an executor stands → at the next frame no words, a frame asked; with
      a device the picture lands and the words do not come back. Red on the old code by its first half (the words
      with no device)
- [ ] 1.4 t4651 (`idle_tests.rs`): rest after the words, in both states — t4615's clocks: `next_repaint` past an
      hour with no edit (a loss: once the notice's line is gone), the autosave's clock after an edit. Red on the
      old code by its first half
- [ ] 1.5 t4652 (`layout_tests.rs`): the words in `Lang::ALL` at the default size — whole, inside the canvas,
      centred; at 640 × 640 and with a portrait project — inside the canvas, elided only when the whole text is
      wider than the canvas less 48 px. Red on the old code: no words
- [ ] 1.6 The state "a device on its way" has no test (design.md, D3, state 3): the harness has no window device,
      so `gpu_building` cannot be set. Written here so that nobody looks for it
- [ ] 1.7 t4615, t185, t3819, t2533, t3634 and the six idle tests of 1188 (t1833, t3003, t3006, t3221, t3236,
      t3281) are not renumbered and not weakened; no scene of them changes. If one is red under the new code, the
      cause is found and written here before any assertion moves
- [ ] 1.8 Each red run's log under `src/target/fx-notes/ldw-red-*.log`, each green run's under `ldw-green-*.log`;
      the nextest filter echoed before it runs (a unit test's needs the `::` form; an integration binary's is
      `test(/^t4648_/)` — with both slashes)

## 2. The code

- [ ] 2.1 `draw_preview`'s `!compose` branch (`src/apps/kt-app/src/app.rs:8768`): D1's six lines — the texture, the
      glow, `preview_display` (its `Drop` frees the registrations), `preview_on_display`, `preview_buf` back to the
      player, `preview_key`
- [ ] 2.2 The words where Loading is drawn (`app.rs:9050–9067`): under `!compose`, `Poisoned` →
      `preview.device_lost`, otherwise `preview.no_device`; `shown.center()`, 16 px proportional, grey 230, no
      scrim; measured, `widgets::elide_galley` when wider than `shown.width() - 48`;
      `field_probe::note("preview.device_lost", …)` or `note("preview.no_device", …)`
- [ ] 2.3 The two keys in a new section `[preview]` of `ar`, `en`, `es`, `ru`, `zh-Hans`
      (`src/apps/kt-app/i18n/`), the sentences of design.md D2; the build's catalog checks green (160 characters,
      no ASCII comma, semicolon or question mark in Arabic); t125, t131 and the deny-list of t3759 green
- [ ] 2.4 `KT_VIDEO_DEVICE=none`, read in one place — `init_video_gpu`, before the build: the bell's
      `msg.video_device_missing` with `KT_VIDEO_DEVICE=none` as its reason, and no build (design.md, D7)
- [ ] 2.5 No line under `cfg(windows)`; none in kt-engine, kt-gpu or the export

## 3. The live scenario

- [ ] 3.1 `src/scripts/live/no_device_words.py`: the program with `KT_VIDEO_DEVICE=none` → the words in the place
      (a screenshot) → the window at 640 × 640 (a screenshot) → the preview detached (`KT_DETACH_PREVIEW`, or the
      double click; a screenshot) → an edit: the same words. A screenshot per step (`kt_live.step`); the probe
      `preview.no_device` aimed at by name
- [ ] 3.2 `scripts/live-check.sh` is run by the orchestrator (the GUI binary is never started by hand);
      `live-coverage.py --check` green with its declared limit unmoved

## 4. The documents

- [ ] 4.1 `docs/found-defects.md` row 1188: "LEFT as found" → fixed, with the sha of the built change; the row's
      five cells kept
- [ ] 4.2 `docs/found-defects.md`: the row of design.md D6 — a device lost at rest is noticed at the next ask —
      from 1207, after a look for a row that already says it
- [ ] 4.3 `docs/guide/whats-new.md`: the line of design.md D8 in the month's section — a person's words, no change
      name, no test number
- [ ] 4.4 `openspec/specs/ui-timeline/design.md`: a section at the end (the why, D1, the two states, the words).
      `openspec/specs/video-plan/design.md`: the bullet "What stays as found" (`:950`) corrected by hand — the
      picture does not stay since this change; the bullet "Three states of the device, one place" (`:941`) gets
      the words
- [ ] 4.5 `src/apps/kt-app/CLAUDE.md`, "Debug env": the line of `KT_VIDEO_DEVICE=none`
- [ ] 4.6 The scenario "The words at any size, in every language" names the live scenario in its TEST line once the
      file is on disk (a spec does not name a scenario that is not there: `live-coverage.py`)

## 5. The runs and the report

- [ ] 5.1 Under the lock, through `scripts/heavy.sh`: the five tests red on the old code, then green on the new;
      kt-app's whole run (nextest); `cargo check --workspace --all-targets`; clippy of kt-app; the guards
      `features-index`, `live-coverage`, `specs-user-path`, `ktprompts-index` (`--check`) rc 0; `openspec validate
      lost-device-words --strict` and `--all --strict`; `windows-test.sh --check`; `git diff --check`
- [ ] 5.2 The report of the apply phase: the UI checklist, items 1–43, walked by number ("неприменимо" with the
      reason); `du -sh target`
- [ ] 5.3 After the review's merge-ok: the archive (a dry run in a fresh `mktemp -d`; the delta and the main spec
      together; `openspec validate --all --strict` in an export); the designs by hand (4.4)

## 6. Not verified here (the propose phase)

- Nothing was built: the words' widths and the elision (t4652), the five red runs, the smallest window and the
  portrait project in the harness, the detached window in the harness, the live scenario — all are the apply
  phase's.
