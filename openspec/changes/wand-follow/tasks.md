# Tasks: wand-follow

> DESIGN ONLY until the orchestrator's go. Base orch `bca9f4ce`. Tests t4448–t4454. The matcher is `point-tracker` D3's;
> whichever change lands first builds it in kt-fx.

## 1. The follow step
- [ ] 1.1 kt-fx: the luma pyramid and ZNCC step of `point-tracker` D3 as one shared function; the region box template
  (D1.1), the colour re-find (D1.3), the lost rule (D1.4); t4448 (`src/libs/kt-fx/tests/wand_follow.rs`)

## 2. The path
- [ ] 2.1 kt-model: `Seed.follow` (default true, written when false), the creation key (D2), the format by content; t4449
  (`src/libs/kt-model/tests/masks.rs`)
- [ ] 2.2 kt-engine: half-spans from the keys (D2), the path cache with its key, the byte bound on the ledger
  (`WandPaths`) and the disk tier (D3); the seeds at a frame read the path; t4450 (`src/libs/kt-engine/tests/wand_follow.rs`)
- [ ] 2.3 the pass: a Background job with its own offline source, at-rest start, cancel and restart on an edit, the
  wait while playing said, the order and coverage, the export's wait and progress (D4); t4451, t4452

## 3. Interface and close
- [ ] 3.1 the row's switch, progress and lost mark, the seed path on the paused preview, i18n ×5; t4453
  (`src/apps/kt-app/src/maskctl_tests.rs`, PATH); live step in `wand`
- [ ] 3.2 idle check on the heavy showcase with a following wand on an event and on a track; t4454
- [ ] 3.3 What's new; F-MSK-010 verdict; kkt-26.12.05 H23 row; the OTIO lost-list row
