# Tasks: chapters-from-markers

> DESIGN ONLY until the owner answers Q1 (`proposal.md`). Tests reserved: t4360–t4369.

## 0. Notes first

- [x] 0.1 F-EXP-012 written: Premiere, Resolve, FCP, VEGAS, AE, Kdenlive, Shotcut; YouTube's rules read 2026-11-20
- [x] 0.2 proposal, design (D1–D12, class walk, callers walk), deltas `export`, `project-format`, `ui-reach`; `openspec validate chapters-from-markers --strict`
- [ ] 0.3 the planned row in "What OTIO export loses" (`docs/ktprompts/v26.10-index.md`, text in design D7)
- [ ] 0.4 the owner's answer Q1 in `docs/user-feedback.md`, folded into the design

## 1. Stage A — the model

- [ ] 1.1 `MarkerKind::Chapter` (after `marker-kinds`), `SetMarkerKind`, the copy/paste/move paths; t4360
- [ ] 1.2 `chapters::list`, `youtube_text`, `YOUTUBE_RULES`, findings; t4361, t4362
- [ ] 1.3 `has_chapter_markers`, the next free version in `version_for`; kt-otio `metadata["kt"]`; t4365, t4366

## 2. Stage B — the file

- [ ] 2.1 kt-ffmpeg: `av_mallocz` in the required table, `OutputFormat.chapters`, chapters before the header, `probe_output` reads them; t4363 on every major the CI builds (WebM verdict pinned)
- [ ] 2.2 kt-engine: the export's list for its range, the `chapters` key; t4364
- [ ] 2.3 kt-cli `chapters`, `--set chapters=off`; t4368

## 3. Stage C — the interface

- [ ] 3.1 the marker menu "Chapter" and "Copy chapter list (…)", the chapter flag drawing, the status hint; i18n ×5
- [ ] 3.2 the render window's Chapters line, findings, "Add a chapter marker at the start", the finished summary; t4367
- [ ] 3.3 live scenario `chapters` (t4369), a screenshot per step

## 4. Close

- [ ] 4.1 idle: t2813 extended to a project with chapter markers
- [ ] 4.2 What's new (D12); F-EXP-012 verdict → `CAPABILITY: openspec/specs/export/` frozen form
- [ ] 4.3 `src/scripts/finish.sh` (orchestrator), version in the report
