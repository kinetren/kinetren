# Tasks: lost-device-words

> fx-graph, 2026-12-20. The apply phase: the tests first, red on the old code; then the code; then the walk and the
> runs under the lock, through `scripts/heavy.sh`. The runs are on this host's lavapipe (llvmpipe, Vulkan). The
> design review (`docs/reviews/lost-device-words-design.md`) gave nine advisories; each is taken where it is named
> (A1 in 1.2 and 2.2, A2 in 3.1, A3 in 4.1 and 4.3, A4 in the proposal and the design's D2, A5 and A9 in the
> design's D1 and D3, A6 in 4.3, A7 in 2.3, A8 in 2.5).

## 1. The tests, red on the old code

"The old code" is the product's old lines with only the two keys in the five catalogues: the tests cannot compile
without them. The first red run was on the tests' first text; two scenes were corrected after it (1.8), and the
red was run again on the final tests and the old product lines (5.3).

- [x] 1.1 t4648 (`src/apps/kt-app/src/layout_tests.rs`): a picture is shown, the executor answers `DeviceLost` →
      the place says `preview.device_lost` at the canvas's centre, no image shape in the place, no scrim, no
      Loading; both doors of the picture `None`, `preview_buf` empty, `preview_key` `None`; the notice once; an
      edit: the same words, nothing asked. Red on the old code: "the picture shown before the loss stays on
      screen"; green
- [x] 1.2 t4649 (`src/apps/kt-app/src/idle_tests.rs`): `set_video_gpu(None)` → `preview.no_device` in the place,
      nothing asked; and a Play waiting for its sound device (the review's A1): the wait is said, the words do not
      stand on it, and they are back when the wait ends. Red: "the place does not say that there is no video
      device"; green
- [x] 1.3 t4650 (`idle_tests.rs`): the words → a device stands → at the next frame no words, a frame asked, then
      the picture; the device lost → the words of a loss → it stands again → the same. Red by its first half; green.
      Without a device the picture's halves do not run and say so; under `KT_REQUIRE_GPU=1` that is a failure (7.1)
- [x] 1.4 t4651 (`idle_tests.rs`): rest after the words, in both states — t4615's clocks: a rest past an hour with
      no edit, the autosave's clock after an edit, the notice's line the one frame after a loss. Red by its first
      half; green
- [x] 1.5 t4652 (`layout_tests.rs`): five languages — the default size whole, inside the canvas, centred; 640 × 640
      and a portrait project: inside the canvas, elided only when the whole text is wider than the canvas less
      48 px. Red: "En: the place does not say there is no video device"; green
- [x] 1.6 The state "a device on its way" has no test: the harness has no window device, `gpu_building` cannot be
      set in a test (design.md, D3, state 3)
- [x] 1.7 t4615, t185, t3819, t2533, t3634 and the six idle tests of 1188 are not renumbered, not weakened and
      their assertions not changed; green in the whole crate's run (5.1). After the review t4615's third scene says
      what did not run where no device stands (7.1)
- [x] 1.8 Two scenes were corrected after the first red run, each for a cause found: t4651 read its clock one frame
      after the edit and saw the edit's own redraw ("the program asks for a frame in 0ns") — now it reads the clock
      after the edit's own eight frames, as t4615 does; t4652 met a fresh app whose canvas is not on screen in its
      first frames — now it waits for the canvas (a deadline, never a frame count) and steps twice after the
      executor is removed
- [x] 1.9 The logs are under `src/target/fx-notes/`: `ldw-red.log` (the first red), `ldw-green5.log` (the five),
      `ldw-ktapp-whole.log` (the crate), `ldw-red-final.log` and `ldw-green-final.log` (5.3)

## 2. The code

- [x] 2.1 `draw_preview`'s `!compose` branch (`src/apps/kt-app/src/app.rs`): the texture, the glow, `preview_display`
      (its `Drop` frees the display's registrations), `preview_on_display`, `preview_key = None` (the old line
      dropped an incomplete key only); the bytes go back once, when they are there (the review's A9)
- [x] 2.2 The words are the last else of the centre's block (the review's A1): `else if !compose && shown.is_positive()`
      — `Poisoned` → `preview.device_lost`, otherwise `preview.no_device`; the sound device's wait and Loading
      come first; where Loading is written and in its style, no scrim; `widgets::elide_galley` at `shown.width() -
      48`; the probe is the text's own rect (`preview.device_lost`, `preview.no_device`). Nothing while a fresh
      project's canvas is not on screen yet
- [x] 2.3 The two keys in a new section `[preview]` of `ar`, `en`, `es`, `ru`, `zh-Hans`, at the same place in the
      five (`en.toml` sets the order); the noun is the catalogue's own, "video device" (the review's A7); the
      build's catalog checks green (160 characters, the placeholders, no ASCII comma, semicolon or question mark
      in Arabic); t125, t128, t131, t3759 and the glyph check green in the whole crate's run
- [x] 2.4 `KT_VIDEO_DEVICE=none`, read in one place — `init_video_gpu`, before the build: the bell's
      `msg.video_device_missing` with `KT_VIDEO_DEVICE=none` as its reason, and no build
- [x] 2.5 No line under `cfg(windows)`; none in kt-engine, kt-gpu or the export; no `#[cfg(test)]` in `app.rs`
      (the review's A8) — the fake executor that answers `DeviceLost` lives in the test files (t4648, t4650, t4651)

## 3. The live scenario

- [x] 3.1 `src/scripts/live/no_device_words.py` (`KT_VIDEO_DEVICE=none`, its own process): the words in the place
      (a screenshot) → the negative aim at `preview.device_lost`, absent there (the review's A2) → no Loading, no
      picture's frame → the window at 640 × 640: the words inside the frame (a screenshot) → a double click on the
      preview: its own window says the same (a screenshot). Four screenshots, a step each
- [x] 3.2 `scripts/live-check.sh no_device_words` under the lock: **1 of 1 green**, 7.3 s. Read from the dump: the
      default window — the words 375 px wide, whole, in a canvas of 900 px; 640 × 640 — the words 287 px, cut
      ("No video device — the picture and the…"), in a canvas of 338 px. `live-coverage.py --check`: 623 places
      published, 543 touched, 80 never touched against the declared 80 — the limit not moved

## 4. The documents

- [x] 4.1 `docs/found-defects.md` row 1188: fixed for a loss a compose meets; at rest the picture stays until the
      next ask — row 1207 (the review's A3); the row's five cells kept, its Where cell names this change
- [x] 4.2 `docs/found-defects.md` row 1207: a video device lost while the program rests — OPEN, with the cure's
      shape (no row said it; the last was 1205, 1206 stays free)
- [x] 4.3 `docs/guide/whats-new.md`: the line of the change in the month's section — a person's words, the screen's
      noun, "a video device lost while the program rests is said at your first click, edit or play"; the line of
      found-defects 1188 above it ends "the place says why" (the review's A6)
- [x] 4.4 `openspec/specs/ui-timeline/design.md`: a section at the end (the why, the branch, the two states, the
      words, the tests, the live scenario). `openspec/specs/video-plan/design.md`: the bullet "What stayed as found
      — until lost-device-words" and the bullet of the three states name the words
- [x] 4.5 `src/apps/kt-app/CLAUDE.md`, "Debug env": the line of `KT_VIDEO_DEVICE=none`
- [x] 4.6 The delta: the scenario "The words at any size, in every language" names the live scenario in its TEST
      line; the scenario "No device, and a Play waiting for the sound device" is added (the review's A1: one text
      in the centre); the words of the requirement are the screen's
- [x] 4.7 The design and the proposal: the nine advisories in their places (the head of design.md names them)

## 5. The runs and the report

- [x] 5.1 Under the lock, through `scripts/heavy.sh`: `cargo nextest run -p kt-app --no-fail-fast` — **965 tests
      run: 965 passed, 3 skipped** (268 s; by count 968 `#[test]` less 3 `#[ignore]`). The five: t4649 2.4 s,
      t4650 3.5 s, t4651 4.1 s, t4648 3.7 s, t4652 3.7 s. A first whole run stopped at 178 tests on t933 — a
      Cyrillic word outside `ru.toml`: the live scenario's docstring quoted the owner's answer in Russian; the
      quote is out of the file, and the run was taken again from the start
- [x] 5.2 `cargo check --workspace --all-targets` rc 0; `cargo clippy -p kt-app --all-targets` rc 0; the guards
      `features-index` (264 notes, 0 errors), `live-coverage`, `specs-user-path`, `ktprompts-index` (`--check`)
      rc 0; `openspec validate lost-device-words --strict` valid, `--all --strict` 79 passed, 0 failed;
      `windows-test.sh --check` rc 0; `git diff --check` clean — the numbers of the three cargo runs are in the
      report
- [x] 5.3 The red on the final tree: the product's hunks of `app.rs` reverted by a patch (`git diff` → `git apply
      -R`), the five run — **5 run, 0 passed, 5 failed** (2.5 s: t4649 "a picture is held with no video device",
      t4648 "the picture shown before the loss stays on screen", the others "the place does not say that there is
      no video device"); the patch applied back — the diff equals the saved one — and the five run — **5 passed**
      (2.3 s); the tree equal to the one 5.1 ran on
- [x] 5.4 The report of the apply phase: the UI checklist, items 1–43, walked by number; `du -sh target`
- [x] 5.5 After the review's merge-ok (`docs/reviews/lost-device-words.md`, merge-ok `bf2d6624`): the archive — a dry
      run in a fresh `mktemp -d`, then the CLI (`openspec archive lost-device-words --yes`): the change under
      `openspec/changes/archive/2026-12-20-lost-device-words/`, its MODIFIED requirement in place in
      `openspec/specs/ui-timeline/spec.md` (equal to the delta's block, its old sentence gone) and its ADDED
      requirement at the file's end (seven scenarios, seven `PATH`s); the main spec and the archived delta equal the
      dry run's; `openspec validate --all --strict` in an export of the commit (7.5)

## 6. Not verified

- The loss seen in a window: no live scenario shows it (design.md, D7) — t4648 holds it in the harness alone.
- Whether the harness can draw the detached viewport: no test does; the live scenario detaches the preview, and
  its fourth screenshot is the second window with the same words.
- Under wine and on a card: the five tests and the whole crate ran on this host's lavapipe alone. No code under
  `cfg(windows)` is touched, and the six idle tests of 1188 are not changed.
- A device lost at rest: row 1207, open.

## 7. The review's advisories (`docs/reviews/lost-device-words.md`: merge-ok, four)

- [x] 7.1 A1: t4650 returned without a device and said nothing, and so did t4615's third scene. Both have an `else`
      now: the reason is printed, and under `KT_REQUIRE_GPU=1` it is an assert — as `no_device()` does for t4648.
      Run on this host with the Vulkan devices hidden (`VK_DRIVER_FILES=/nonexistent/vk.json …`): both pass and print
      "skipped: no video device — …"; with `KT_REQUIRE_GPU=1` both fail on "KT_REQUIRE_GPU=1, but no video device:
      the picture's halves of t4650" and "…: the third scene of t4615". With a device: t4648, t4649, t4650, t4651,
      t4652 and t4615 — 6 run, 6 passed (2.4 s)
- [x] 7.2 A2: the walk of the checklist, items 1–43, is in the report of this commit
- [ ] 7.3 A3: one `pub(crate)` fake for the six copies of the executor that answers `DeviceLost` (`idle_tests.rs`
      ×3, `layout_tests.rs` ×3) — not in this commit: it is six sites in three tests that this change's documents
      call unchanged, not three lines. Taken at the next touch of these files (row 1207's change adds its loss
      scene there)
- [x] 7.4 A4: the comment of `draw_preview`'s clock (`app.rs`) said "the picture held" — "over the empty place —
      which says why itself; the panel's line and the notice say it too"
- [x] 7.5 `cargo check -p kt-app --tests` rc 0 (37 s); the four guards and `openspec validate --all --strict` in an
      export of the staged tree — the numbers are in the report
