# Tasks: save-frame

> DESIGN ONLY until the owner answers Q1–Q2 (`proposal.md`). Takes the shown target from
> `edit-versions` and `frame-format-variants` when they exist; works without them on the project's
> raster. Tests reserved: t4350–t4359.

## 0. Notes first

- [x] 0.1 F-EXP-011 written (2026-11-20): the preview-size trap of five editors
- [x] 0.2 proposal, design (D1–D12, class walk, callers walk), deltas `export`, `ui-reach`; `openspec validate save-frame --strict`
- [ ] 0.3 the owner's answers Q1–Q2 in `docs/user-feedback.md`, folded into the design

## 1. Stage A — the still

- [ ] 1.1 kt-engine `still`: `render_still` over the export pass; no device → the export's error; t4350
- [ ] 1.2 `encode_still` PNG/JPEG, no clock chunks, deterministic; t4351
- [ ] 1.3 kt-cli `frame` (sizes, `--format`, `--version`, `--force`); t4355

## 2. Stage B — the program

- [ ] 2.1 `Cmd::SaveFrame`, keys per style, the preview menu, File → Export, one body; t4353
- [ ] 2.2 `frame_file_name`; t4352
- [ ] 2.3 the job, the hint, the overwrite question, failure leaves no file; t4354, t4359
- [ ] 2.4 the shown target (version, format, composition entered, the frame displayed while playing); t4356
- [ ] 2.5 live scenario `save_frame`; idle after a save; t4357, t4358

## 3. Close

- [ ] 3.1 What's new (design's planned line); F-EXP-011 → `CAPABILITY: openspec/specs/export/` (frozen form)
- [ ] 3.2 idle measurement on a project with heavy effects
- [ ] 3.3 `scripts/finish.sh` (orchestrator), version in the report
