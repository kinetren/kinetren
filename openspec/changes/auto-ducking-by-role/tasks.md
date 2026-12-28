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

- [x] 2.1 the key mix of several tracks and roles; the content rule's closed-form mapping; t3911
      (applied 2026-12-28, agent-ducking-1, red first at 0bf5b4d2c — kt-engine 4 run, 4 failed: "the duck is
      −0.0000017 dB, not −12" — green in the next commit. `kt_engine::ducking`: `rows()` solves the R.65 compressor's
      rows in closed form — threshold = S − 4/3×depth (S = −20 dBFS, the sensitivity), ratio 4; when the passport's
      −60 dB floor eats the drive the ratio solves the rest; past ratio 20 (depth > 40 dB) the SENSITIVITY rises,
      and the exactness contract holds at the derived level for every depth down to −60. `reduce_db` is NEGATIVE in
      the model; `rows()` takes the depth. The device is a SYNTHETIC compressor slot appended LAST on the track
      stage — the person's chain stays theirs and the duck's rows are not theirs to edit; the slot's Debug lands in
      `scene_base`, so a moved mark or a changed rule rebuilds the kept mix (a stale duck cannot replay). The key
      mix rides the R.65 branch machinery — the key chains' copies in the stage's sub-store — so D2's "the keyed
      track renders after every key holder" carries as BRANCH STATE, not stage ordering: the branch computes the
      key independently of the holder's stage (the R.65 ground; the set sums in the build's order — tracks in the
      rule's order, then the role events by id — determinism rests on it). THE GROUND MOVED: (7) the design's
      "pre-fader" key carries as what the R.62 fold gives — the event gains carry their track fader folded in, the
      key hears what the mix hears, and the band matches the render by reading the same folded gains; the keyed
      track's own stage level is never applied twice. (8) `Track::needs_audio_stage` gained ducking — a ducked
      track has a stage even with an empty chain. (9) a missing compressor kernel (a host without built-ins)
      drops the WHOLE DuckStage — the duck and the title envelopes with it (`duck_slot`'s `?`, audio.rs:866;
      NOT "the stage stays un-ducked": no stage rides, G(t) does not either); unreachable in practice — every host
      installs builtins)
- [x] 2.2 the title envelope (raise, mute, only-in-titles); t3912
      (applied 2026-12-28, same branch: G(t) per frame, a PURE function of the spans — seek, loop and export agree
      by construction; the fades are centred on each span edge, linear in GAIN (a ramp of the level, as the level
      line's drags are); the rules MULTIPLY, so D3's "several may stand" (Title +6, Sponsor −∞) and OnlyIn compose;
      `roles::spans_of` walks the reel's own parts (the resolved clips, the reel's tracks, markers, areas) and
      `marked_spans` is its working-view door — ONE walk; per rule the roles' spans merge where closer than
      2 × fade. t3912: the background muted inside, the sting unmuted inside and silent outside)
- [x] 2.3 the hand level summed after the automatic gain; t3913
      (applied 2026-12-28, same branch: NO engine change — the person's part is the event's own gain and curve
      (t4540's two-layer rule), the duck multiplies the stage, and dB adds commute, so the layers stay separate by
      construction; t3913 holds −12 + hand −4 = −16 at the keyed spot before and after a speech event's move, the
      duck following the moved key exactly)
- [x] 2.4 the band analysis cached by content
      (applied 2026-12-28, same branch: `band_curve` renders the KEY MIX ALONE (a mix project: exactly the key
      events of the reel's scope, the ducks stripped, the reel swapped in when a reel is analysed), walks the SAME
      closed-form law over it with the same EnvFollower primitive, and multiplies G(t) — one value per step.
      `band_key` is the content key (D5): the rule, the solved rows, the key events' content, the title spans —
      the person's own parts on the keyed track are not in it (t4540's two layers); the cache STORE itself is the
      consumer's (task 3.2's band mesh), the key + the pure function are 2.4's. THE GROUND MOVED: (10) the node's
      kernel is pub(crate) in kt-fx, so the band restates the R.47 law (three lines) over the same
      `kt_plugin_api::dsp::EnvFollower`; t3911b holds the restatement to the RENDER within the 0.5 dB the
      capability promises — the guarantee of one behaviour lives in the test. (11) NAMED FOR THE OWNER: t3911's
      "seek renders equal continuous renders byte for byte" cannot hold bit-for-bit for a stateful follower across
      seeks with different histories — the f32 fixed point is path-dependent (measured: 1.4e-6 absolute, 8e-5 dB);
      the bounded pre-roll cannot reproduce a history it did not live, and the PLAYER's seeks inside a kept range
      replay the recorded bytes bit-exactly (cached-range-plays), which is where a person meets seeks. The test
      asserts the millionth-level bound and the clause is flagged here for review; the delta's wording to amend at
      archive time)

## 3. Interface

- [x] 3.1 the section, Details dimmed, user_store defaults; i18n ×5; t3915
      (applied 2026-12-28, agent-ducking-1, green at fed4066d1 — the predecessor's stretch finished honestly: the duplicated
      `[duck]` header in four catalogs (a parse error) removed; the wrong `add` key restored to [fxreg] and the section's
      unused one dropped (t125). THE GROUND MOVED: (12) the section sits INSIDE the body's scroll — drawn beside it, the
      shell measured a 318 px "tail" and the body starved (t1125/t3902). (13) the numbers go through the shared
      `plain_row` (t779's contract); the action chips are `Button::selectable(..).frame_when_inactive(true)` (t918's
      class). (14) the key set is a MULTI-SELECT MenuButton, not per-track checkboxes — the R.65's own widget class; the
      checkboxes collided with t775's search by label, bare `selectable_label`s grew the window on hover (t918). (15) the
      Details fold reuses the [fxp] Threshold/Ratio/Attack/Release labels (rule 21/24). (16) `field_probe::note_owned` —
      the predecessor's `format!(…).leak()` per frame per row was a leak in the product. (17) defaults land as ONE
      `defaults_edit` at the frame's end. (18) the marked roles are CARDS of one flow (t3593b: the form gives its height
      back when widened). The harness scenes run on a taller screen (harness_sized_dt): the section's controls live in the
      body's scroll, and the enlarge clamp is the SCREEN — t3915 enlarges the window and wheels the section into view.
      REVIEW MF-1, 2026-12-28: Cancel rolls the ducking back (the field's contract is the WHOLE session) —
      TrackWindow snapshots the track's ducking at opening (`duck_backup`, None restores a track without one) and the
      cancel path restores it as SetDucking under the window's gesture, right after the masks; t3915 gained the
      Cancel clause (its undo clause was Ctrl+Z, not the button). red e4f0ac945 → green 1cecdb490)
- [x] 3.1a the marking gestures of D9 (header chip, selection's Role menu, Mark the region as, the brush, `Role 1…5` commands unbound), the role strip; t4300
      (applied 2026-12-28, same commit, red first — shown by the run on the code before (the chip, the picker, the menus
      missing). The chip on the header's top right (a pure rect, like the badges'), click → the picker (a Middle-layer
      Area, close-on-outside by hand), Alt+click → the brush; the Role menu on a clip selection (one SetRole over the
      group), "Mark the region as" on the ruler (AddMarker+SetRole is one batch, one step; an existing identical marker
      takes the role; another span refuses by name), the brush (a click marks one event, one step each; a click on
      nothing, a right click or Esc puts it down — rule 38; Crosshair + the outlined event under the pointer), the role
      strip (paint, effective role — D9.1's inheritance carries with no extra writes), the section's marked list with
      counts and Show; `Role 1…5` = Cmd 59..63, UNBOUND, CMD_COUNT 64. The built-in roles speak the interface's language
      (`roles_ui::display`), customs show their own name and `RoleDef::color`. The status line says what was marked.
      NOT_FROM_UI's SetRole row died; SetRoles's row re-worded (the palette editor is not drawn by any task yet).
      REVIEW MF-2, 2026-12-28: the named area's Role submenu LANDED — the model's doors existed (t3918 writes one),
      the app's did not (every app door passed `areas: vec![]`): `mark_things` carries the areas list now (the empty
      check and the marked-count include it), and the area's context menu gains Role — the same `role.pick.*` probes
      as the event's and the ruler's menus, Remove when the area carries one — ONE SetRole through mark_things, one
      undo step, the status line says what was marked. t4300 gained clause 8 (the area over the video pause — its
      BODY belongs to the events under it, the outline is the grab). red 90cebc102 → green 67538b40e. The palette
      editor gap stands as THE NAMED DEFERRAL below)
- [ ] 3.2 the band mesh, Convert to volume curve; t3916, t3917; live `ducking_roles`
      (PARTIAL 2026-12-28: the band mesh draws (committed with 3.1's stretch — a shaded band under the level line, the
      curve asked once per content key); t3917 GREEN — and it caught a REAL defect: the harness seam left the id in
      `pending`, and the frame's pump spawned a REAL analysis job in every harness test that drew a ducked track (fixed;
      `Bands::busy()` is the rest check's accessor). NOT DONE: (a) t3916 "Convert to volume curve" — the model has NO
      gain automation curve (`SetGain` is a plain value; D4's "the event's curve" does not exist on the tree): baking the
      band needs a new `gain_auto` field + the audio render folding a per-burst gain — a section of its own, with its
      .kt format question; the delta's scenario stays unplanned until that ground exists. (b) the live scenario
      `ducking_roles` — LANDED PARTIALLY (live26b): the scenario walks the REACHABLE part — the row menu item
      `track.menu.ducking` opens the window, the section's top rows are published, the R.65 key pick is hoverable
      (1 of 1 green through scripts/live-check.sh, KT_LIVE_WORKERS=1). THE LIMITATION, named in the scenario's
      docstring and in live-coverage.py's ratchet comment: the section's DEEP probes (duck.reduce/fade/raise/
      title_fade, the act chips, the marked list, Show) sit below the fold of the track window's body — the dump's
      rects for below-the-fold widgets are content-relative, and the click helper cannot aim there while the
      window's size is the app's own (an external X11 resize is overridden by the shell's frame the next frame).
      ALSO: the picker's checkboxes (duck.key.{id}) live in a POPUP layer the window's field dump does not walk —
      named in the scenario's docstring. The window-growth gesture in kt_live is the follow-up; until it exists the
      deep probes stay covered by t4300's harness assertions and the ratchet stays 118 (the guard green: 115
      untouched of 711 published, at the review stretch — the area's Role item added its probe))
- [x] 3.3 idle measured on a heavy project
      (applied 2026-12-28, agent-ducking-1: t4301 in frame_cost_tests.rs, the t1914 instrument on the section —
      `ducking_cost_scene(off)`: the ducking scene with the section's rules set on the background, `off` events
      outside the view on the same track, the track window OPEN at the section; `frame_costs` over ten frames, the
      3× bound (the t1914 form). GREEN ON ARRIVAL at 20000 events outside the view — and the walk was REAL: the
      section's marked list counted the marked things per role per frame over the whole track content
      (`kt_model::marked_count` per role per frame — the t1914-class walk the instrument was built to catch; at
      20k it sat under the frame's noise floor, at the owner's 200k it would have followed the project). THE CURE
      landed with the guard: `KtApp::duck_counts()` — the counts computed ONCE per (instance, revision), lent out
      as an Arc; the section's list reads the map (the CLAUDE.md's per-state-cache discipline). The band mesh's
      key was already cached per revision (`duck_bands::key_for`); the section's roles lists build from the
      palette (six strings, no walk). t4301 green with the cure; the section's neighborhood 6/6 (t3915/t4300/
      t3917/t4301/t252/t757))

### THE NAMED DEFERRAL: the palette editor (review, owed-close)

D3 promises the person's OWN roles — custom `RoleDef`s with a colour — and the model serves them whole:
`SetRoles` (names validated, duplicates refused by `RoleTaken`) stands in NOT_FROM_UI because no interface
door sends it. NO task of this change drew the editor, and this revision does not add one: the deferral is
recorded here BY NAME — a person cannot create a custom role from the interface today; the built-in five
(`roles_ui::offered`, translated) are what every gesture marks with. The editor (a small window over the
palette: name, colour, remove — the marked things taken down with it) is a follow-up change's section; the
review weighs this gap against D3's words.

## 4. Close

- [ ] 4.1 What's new; F-AUD-007 verdict; registry N3 and B5 moved
- [ ] 4.2 `src/scripts/finish.sh` (orchestrator), version in the report
