# Tasks: second-source-input

> DESIGN ONLY until the orchestrator's go. After `fx-graph-dag` is archived. Tests t4395–t4399.

## 1. Contract and model
- [x] 1.1 `SourceDecl`, `SourceRef`, sources on slots, generators and a track's device half; the refusals; t4395 (`src/libs/kt-model/tests/sources.rs`)
- [x] 1.2 the import door's fixes for the removed rows; the plain reader refuses with the item's name; t4396 (`src/libs/kt-otio/tests/legacy_import.rs`) — Datamosh done (D8), the compressor key done (D9), the generators' track done (D10)

## 2. Engine
- [ ] 2.1 sources as reads (picture: event, track, instance, place; sound: into the key mix); "none" past the source; t4397 (`src/libs/kt-engine/tests/stream_stage.rs`) — the stream's picture (event, track, place) done; the compressor's key from a track, a place or an event and the generators' Hears done (D9, D10); an instance's sound and "raw" sound next

## 3. Interface and close
- [ ] 3.1 the source dot, the pick gesture, the source box, hints; t4398 (`src/apps/kt-app/src/node_editor_tests.rs`, PATH); live step — dot, pick (event, track header), box (Raw, This place, cross), the generator's Hears done (D11), t4398 and t4399's generator part; the live step, a bin card / band target and the box's double click next
- [ ] 3.2 Datamosh, the compressor, the reactive generators, the device half moved onto sources; t4399 (`src/apps/kt-app/src/reach_tests.rs`)
- [ ] 3.3 What's new (a breaking change, the import door named); F-CMP-006 verdict; registry G1 — What's new (kt26.12), F-CMP-006's verdict line and G1's row written; the box closes when 3.2 lands
