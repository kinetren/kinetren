# Tasks: dot-memo-popups

> fx-graph. Phase 1 (2026-12-17): proposed, nothing built; the design was re-read by the reviewer and its five
> findings closed in the change's files; put on orch `ec1929e5` on 2026-12-21 with the re-check's A7–A9 taken in
> words (tasks 1.1 and 1.4, row 1213). Phase 2, after the orchestrator's "builds allowed": every new test is shown
> red on the old code first. Tests t5100–t5103 (renumbered from this file's t4640–t4643 at the apply, the
> orchestrator's word — the t464x range was taken on the tree); t4613 and t950 change their numbers and words. The new tests stand
> outside t83, in its manner; t83 does not change.

## 1. Hints and names to the status line

- [ ] 1.1 `fx_registry.rs` 861, 873: the factory preset's button and **Delete** give their catalog hint through
      `hint_into`; t5100 (`src/apps/kt-app/src/reach_tests.rs`), with its PATH: the two lines in the status line in
      the same frame, each fitting the status strip, and — the barrier's own guard (the review's A2) — the applied
      style's `tooltip_delay` an hour or more; and the fit in the five languages, a unit check that needs no hover —
      each key's five lines laid out against the strip's rect, the longest first (ru 51, en 58, ru 67; the design's
      D1 — the re-check's A8)
- [ ] 1.2 The factory preset's words say why (D1): `msg.preset_factory` in the five catalogs (changed in phase 1,
      with this design); the catalog and font guards over the changed key (t100, t125, t128, t171, t953) run in
      phase 2 — they need a build
- [ ] 1.3 `node_editor.rs` 1299, 1441: a cut head's label and a cut chip's name — `"<name>: <hint>"` through
      `hint_when`, under the check "the label was cut" (`Galley::elided`), the name alone beyond the strip's room;
      t5101 (`src/apps/kt-app/src/node_editor_tests.rs`), with its PATH, with a name under 22 letters on a chip
- [ ] 1.4 `morpher_editor.rs` 138 and `fx_registry.rs` 843, 845, 999: the morpher's cut source name and a preset's cut
      name — on its button, in the caption under its picture in the Presets row, on a single-effect preset's cell under
      its effect's card; t5102 (`src/apps/kt-app/src/reach_tests.rs`), with
      its PATH; `preview_cell` answers one small struct with `caption_elided`, and its three call sites (843, 946,
      999) ask it the same way (the design's D2 — the re-check's A7)

## 2. The hash

- [ ] 2.1 `ffmpeg_setup.rs` 954, 976–978: under the sentence before the download and under the line after the success —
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
- [ ] 2.2 `short_hash`'s doc (`ffmpeg_setup.rs:782–783`: "the full value goes into the hover") changes with the code

## 3. The guard and the paper

- [ ] 3.1 t4613: `BARE_POPUPS` 7 → 0, red on the old code; `CALLS_SEEN` raised to the count the tree then has
- [ ] 3.2 The measurement of the catalog's words in a cell (the design's D6, row 1202), once: every variant's and
      kind's name of the five catalogs laid out in the Small size against `CELL_DRAW_W`; the count of those that are
      cut goes into the row and the report — no test is kept for it
- [ ] 3.3 What's new (kt26.12, in the person's words); the design notes in `openspec/specs/ui-reach/design.md`
      (316–317: "the full value in the hover"); the deltas into `openspec/specs/ui-reach/spec.md` at the archive
      (1404 and 1428 say "in the hover" today) — the review's A3; row 1200 "fixed in dot-memo-popups"
- [ ] 3.4 The host runs (the whole crate; the wine stand-ins need nothing here: no picture is read); `windows-test.sh
      --check` (the FFmpeg window is where a Windows user meets it); the report with the checklist walk — the **Copy**
      button has its place in it (rule 10: its hint)
