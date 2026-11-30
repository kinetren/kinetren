# Tasks: edit-versions

> Revision 2 (2026-11-30, G14). After `frame-format-variants` and `shared-events`. Tests t4370–t4389.

## 1. Deliverables
- [ ] 1.1 `Sequence.deliverable`, `Sequence.markers`, never unused, the card's mark; t4370 (`src/libs/kt-model/tests/versions.rs`)
- [ ] 1.2 "Make a version…" and "Send to ▸": shared pieces by default, copies on choice, the main edit unchanged; t4371, t4372
- [ ] 1.3 the render list of the project and deliverables × formats; names; t4373 (`src/apps/kt-app/src/layout_tests.rs`), t4374 (`src/libs/kt-engine/tests/versions_render.rs`)

## 2. Adaptive
- [ ] 2.1 `Context`, `in_context` (from `in_format`), a shared piece resolved per place; t4375 (`src/libs/kt-model/tests/context.rs`)
- [ ] 2.2 units and anchors for every picture event; t4376
- [ ] 2.3 text rules: share of the short side, safe wrap, readable floor, inside the safe area, "does not fit" in the render list; t4377 (`src/libs/kt-media/tests/title_context.rs`)
- [ ] 2.4 context overrides (the framing table widened), "Only here", formula variables; t4378, t4379
- [ ] 2.5 the walk's rows (D7): cameras' coverage rule, grids by override, subtitles anchored; t4380

## 3. Interface, format, close
- [ ] 3.1 the dialog, the anchor control, "Only here"; t4381 (`src/apps/kt-app/src/reach_tests.rs`, PATH); planned live scenario `edit_versions`
- [ ] 3.2 format by content; OTIO export all; t4382 (`src/libs/kt-model/tests/project_file.rs`), t4383 (`src/libs/kt-otio/tests/versions.rs`)
- [ ] 3.3 idle with a deliverable on a heavy project; t4384 (`src/apps/kt-app/src/idle_tests.rs`); What's new; F-PRJ-001; registry G14, C8
