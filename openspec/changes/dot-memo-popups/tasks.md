# Tasks: dot-memo-popups

> fx-graph. Phase 1 (2026-12-17): proposed, nothing built; the design was re-read by the reviewer and its five
> findings closed in the change's files; put on orch `ec1929e5` on 2026-12-21 with the re-check's A7–A9 taken in
> words (tasks 1.1 and 1.4, row 1213). Phase 2, after the orchestrator's "builds allowed": every new test is shown
> red on the old code first. Tests t5100–t5103 (renumbered from this file's t4640–t4643 at the apply, the
> orchestrator's word — the t464x range was taken on the tree); t4613 and t950 change their numbers and words. The new tests stand
> outside t83, in its manner; t83 does not change.
>
> Reconciled 2026-12-27 (branch `agent-memo2-1`, base `5ca3fcf77`). The change had landed whole in this branch's
> ancestry — the apply is `dot-memo-popups-apply`, merged at 7f179cd8b: tasks 1.1, 1.3, 1.4 at bb4559c21, tasks
> 2.1, 2.2, 3.1 at a4b8f455, task 1.2's words in phase 1 (7fde18c39, as the task itself says), tasks 3.2 and 3.3's
> paper at 0453fb8f5 — every new test red on the old code first, green after (the notes under the tasks). The
> boxes below were never ticked. This pass verified the landed code against each task's words on `5ca3fcf77` by
> reading, ran task 3.4's hosts on that tree, and ticked every box; no task's content was written in this pass.

## 1. Hints and names to the status line

- [x] 1.1 `fx_registry.rs` 861, 873: the factory preset's button and **Delete** give their catalog hint through
      `hint_into`; t5100 (`src/apps/kt-app/src/reach_tests.rs`), with its PATH: the two lines in the status line in
      the same frame, each fitting the status strip, and — the barrier's own guard (the review's A2) — the applied
      style's `tooltip_delay` an hour or more; and the fit in the five languages, a unit check that needs no hover —
      each key's five lines laid out against the strip's rect, the longest first (ru 51, en 58, ru 67; the design's
      D1 — the re-check's A8)
  **As built (bb4559c21).** The two sites stand on `hint_into` (the factory cell after the Presets row's click arm;
  **Delete** in the person's own preset's `context_menu`); t5100 reads the hint in the same frame as the hover, the
  applied `tooltip_delay` off `theme::apply` (≥ an hour, A2), and each key's five catalog lines laid out against
  `statusbar_rect` less `widgets::HINT_PLATE_PAD` (A8). Red first (t4613's reader found 66 `hint_into` calls < 68;
  t5100 read Idle instead of Hover), green after. FOUND by the test (found-defects 1430, pre-existing): the
  preset's context menu closes one frame after it opens — the test asserts Rename/Delete in the menu's live frame;
  Delete's person-level hover waits for the menu's cure. Green again on `5ca3fcf77` in this pass's whole-suite run.
- [x] 1.2 The factory preset's words say why (D1): `msg.preset_factory` in the five catalogs (changed in phase 1,
      with this design); the catalog and font guards over the changed key (t100, t125, t128, t171, t953) run in
      phase 2 — they need a build
  **As built.** The words went in with phase 1's design commit (7fde18c39, the D1 table verbatim: en/es/ru/ar/zh-Hans
  say why there is no menu); the guards ran with the apply's whole-crate runs and again in this pass's kt-app suite
  on `5ca3fcf77` (t100 glyphs, t125 complete ×5 with the code that uses them, t128 budgets, t171 labels, t953 the
  download window in every language — all green; `subset-fonts.py --check` green, 981 CJK / 51 Arabic).
- [x] 1.3 `node_editor.rs` 1299, 1441: a cut head's label and a cut chip's name — `"<name>: <hint>"` through
      `hint_when`, under the check "the label was cut" (`Galley::elided`), the name alone beyond the strip's room;
      t5101 (`src/apps/kt-app/src/node_editor_tests.rs`), with its PATH, with a name under 22 letters on a chip
  **As built (bb4559c21).** The cut is read off the layout's own galley (`widgets::text_elided`, `Galley::elided`);
  the line is made on the hovered frame only (`app::hint_when` → `widgets::name_hint_line`). t5101: "Chromatic
  aberration" (nineteen letters) read at the chip's level of detail (the scene zooms to it, canvas-view D2.4), and a
  reel head whose label leaves the head's own hint no room — the name alone, the want computed off the same fonts
  the status line lays the line with. Red first (the name unread), green after; green again on `5ca3fcf77`.
- [x] 1.4 `morpher_editor.rs` 138 and `fx_registry.rs` 843, 845, 999: the morpher's cut source name and a preset's cut
      name — on its button, in the caption under its picture in the Presets row, on a single-effect preset's cell under
      its effect's card; t5102 (`src/apps/kt-app/src/reach_tests.rs`), with
      its PATH; `preview_cell` answers one small struct with `caption_elided`, and its three call sites (843, 946,
      999) ask it the same way (the design's D2 — the re-check's A7)
  **As built (bb4559c21).** `preview_cell` answers `PreviewCell { resp, pick, caption_elided }`, the flag read off
  the caption galley before it is painted; its three call sites ask it the same way. The button's galley is
  `elided_name`'s and is read where it is made (`widgets::text_elided`). t5102 walks the three forms (the caption in
  the Presets row; the single-effect cell with the variant's hint after the name; the button on an audio event's
  picker) and the morpher's substituted source (t218's scene, the hover on the painted rectangle's own galley, its
  `elided` asserted first). Red first (Idle instead of Hover), green after; green again on `5ca3fcf77`.

## 2. The hash

- [x] 2.1 `ffmpeg_setup.rs` 954, 976–978: under the sentence before the download and under the line after the success —
      the whole SHA-256 as a monospace label that follows the style (selectable in a left-to-right language, not in
      Arabic), beside a **Copy** button (`Context::copy_text`; the word `k::controls::code::COPY`; the hint
      `ffmpeg.copy_hash_hint`, a new string in the five catalogs, added with the button (t125 fails a key nobody
      uses); `field_probe::note("ffmpeg.hash_copy")`); the
      window keeps 560 and [400, 120]; t5103 (`src/apps/kt-app/src/reach_tests.rs`, the scenes of t950 and t952),
      with its PATH: the copy is read from the context's output (egui 0.36.1 hands `Context::copy_text` to the
      reader as an `OutputCommand::CopyText` of the frame's output; there is no `copied_text` field — corrected
      at the apply), never from a widget's
      state — in Arabic by the button; in a left-to-right language at the window's least width (400), by the button
      and by a selection; the button's hint in the status line; t950's THEN and PATH made true
  **As built (a4b8f455).** Both hash rows stand: `hash_label` (monospace, breaks anywhere — the 64 characters are
  one word, and a plain label would grow the window's least width to their length), **Copy** beside it putting
  exactly the 64 characters through `Context::copy_text`, the hint `ffmpeg.copy_hash_hint` new in the five catalogs
  with the button, `field_probe::note("ffmpeg.hash_copy")` naming it; 560 and [400, 120] kept. t5103 reads the copy
  from the frame's `OutputCommand::CopyText`: by the button and by a drag selection (the selection copies on the
  input's `Event::Copy`) at the default width, both again narrowed as far as the window goes, and in Arabic by the
  button while a drag over the hash selects nothing (the style's rule, applied by `set_lang_ctx` and driven by the
  harness as the product's start does); t950/t952's THEN and PATH name the whole value beside **Copy**; the live
  `ffmpeg_download` scenario hovers the new place. Red first (t5103/t950/t952/t4613 all red on the old code; the
  reader found 68 < 70 calls and 2 bare), green after; green again on `5ca3fcf77`. FOUND at the apply
  (found-defects 1431, pre-existing): the window's real least floor is its non-wrapping actions row (~460 points),
  the declared 400 sits under it — the hash label is not the floor.
- [x] 2.2 `short_hash`'s doc (`ffmpeg_setup.rs:782–783`: "the full value goes into the hover") changes with the code
  **As built (a4b8f455).** The doc says the whole value stands under the sentence in monospace beside **Copy**
  (D3, D7).

## 3. The guard and the paper

- [x] 3.1 t4613: `BARE_POPUPS` 7 → 0, red on the old code; `CALLS_SEEN` raised to the count the tree then has
  **As built (a4b8f455).** `BARE_POPUPS` 7 → 0, `CALLS_SEEN` 66 → 70 (the change's four `hint_into` calls among
  them); red on the old code (the reader counted 2 bare then — the FFmpeg window's two), green after. The reader's
  blind sides are named where its rule is (D4); on `5ca3fcf77` it holds 0 bare / ≥ 70 calls in this pass's run.
- [x] 3.2 The measurement of the catalog's words in a cell (the design's D6, row 1202), once: every variant's and
      kind's name of the five catalogs laid out in the Small size against `CELL_DRAW_W`; the count of those that are
      cut goes into the row and the report — no test is kept for it
  **As built (0453fb8f5).** The measurement ran once at the apply, no test kept: **25 of 825** catalog words (every
  effect variant's, generator kind's and transition kind's name, five languages) are cut at 80 points in the Small
  size; the count is in row 1202's cell and in the apply's report. A cut word is a matter of the cell's room or of
  the word (item 7), not a status-line hint — row 1202 holds the follow-up.
- [x] 3.3 What's new (kt26.12, in the person's words); the design notes in `openspec/specs/ui-reach/design.md`
      (316–317: "the full value in the hover"); the deltas into `openspec/specs/ui-reach/spec.md` at the archive
      (1404 and 1428 say "in the hover" today) — the review's A3; row 1200 "fixed in dot-memo-popups"
  **As built (0453fb8f5).** What's new kt26.12 carries the line in the person's words (a cut name is read whole,
  Delete is said before it is pressed, the FFmpeg number can be copied); `ui-reach/design.md`'s "The FFmpeg
  window's three states" says the whole value in monospace beside **Copy**; row 1200 reads "fixed in
  dot-memo-popups" (bb4559c2 + a4b8f455) with the two findings named (rows 1430, 1431). The deltas into
  `openspec/specs/ui-reach/spec.md` are the archive's step — its requirement lines (1404, 1431 today) still say "in
  the hover", exactly as A3 says they would until the archive merges the change's delta over them.
- [x] 3.4 The host runs (the whole crate; the wine stand-ins need nothing here: no picture is read); `windows-test.sh
      --check` (the FFmpeg window is where a Windows user meets it); the report with the checklist walk — the **Copy**
      button has its place in it (rule 10: its hint)
  **As built (this pass, on `5ca3fcf77`).** The whole kt-app suite through `heavy.sh` under the machine's lock:
  **1032 run, 1032 passed, 3 skipped** (271 s); the change's named tests read green again in a filtered run:
  t5100–t5103, t4613, t950, t952, t953, t100, t125 (both), t128, t171, t83 — **14 of 14**. `windows-test.sh
  --check` rc 0 (the only warnings pre-existing, `telemetry.rs`'s, a file the change never touched). The wine
  stand-ins need nothing here: no picture is read. The report carries the checklist walk; the **Copy** button's
  place in it is rule 10's — its hint (`ffmpeg.copy_hash_hint`, the status line on hover, read by t5103).
