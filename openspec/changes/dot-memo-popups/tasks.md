# Tasks: dot-memo-popups

> fx-graph. Phase 1 (2026-12-17): proposed, nothing built. Phase 2, after the orchestrator's "builds allowed":
> every new test is shown red on the old code first. Tests t4640–t4643; t4613 and t950 change their numbers and words.

## 1. Hints and names to the status line

- [ ] 1.1 `fx_registry.rs` 861, 873: the factory preset's button and **Delete** give their catalog hint through
      `hint_into`; t4640 (`src/apps/kt-app/src/reach_tests.rs`), with its PATH
- [ ] 1.2 `node_editor.rs` 1299, 1441: a long head's label and a long chip's name — `"<name>: <hint>"` through
      `hint_when`, under the length check; t4641 (`src/apps/kt-app/src/node_editor_tests.rs`), with its PATH
- [ ] 1.3 `morpher_editor.rs` 138 and `fx_registry.rs` 845: the morpher's long source name and an elided preset's
      name in the status line; t4642 (`src/apps/kt-app/src/reach_tests.rs`), with its PATH

## 2. The hash

- [ ] 2.1 `ffmpeg_setup.rs` 870, 894: the whole SHA-256 under the sentence as one selectable line, before the
      download and after the success; the window's least width holds it (D3); t4643
      (`src/apps/kt-app/src/reach_tests.rs`, the scenes of t950 and t952), with its PATH, in a left-to-right language
      and in Arabic; t950's THEN made true

## 3. The guard and the paper

- [ ] 3.1 t4613: `BARE_POPUPS` 7 → 0, red on the old code; `CALLS_SEEN` raised to the count the tree then has
- [ ] 3.2 What's new (kt26.12); the design notes in `openspec/specs/ui-reach/design.md`; row 1200 "fixed in
      dot-memo-popups"; the deltas into `openspec/specs/ui-reach/spec.md` at the archive
- [ ] 3.3 The host runs (the whole crate; the wine stand-ins need nothing here: no picture is read); `windows-test.sh
      --check` (the FFmpeg window is where a Windows user meets it); the report with the checklist walk
