# Tasks: project-scale

> Q70 b (a streaming file) and Q71 a (the chain table) answered 2026-11-30 (G4, G3). Tests: t3924–t3931, t4410–t4412.

## 0. Notes

- [x] 0.1 proposal, design (D1–D6), delta `project-format`; `openspec validate project-scale --strict`
- [x] 0.2 the owner's answers folded in (D4 streaming, D3 the table)

## 1. Measure

- [ ] 1.1 `kt-cli scale` (shapes, sizes, the nine paths); t3929
- [ ] 1.2 the release table at 10 k / 100 k / 1 M into design revision 2; found-defects rows (block 1100–1149) for every path over the budget or non-linear

## 2. File

- [ ] 2.1 the single typed parse with the version peeked; the borrowing envelope; t3924, t3925
- [ ] 2.2 the chain table on write, expansion on read, the version by content; t3926, t3927
- [ ] 2.3 OTIO export expands; t3928
- [ ] 2.4 growth guards; t3930, t3931
- [ ] 2.5 the table re-measured after 2.1–2.2 (the owner's 10 k × 100 case: size and read time)

## 2b. Streaming (D4)

- [ ] 2b.1 the layout: header, chunks, index with hashes; the import door for older files; t4412
- [ ] 2b.2 the streamed open (the view's chunks first, the index lane, hatched stretches), edits waiting for their chunk; t4410, t4411
- [ ] 2b.3 the save copying unchanged chunks; determinism

## 3. Close

- [ ] 3.1 What's new (a project with many copies saves smaller and opens faster); registry C2a, C2c moved
- [ ] 3.2 `src/scripts/finish.sh` (orchestrator), version in the report
