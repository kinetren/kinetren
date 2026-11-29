# Tasks: project-scale

> Revision 2 (2026-11-30): the owner answered Q70 (b, streaming) and Q71 (a). Tests: t3924–t3931, t4184–t4188.
> ORDER: after `project-extension-ktren` (released alone); released together with `fractional-frame-rate`, the file version
> raised once to 12 (design D7). Task 1 needs nothing else.

## 0. Notes

- [x] 0.1 proposal, design (D1–D9), delta `project-format`; `openspec validate project-scale --strict`
- [x] 0.2 the owner's answers folded in (revision 2: D2 records, D3 chains, D4 view first, D6 import, D7 with `.ktren` and the tick)

## 1. Measure

- [ ] 1.1 `kt-cli scale` (shapes, sizes, every path of D1); t3929
- [ ] 1.2 the release table at 10 k / 100 k / 1 M on today's format into design revision 3; found-defects rows (from 1077) for every path over the budget or non-linear

## 2. File

- [ ] 2.1 the record writer (D2: fixed key order, sorted events, curve chunks, borrowed project, paths through a map) and the one-pass typed reader with the version from line 1; t3924, t3925, t811, t822, t4187
- [ ] 2.2 chain records on write, expansion on read; t3926, t3927; OTIO writes in full, t3928
- [ ] 2.3 the version 11 reader moved into the import door with the recents', last project's and recovery's one click; `is_project_file` on line 1; t812, t4186
- [ ] 2.4 growth guards; t3930, t3931

## 3. Opening

- [ ] 3.1 the view search (binary search over lines, `longest`, reels placed in the window, the order check); t4184, t4185
- [ ] 3.2 kt-app: the view's project, the whole on a background thread, the replacement, edits and Ctrl+S waiting with progress, no autosave or undo from the view; the remembered view per path in the data folder; t4188 and its live scenario
- [ ] 3.3 the table re-measured after 2–3 (the owner's 10 k × 100 case: size, view and whole times); paths still over budget get rows

## 4. Close

- [ ] 4.1 What's new: a big project opens on its place at once and saves smaller; older builds call the new file "not a project"; old files open through the import once
- [ ] 4.2 registries `v26.10-index.md` C2a, C2c and `kkt-26.11.30-index.md` G3, G4 moved
- [ ] 4.3 `finish.sh` (orchestrator), version in the report
