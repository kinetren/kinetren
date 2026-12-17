# Tasks: wand-follow

> Go 2026-12-08 (orchestrator), base orch `af0b536f`. Tests t4620–t4629, t4635, t4636 (features-slow's block t4620–t4639). The matcher is
> `point-tracker` D3's and is built here, in kt-fx `track.rs` (S1); point-tracker calls it.
> Stages, each a commit and its review: S1 (1.1), S2 (2.1), S3 (2.2–2.3, an event), S3b (2.4, a composition and a
> time-stretch effect — a track stays static, D8.2), S4 (3.x).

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
- [ ] 2.4 S3b (D9; the reviewer's three answers of 2026-12-17, `docs/reviews/wand-follow-s4-3.2-design.md`): a
  composition is a source. (a) kt-gpu: the pass's engine — a sibling of the offline engine of its own — and ONE door
  for the picture (`wand_read`, reached by the pass and the live plan alike through `VideoGpuExec`); kt-app and kt-cli
  hand it through one kt-gpu function; `park_offline_engine` parks it. (b) kt-engine, the composition: the nest's
  construction lifted out of `layer_src` into one function both call; the pass composes the instance's picture per
  frame of its own time with sources of its own, one composite and one readback, then a look at the stop and the
  build; the key = `instance_content` + the identities of the media the composition reads, nothing of the instance's
  timing (D9.2); the sub-plan reads the store and the pass walks the composition's own clips (D9.1); a source the
  pass cannot open → `unfollowed` with a reason. (c) kt-engine, the time-stretch event: one mapping for three asks
  (`clip_frame_keys`), the warp's span as the material window, the tick floored to the grid; `Unfollowed::TimeWarp`
  goes; the `TimeWarp` declaration's doc says the rule (D9.3). (d) the readers: the four editors and the overlay in
  D4's list (done in the design, D9.5). (e) an inner span's place in the pass: keyed and laid on its
  composition's grid, ordered by the root ticks of the instance nearest the playhead; an export lays the missing
  spans of each composition whose instance the range touches (D9.1). (f) i18n ×5: `follow_off_composition` changes
  its words, `follow_off_warp` goes, `follow_off_executor` is new (D9.7); t125, t100, t128, t171. **Red first:**
  t4627, t4628 and t4636 are red on the code before by construction (both owners are `unfollowed` today, and the
  sub-plan gets no paths) — shown so, then green. t4627 (`src/libs/kt-engine/tests/wand_follow.rs`: the instance —
  three frames within one analysis pixel, one readback a pass frame, under the composition's key; one case: the
  instance under Slowed reads the same path; needs a device: skips with its reason, red under `KT_REQUIRE_GPU=1`),
  t4628 (the time-stretched event: the same three frames, no composite and no readback, under the file's key, shared
  with an unwarped event, alive after a restart; the blend case; runs wherever a decoder does), t4636 (an event's
  wand inside a composition: the instance's three frames within one analysis pixel, no composite and no readback,
  the file's key — the review's F1), t4629 rewritten (unfollowed only without an executor; a track's wand reads
  nothing), t4635 (the key: inside re-lays, beside does not, two instances read one path, equal after a load);
  kt-app t4625's composition case flips (the switch on, the progress and "Lost at" as for a file). Measured on the
  heavy showcase: the pass's time a frame for an instance's wand beside a file's, the composites it adds, and the
  builds the second renderer adds (D9.4's numbers)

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
- [ ] 3.2 idle check on the heavy showcase with a following wand on an event, a following wand on a composition's
  instance (the case that can ask work at rest, D9.4) and a static wand on a track (D8.2: no pass work for any of
  them, no repaint from any); t4626; live `idle` takes the three wands. With it spec-features' advisories on 3.1
  (3a94fdaa): A1 the paused path's polylines memoized per revision (D5 promises no allocation per repaint), A2 the row
  keeps the width of "…100 %" and of the lost mark so it does not wrap and unwrap while the pass lays (rule 3), A3 the
  effect cells take the store's generation only for a scene with a following wand
- [ ] 3.3 What's new (the line of D9.7, corrected by the review); F-MSK-010 verdict (the card's Cons line is
  corrected already; `status`, `tests` and the verdict with the code); the owner's row that cites H23 (its words in
  D9.7, numbered by the orchestrator — `docs/owner-checks.md` has C rows only, and C20 asks of a track's wand what
  D8 made still); the OTIO lost-list row
