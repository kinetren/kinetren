# Tasks: second-source-input

> DESIGN ONLY until the orchestrator's go. After `fx-graph-dag` is archived. Tests t4395–t4399.

## 1. Contract and model
- [x] 1.1 `SourceDecl`, `SourceRef`, sources on slots, generators and a track's device half; the refusals; t4395 (`src/libs/kt-model/tests/sources.rs`)
- [x] 1.2 the import door's fixes for the removed rows; the plain reader refuses with the item's name; t4396 (`src/libs/kt-otio/tests/legacy_import.rs`) — Datamosh done (D8), the compressor key done (D9), the generators' track done (D10)

## 2. Engine
- [x] 2.1 sources as reads (picture: event, track, instance, place; sound: into the key mix); "none" past the source; t4397 (`src/libs/kt-engine/tests/stream_stage.rs`) — the stream's picture (event, track, place) done; the compressor's key from a track, a place or an event and the generators' Hears done (D9, D10); an instance's sound and "raw" sound are D10's "Not yet", left out of this change The cycle rule is exact (spec-engine's review of J7, R1–R3, found-defects 1163): (event, slot) nodes, a row read within the reader's extent, a stream reads its source up to the source's first stream slot, a raw read is no edge; t3654, t4395's cycle case moved onto two keys (two Datamosh reading each other are no cycle). After spec-engine's review of source-cycle-exact: the reader's window is its played extent, a crossfade's handles included (C1, t3654); track stages need no nodes, as no event reads a track stage's output (C2); the rule and its proof are D13 (C3) (archived 2026-12-01 by the orchestrator's order)

## 3. Interface and close
- [x] 3.1 the source dot, the pick gesture, the source box, hints; t4398 (`src/apps/kt-app/src/node_editor_tests.rs`, PATH); live step — done (D11): dot, pick (event, track header, a composition's card), box (Raw, This place, cross, double click), live `datamosh`, `gen_reactive`, `track_sound`
- [x] 3.2 Datamosh, the compressor, the reactive generators, the device half moved onto sources; t4399 (`src/apps/kt-app/src/gen_audio_tests.rs`, `node_editor_tests.rs`) — the device half by option (a) (D11)
- [x] 3.3 What's new (a breaking change, the import door named); F-CMP-006 verdict; registry G1 — What's new kt26.12, F-CMP-006 `candidate` with the work's line, G1 `partial` (what is left: 2.1's instance picture and raw sound)
