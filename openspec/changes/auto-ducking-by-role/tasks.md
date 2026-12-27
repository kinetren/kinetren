# Tasks: auto-ducking-by-role

> Revision 4 (2026-11-29): Q74 answered (E1, E2); nothing waits. Tests: t3911–t3918, t4300.

## 0. Notes

- [x] 0.1 note F-AUD-007 (the owner's whole item quoted)
- [x] 0.2 proposal, design (D1–D8, class walk), deltas `audio-fx`, `ui-reach`, `project-format`; planned OTIO row; `openspec validate auto-ducking-by-role --strict`
- [x] 0.3 the owner's answer folded in (revision 4: D3 marks on anything, D9 the gestures)

## 1. Model and format

- [x] 1.1 `Role` (built-in and custom, with colour) on events, tracks, range markers and areas; `SidechainKey::Set`; `Ducking` rules with role lists; `role_spans` indexed; cycle refusal; t3914
      (applied 2026-12-28, agent-ducking-1, red first at feab23877 — kt-model 339 run, 337 passed, the two named reds — green at 25b009e88, kt-model whole 339/339, clippy clean of new warnings. `roles.rs`:
      `RoleDef` (name + colour) and the built-ins Dialogue/Music/Effects/Ambience/Title; `role: Option<String>` on `ClipEvent`, `Track`, `MarkedArea` — serde defaults, old files byte for byte; `Ducking`
      on an audio track with `ContentRule {reduce_db, fade_ms, key}` and the title rules `Vec<TitleRule>` (D3's "several may stand" — the section's UI presents one default row); commands `SetRole`
      (events, tracks, markers and areas TOGETHER — one undo step), `SetDucking`, `SetRoles` through every exhaustive match (target_rows, touches_render_plan, check_on, mutate_on, Band::after_batch);
      `marked_spans`/`merge_spans`/`role_spans`/`RoleSpans` (the index the band and the envelope build per revision), `marked_count`, `effective_role`; `ducking_cycle` wired into `check_on`, refusing
      with `SidechainCycle` naming the track (t3914), direct self-listing with `SidechainKeyInvalid`; guards t3914b (addresses), t3914c (the role travels: markers Section and back to Mine, split keeps
      it, one undo step), t3914d (spans, the strict `2 × fade` merge, count, index). THE GROUND MOVED: (1) a range marker's role is `MarkerKind::Section { role }` — marker-kinds landed it ahead of
      this change, `role_spans` reads it and `SetRole` sets it; no second marker field. (2) `SidechainKey::Set` — since second-source-input the CHAIN keys are a slot's source (`SourceRef`);
      the ducking content key is its own `KeySet { tracks, roles }` on `Ducking.content`; the R.65 compressor and its single-track slot-source key stand untouched. (3) "−∞" for `reduce_db` carries
      as the house's floor −60 dB = exact silence (`REDUCE_FLOOR_DB`, `EVENT_GAIN_FLOOR_DB`'s rule; JSON holds no infinities); below it `DuckingRange` refuses. (4) program-loudness-levels 5.x landed
      after this design was written: the computed levels/aims are a separate machine — the ducking rules touch neither `levels` nor `gain_db` (t4540's two-layer rule stands); the band of D5 is task
      2.4's. (5) the default of a fresh `Ducking` is NO title rules — nothing is guessed (D9); `TitleRule::titled()` (roles [Title], Leave, 400 ms) is the shape the section's first row starts from,
      and Raise's default amount +6 is the combo's, task 3.1's)
- [x] 1.2 format by content; R.65 projects unchanged; t3918
      (applied 2026-12-28, same branch: `PROJECT_FILE_VERSION_DUCKING = 22` by `Project::has_ducking` — roles on events/tracks/areas, the palette, the rules; a range marker's role rides
      `has_marker_kinds` (its `Section` kind is not the person's own, format 12 already). `PROJECT_FILE_READS` raised to 22; t5115's ceiling line updated to name it, the way its own landing named
      LEVELS. t3918: an R.65 project (a compressor keyed by one track on a slot source) round-trips byte-equal under the new build and its version stays under 22; the roles project reads back equal;
      a reader of the previous ceiling refuses naming the version (TooNew). THE GROUND MOVED: (6) the OTIO door carries none of this yet — the "What OTIO export loses" row is written for today's
      export (a range marker's Section kind rides marker-kinds' `metadata["kt"]["kind"]` envelope; roles and the rules are dropped, a foreign editor plays the background flat); D6's "in
      `metadata["kt"]`" for the rest lands with a later section — the tasks name no OTIO task, and the row says so honestly)

## 2. Engine

- [ ] 2.1 the key mix of several tracks and roles; the content rule's closed-form mapping; t3911
- [ ] 2.2 the title envelope (raise, mute, only-in-titles); t3912
- [ ] 2.3 the hand level summed after the automatic gain; t3913
- [ ] 2.4 the band analysis cached by content

## 3. Interface

- [ ] 3.1 the section, Details dimmed, user_store defaults; i18n ×5; t3915
- [ ] 3.1a the marking gestures of D9 (header chip, selection's Role menu, Mark the region as, the brush, `Role 1…5` commands unbound), the role strip; t4300
- [ ] 3.2 the band mesh, Convert to volume curve; t3916, t3917; live `ducking_roles`
- [ ] 3.3 idle measured on a heavy project

## 4. Close

- [ ] 4.1 What's new; F-AUD-007 verdict; registry N3 and B5 moved
- [ ] 4.2 `src/scripts/finish.sh` (orchestrator), version in the report
