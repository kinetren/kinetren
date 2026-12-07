# Tasks: save-frame

> Q1 (b with an optional sync) and Q2 (a) answered 2026-11-30 (G20, G21); D13 is the sync. Takes the shown target from
> `edit-versions` and `frame-format-variants` when they exist; works without them on the project's
> raster. Tests reserved: t4350–t4359, t4392–t4394.

## 0. Notes first

- [x] 0.1 F-EXP-011 written (2026-11-20): the preview-size trap of five editors
- [x] 0.2 proposal, design (D1–D12, class walk, callers walk), deltas `export`, `ui-reach`; `openspec validate save-frame --strict`
- [x] 0.3 the owner's answers Q1–Q2 folded into the design (D13)

## 2b. Stage C — the still in the bin and its sync (D13)

- [x] 2b.1 "Into the bin", `MediaRef.still_of`, the frames folder; format by content; OTIO in `metadata["kt"]`
- [x] 2b.2 the moment's key compared on a revision; the changed mark, Update the frame; automatic at rest; t4392, t4393
- [x] 2b.3 a still inside its own moment; t4394

## 1. Stage A — the still

- [x] 1.1 kt-engine `still`: `render_still` over the export pass; no device → the export's error; t4350
- [x] 1.2 `encode_still` PNG/JPEG, no clock chunks, deterministic; t4351
- [x] 1.3 kt-cli `frame` (sizes, `--format`, `--version`, `--force`); t4355

## 2. Stage B — the program

- [x] 2.1 `Cmd::SaveFrame`, keys per style, the preview menu, File → Export, one body; t4353
- [x] 2.2 `frame_file_name`; t4352
- [x] 2.3 the job, the hint, the overwrite question, failure leaves no file; t4354, t4359
- [x] 2.4 (the project or the composition entered, the frame displayed; the version and the frame format wait on `edit-versions`, `frame-format-variants`) the shown target (version, format, composition entered, the frame displayed while playing); t4356
- [x] 2.5 live scenario `save_frame`; idle after a save; t4357, t4358

## 3. Close

- [x] 3.1 What's new (design's planned line); F-EXP-011 → `CAPABILITY: openspec/specs/export/` (frozen form)
- [ ] 3.2 idle measurement on a project with heavy effects
- [ ] 3.3 `scripts/finish.sh` (orchestrator), version in the report

## 4. Follow-up (registered, not this change)

- [ ] 4.1 spec-features' A6 (2026-12-07): every update leaves its `<stem>@<key>.png`, and none is removed; automatic
  updates after each edit and rest add megabytes per 1080p PNG over a session. At save or close, collect the keyed files
  of the frames folder that neither the document nor any undo snapshot names. A found-defects row of its own at merge
  (the number is taken on the merged tree).
