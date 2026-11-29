# Tasks: edit-versions

> DESIGN ONLY until the owner answers Q1 (`proposal.md`). Pairs with `speech-voiceover` (D11: one
> script, both cuts), `frame-format-variants` (render rows version × format) and
> `chapters-from-markers` (chapters of the rendered version). Tests reserved: t4370–t4389.

## 0. Notes first

- [x] 0.1 F-PRJ-001 refreshed (2026-11-20): the short-from-long recon, the per-piece link, verdict revised
- [x] 0.2 proposal, design (D1–D15, class walk, callers walk), deltas `edit-versions`, `compositions`, `project-format`, `export`, `ui-reach`; `openspec validate edit-versions --strict`
- [ ] 0.3 the planned row in "What OTIO export loses" (`docs/ktprompts/v26.10-index.md`, text in design D12) — by the parent session
- [ ] 0.4 the owner's answer Q1 in `docs/user-feedback.md`, folded into the design

## 1. Stage A — the model

- [ ] 1.1 kt-model: `EditVersion`, `VersionId`, `swap_version`, `version_as_root`, `version_name`, `limit`; t4370
- [ ] 1.2 `Project::containers()` and every whole-document walk through it; the scanning guard; `remove_unused_sequences` and `RemoveMedia` count versions; t4371
- [ ] 1.3 t426 extended to `EditVersion` (exhaustive destructuring of three structures); t4372
- [ ] 1.4 `TimelineModel::set_version`, `Snapshot.version`, undo returns to the version; `apply_across`; t4373, t4375
- [ ] 1.5 commands `AddVersion`, `DuplicateVersion`, `RenameVersion`, `RemoveVersion`, `SetVersionLimit`, `SendToVersion`; validate; t4374
- [ ] 1.6 format by content, round trip, an older reader refuses; t4376, t4377

## 2. Stage B — the program

- [ ] 2.1 `player_project()` from the current version; t456b/t554 extended; t4381
- [ ] 2.2 the version crumb and its menu, Edit menu items, Send to version; t4382
- [ ] 2.3 the version raster in Project settings; t4388
- [ ] 2.4 the length limit mark and the render-list warning; t4383
- [ ] 2.5 the render section "What to render", names, region rule, overwrite per file; t4379
- [ ] 2.6 chapters from the rendered version's markers (with `chapters-from-markers`); t4384
- [ ] 2.7 shared voice sentences across versions (with `speech-voiceover` D11); t4385
- [ ] 2.8 kt-otio one version per file; kt-cli `--version`; t4378, t4380
- [ ] 2.9 live scenario `edit_versions`, idle scene with two versions; t4386, t4387

## 3. Close

- [ ] 3.1 What's new (design's planned line); F-PRJ-001 → `CAPABILITY: openspec/specs/edit-versions/`
- [ ] 3.2 idle measurement on a project with heavy effects in both versions
- [ ] 3.3 `scripts/finish.sh` (orchestrator), version in the report
