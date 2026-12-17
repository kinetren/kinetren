# Tasks: wand-follow

> Go 2026-12-08 (orchestrator), base orch `af0b536f`. Tests t4620–t4629 (features-slow's block t4620–t4639). The matcher is
> `point-tracker` D3's and is built here, in kt-fx `track.rs` (S1); point-tracker calls it.
> Stages, each a commit and its review: S1 (1.1), S2 (2.1), S3 (2.2–2.3, an event), S3b (2.4, a track and a composition),
> S4 (3.x).

## 1. The follow step
- [x] 1.1 kt-fx: the luma pyramid and ZNCC step of `point-tracker` D3 as one shared function; the region box template
  (D1.1), the colour re-find (D1.3), the lost rule (D1.4); t4620 (`src/libs/kt-fx/tests/wand_follow.rs`)

## 2. The path
- [x] 2.1 kt-model: `Seed.follow` (default true, written when false), the creation key (D2), the format by content; t4621
  (`src/libs/kt-model/tests/masks.rs`)
- [x] 2.2 kt-engine: half-spans from the keys (D2), the path cache with its key, the byte bound on the ledger
  (`WandPaths`) and the disk tier (D3, the folder's `Paths` tenant); the seeds at a frame read the path; t4622, t4622b
  (`src/libs/kt-engine/tests/wand_follow.rs`)
- [x] 2.3 the pass: a Background job with its own offline source, at-rest start, cancel and restart on an edit, the
  wait while playing said, the order and coverage, the export's wait and progress (D4); t4623, t4624, t4624b
  (the export: t4624b, the window's phase t4631)
- [ ] 2.4 S3b (D8.1): a composition instance's wand and a wand on an event under a time-warping effect follow — each
  frame of the pass composes the event's sub-composite and reads it back once (the offline executor), the path per
  timeline frame, keyed by `plan_key`; a track's wand stays static (D8.2); measured on the heavy showcase (the pass's time per frame, the composites it adds);
  t4627–t4629 (`src/libs/kt-engine/tests/wand_follow.rs`)

## 3. Interface and close
- [x] 3.0 the opener: kt-app sets the player's `wand_follow::Config` (its sources' factory, the project's cache folder)
  and hands `ExportBackends::wand` to the render dialog and Save frame; the poster and the effect cells read the
  player's store; kt-cli's export/render and preview/pause-scan hand its opener — the offline-path walk of D4
  (spec-engine's N1 on S3)
- [x] 3.1 the row's switch, progress and lost mark (its hint says what to do: a key where the light changed, or a wider
  tolerance — spec-engine's N1 on S2: past the tolerance the colour takes no region and the seed is lost by D1.4), the seed path on the paused preview, i18n ×5; t4625
  (`src/apps/kt-app/src/mask_tests.rs`, PATH); live step in `wand`; the seed keyed at its click (`key_new_seed`); the
  overlay's seeds on their paths; the effect cells keyed by the store's generation (spec-engine's note on 3.0)
- [x] 3.1b (D8.4, D8.5; before 3.1 merges): the pass publishes `unfollowed` with its reason for a wand it skips; the
  row greys the switch and says why in its hover; a track's wand row's hover says it stands still and where tracking
  is made; one catalog key per reason ×5; t4625 gains the track case and a composition instance case
- [ ] 3.2 idle check on the heavy showcase with a following wand on an event and a static wand on a track (D8.2: no
  pass work for it, no repaint from either); t4626. With it spec-features' advisories on 3.1 (3a94fdaa): A1 the paused
  path's polylines memoized per revision (D5 promises no allocation per repaint), A2 the row keeps the width of
  "…100 %" and of the lost mark so it does not wrap and unwrap while the pass lays (rule 3), A3 the effect cells take the
  store's generation only for a scene with a following wand
- [ ] 3.3 What's new; F-MSK-010 verdict; kkt-26.12.05 H23 row; the OTIO lost-list row
