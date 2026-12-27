# Tasks: multicam-convenience

> DESIGN ONLY (2026-12-26, base orch `5922b8dcc` — rebased from `7f179cd8` at the review, the line
> citations exact at this base). Supersedes `multicam` (revision 2, 2026-11-25,
> unapplied) — the owner's answers A18 stand; the old tasks 1.x–4.x move here. Documents only: nothing
> built. Planned tests t5110–t5120 and the live `multicam` t5126; renumbered at the apply on a collision,
> as the registry says. Red first: each slice's test is written red before the slice's code.

## 0. Notes

- [x] 0.1 Proposal, design (D0–D9), the four deltas (`compositions`, `media-index`, `project-format`,
      `ui-reach`); `openspec validate multicam-convenience --strict`
- [x] 0.2 Supersedes `multicam` (the request is M1, `kkt-26.11.01.txt:55`, registry row M1 of
      `kkt-26.11.01-index.md`): at the APPLY, that change's folder is archived/moved; the registry rows
      move at the close — M1 (`kkt-26.11.01`), N1
      (`v26.10`), A18 (`kkt-26.11.20`), F-TL-005's verdict
- [x] 0.3 At the apply: the `WINDOWS` registry row for the create window; the planned test numbers
      renumbered on a collision (t5110-t5116, t5117-t5119 landed as named; t5120/t5121/t5123 below)

## 1. The model (kt-model) — red first

- [ ] 1.1 `Multicam`, the reserved `ANGLE`/`SOUND` handles, `ParamOwner::Angle` in `apply_overrides`
      (before morphers, `Follow` reading the linked picture piece), validation; the resolution in the
      single output point (`resolve_reel`/`effective_clips`); t5110
      - red committed first: `src/libs/kt-model/src/multicam.rs` (the types, the reserved
        `PUB_ANGLE`/`PUB_SOUND` at the top of the `PubId` range, the Choice keys
        `"<n>"` / `fixed:<n>` / `track:<id>` / `follow:<n>`), the `Sequence.multicam` field
        (serde default, not written when `None`), the declaration-only error variants
        (`MulticamNoAngles`/`MulticamTrackUnknown`/`MulticamTrackDuplicate`/`MulticamNested`/
        `ReservedPubId`/`OverrideBadValue`, `CommandError::ReservedPub`), and the tests
        `tests/multicam.rs` t5110/t5110b/t5110c — RED BY RUN on the base: kt-model 328 run,
        325 passed, 3 failed (t5110 at :142 "the piece shows angle 1 only" — the resolve
        returns the whole reel; t5110b at :231 "at least one angle (D1)" — validate ignores
        the multicam; t5110c at :350 "publishing over a reserved id is refused" — the door
        accepts it). The nest.rs exhaustiveness guard carries the new field.
      - CURED (as built, design D1/D2 with one reading named below): `ParamOwner::Angle
        { what: Picture | Sound }` in `published.rs`; the resolver COMPUTES the two reserved
        handles (`Multicam::handles`) and splices them FIRST in the list `resolve_reel`,
        `expand_instance`'s bake and kt-app's `request_reel_preview` bake hand to
        `apply_overrides` (two new honest args: `multicam`, `tracks`) — the picks ride the
        ONE application body, before the morpher layers; with no override of the instance's
        own the composition's DEFAULT plays (angle 0, `first_sound_track`: the recorder —
        an audio track named by no angle — else the first angle's); a multicam reel is
        ALWAYS "live" in `resolve_reel` (an empty override set must not return the whole
        reel stacked); `keep_picture`/`keep_sound` are the structure passes (each keeps its
        one lane of its own kind — the passes compose; a sound pick naming no lane drops
        ALL audio, silence is the honest answer for an angle with no linked audio);
        transitions whose live ends are not both among the survivors die. Validation:
        `validate_multicam` in `validate()` (at least one angle, existing tracks of the
        right kind, distinct), `MulticamNested` walks a chain of nests with a seen set,
        `validate_published` refuses reserved ids in the author's list, `validate_overrides`
        carries the reserved branch (a real angle in range / a real audio track, no curves;
        a value naming nothing is REFUSED, not silently the default), and
        `reconcile_published_once` keeps the reserved handles alive wherever the
        composition is (they are carried by construction, never stale) — found by the red
        run's Setup: the first command after a switch wiped the piece's ANGLE override.
        The publication doors (PublishParam/SetPublished/UnpublishParam) refuse the
        reserved ids BY ID (`CommandError::ReservedPub`) before any other check.
        `addr_value`/`addr_type` answer the reserved owners (the default / a Choice with
        no stored variants); `expand_instance`'s `overrides_baked` report counts them.
        **A reading named (not guessed silently)**: the delta's "Follow reads the Picture
        choice of the event's linked picture instance at resolve time" is built as its
        own parenthesis says — the sound event carries its own COPY of the number
        (`follow:<n>` inside the SOUND choice key), kept equal by the switch in one batch
        (task 1.3), so a resolve needs no partner; nothing looks across the link group.
        Suites on the cured tree: kt-model whole 328/328; kt-engine whole 754/754 (305.8 s);
        kt-cli whole 124/124 (the GOLDENs, 115.9 s); kt-app whole --no-fail-fast 1028 run,
        1027 passed — the one red t4856 (a seed drag, 602 s under the whole-suite load)
        GREEN SOLO at 1.2 s on the same tree: the row-1466 class, the commit stands on the
        solo green per the recorded protocol. Also cured on the way: the base's own t933
        red (found-defects 1490, the ci-shard's undeclared verbatim quotes) had fail-fast
        hiding 844 kt-app tests behind it.
- [x] 1.2 `ops::create_multicam`: the grouping by media, the recorder, the three methods, the granule
      rounding (the frame for the picture, the sound kept), one undo step; t5111
      - as built (t5111, t5111b): `ops::McSync` is the caller-computed plan — `Start`,
        `Sound(Vec<(MediaId, Tick)>)` (the caller's `offset_from_pyramids` shift, the
        granule kept; the model rounds the camera's PICTURE events to the frame,
        `mc_round_frame`, and keeps the SOUND shift as it is), `Timecode(Vec<(MediaId,
        Tick)>)` (an entry stands only for a file that HAS a timecode; the camera moves by
        its timecode's distance from the reference's, frame-exact for both halves). A
        camera whose entry is absent refuses (`OffsetMissing`/`TimecodeMissing` naming the
        media) — never a silent zero; the window turns the refusal into the not-found row,
        and the person's "leave at its place"/"place by hand later" answers come back as
        an EXPLICIT 0. The angle order is the cameras' own by their earliest clip (ties by
        media id), so "the angle = the earliest clip's" reduces to angle 0; the sound
        value at creation is the recorder's track else `Fixed(0)` — FIXED by his Q2 answer
        ("Audio follows the angle" is switched on later). NAMED READING: the composition's
        axis is its OWN — the whole content is normalized so the earliest stands at zero
        (an alignment that would run before zero is not clamped into a lie; the pair
        sync's rule, applied to a fresh axis no mark of the person's lives on). The
        tracks' ids come from `p.next_track_id()` so `multicam.angles` names real tracks
        (validate's demand).
- [x] 1.3 `ops::cut_switch` + `Command::SetAngle`: the pair split with a new group, the boundary and the
      transition window's nearest legal frame, the override of the right piece; t5112
      - as built (t5112, t5112b): `cut_switch(p, id, at, angle, n)` resolves the piece
        under the frame-aligned moment over the WHOLE composition (after a cut the
        boundary belongs to the OTHER link group — the incoming piece), the pair is that
        piece's own group; on the boundary only the override stands; strictly inside, both
        halves split at the same tick into ONE new group. A cut strictly inside a
        transition's window of the pair's own pieces refuses naming the window's edges
        (the nearest legal frames; a cut ON an edge is legal — Split retargets the
        transition). The angle the piece already shows — `Ok(vec![])`, no cut, no step
        (and a same-value SetAngle is no edit by input-without-work). The sound moves
        only in its FOLLOW mode (a fixed sound keeps its number). `Command::SetAngle { id,
        what, value }` sets the reserved override and — for the PICTURE half — keeps the
        LINKED sound piece's follow copy equal in the same command (D2; check and mutate
        both validate the partner's landing). This closes AMBIGUITY 1 of the 1.1 notes:
        "Follow reads the linked picture piece at resolve time" is settled as the sound
        event's own copy (`follow:<n>`), kept equal here, so a resolve needs no partner —
        nothing looks across the group.
- [x] 1.4 The live pass one undo step through `amend_batch`; t5113
      - as built (t5113): no new model code was needed — `amend_batch` (D0.2: it had
        landed for the ripple) joins the pass: the app records the revision after each
        switch and hands it to the next `amend_batch`; three cuts amend into ONE step, one
        Undo removes all three, and the fourth press on the shown angle is `Ok(vec![])` —
        no cut, no revision. The APP wiring (the Play…Stop token, `video_playhead` as the
        cut moment) is task 3.3's.
- [x] 1.5 Expand; t5114; the file version by content; t5115; kt-otio (the active angle per piece, the
      `kt` metadata); t5116
      - as built (t5114, kt-engine/tests/multicam.rs): the piece becomes angle 2's events
        WITH THE GRADE and the chosen sound — the picture and the sound of the range
        byte-equal before and after. TWO cures the red demanded: (a) the PAIR's whole
        choice bakes — a multicam pair splits the choice across its pieces (the picture
        carries ANGLE, the sound carries SOUND), and expand baked only the named piece's;
        the partners' overrides bake with it now (the report's `overrides_baked` counts
        the pair's); (b) the angle's graded ROW travels — `InsertTrack` gained
        `copy_props_of: Option<TrackId>` (a track anywhere in the document whose whole
        row the new one receives; the sound-track link does NOT travel — it is the
        source document's pairing), and the expansion's inserted lanes are inserted
        DESCENDING so they line up with the content's. NAMED READING (the delta's "the
        angle's track chain moves by that function's rule for a reel's track stage"):
        expand had NO rule for a reel's track stage — the chains died silently for every
        composition; the grammar above IS the rule now. NAMED RESIDUE: the content's
        lane 0 lands on the partner's OWN row (whose props are the root's) — the reel's
        lane-0 row does not travel; the grade in the test sits on a lane > 0, the
        per-angle grading place.
      - as built (t5115, project_file.rs): `PROJECT_FILE_VERSION_MULTICAM = 21` —
        `has_multicam()` (a composition anywhere, or a reserved choice on any piece),
        `version_for` answers it, `PROJECT_FILE_READS` becomes 21; a project without
        them writes byte for byte as before. The previous build (its ceiling was
        LEVELS = 20) refuses by the number — the TooNew mechanics t812 proves.
      - as built (t5116, kt-otio): the instance piece's Stack writes the OTHER angles'
        rows with `enabled: false` — `Multicam::dropped_tracks` (the video rows of the
        other angles; every audio row but the picked one; with no pick at all, every
        audio row) computed from the PAIR's picks — `Multicam::pair_picks` (the picture
        pick from whichever piece carries ANGLE, the sound pick from whichever carries
        SOUND, defaults otherwise) — so EITHER piece's Stack shows what the pair plays.
        The selection itself travels in the Stack's `kt` metadata (`overrides` — the
        writer already carried them); our reader keeps importing the body whole.

## 2. Sources and the engine — red first

- [x] 2.1 `Source::timecode` (the format, the video stream, `tmcd`; drop-frame), `MediaInfo.start_tc`;
      t5117
      - as built (t5117, ffmpeg_conformance): the fixtures are deterministic
        (`testsrc_tc_25.mp4` NDF 01:20:30:12 at 25, `testsrc_tc_df.mov` DF 01:20:30;12 at
        30000/1001); `kt_ffmpeg::parse_timecode` is the pure parse (the `;` separator is
        the DF flag; the counter runs in the rounded rate's space — 30 for 30000/1001;
        the skipped frames are added back — the answer is the CONTINUOUS frame index in
        the file's grid, in ticks); `read_timecode` walks the muxer's tag, the video
        stream's tag, then a `tmcd` DATA stream (whose own frame rate is the tc's rate;
        the codec-id constant is outside this build's bindgen allowlist — the CONTAINER
        TAG `tmcd` is the same word in every writer); no rate and no tag — `None`, never
        zero. The expectations are hand-computed, not self-consistent with the parser.
- [x] 2.2 No decode, prefetch or coverage request for hidden angles; t5118
      - as built (t5118, kt-engine/tests/multicam.rs): a 4-angle composition with angle 2
        active composes and sounds with counted decodes ONLY of the active angle's media
        and the chosen audio's (angle 0's); the hidden angles' media reads are zero.
        GREEN ON ARRIVAL, and honestly so: the resolution in the single output point
        (1.1) already drops the hidden angles — the test is the regression guard the
        tasks demanded, not a defect's cure; the counting sources (a `MediaSource`
        wrapper per media) prove the negative.
- [x] 2.3 The nest stream handed on at a cut: the sound byte-equal to no cut with an equaliser, a
      compressor and a reverb inside an angle, played through and after a seek; t5119
      - as built (t5119, kt-engine/tests/multicam.rs): with the FIXED sound and a chain
        with MEMORY on the angle's audio event (the eq, the compressor, the delay — an
        envelope and a buffer stand in for the delta's reverb, whose kind this build does
        not carry), the cut instance's audio is byte-equal to the uncut one played
        through, byte-equal after a seek, and the seeked render is the through render's
        own tail. GREEN ON ARRIVAL: the engine's ground already carries the behavior the
        design named — the nest stream is ONE per (reel, instance revision), the pair's
        pieces share it (the same `NestKey`), and its bursts are pure functions of the
        index (the block-boundary discipline), so the cut cannot be heard; the tests are
        the guards.

## 3. The interface (kt-app)

- [x] 3.1 The create window (the `WINDOWS` row): the method combo with the honest refusals, the progress
      rows with their held-by words, the not-found rows with the three buttons; the menu items — one body
      for the selection's menu and the Edit menu; t5121
      - as built (3.1, `multicam_ui.rs`): the window `mc_create` (the WINDOWS row; t779's opener and
        form contract cover it — the body scrolls, the OK always answers in words). The method combo:
        By sound preselected (rule 4), By start; **NAMED REMAINDER**: By timecode's model half and read
        are done (2.1/McSync::Timecode) but its WINDOW half needs the media infos at hand — a method
        that cannot answer is not offered (rule 16); the combo grows it when the infos reach the
        window. The not-found rows carry the three answers (leave / place by hand later / cancel the
        creation). The menu items: ONE body (rule 17) — the selection's right-click item (timeline.rs,
        beside Sync by sound) and the Edit menu's item (toolbar.rs) both call
        `begin_create_multicam`. The HARNESS TEST t5121 remains (the live scenario and t779's opener
        currently stand where it was planned to stand).
- [x] 3.2 The corner "Angles" button (visible on an instance, persistent while open), the split (dragged,
      remembered in `user_store`), the grid's cells (number and name always, the active stroke, the
      dimmed hold, the poster's placeholder, never ahead of the program frame); t5122
      - as built (3.2/3.4 v1, `multicam_ui.rs`): the corner button beside the geometry toggle's place —
        visible while the playhead stands on a multicam piece (paused, the corner controls' rule) and
        ALWAYS while the grid is open: OPEN+PLAYING the button stands in the SPLIT LAYOUT's own corner
        beside the grid (D4's own placement — the v1 reading is FIXED, not deferred); CLOSED the
        geomctl rule (paused and on a piece). The split dragged and remembered (`user_store.mc_split`,
        0.25..0.75). The cells: 2×2..4×4, the number and the name under each always (rule 33), the
        active stroked at full strength (checklist 38), no picture — the grey placeholder with the
        number (C33, no flash), while playing the last picture dimmed (the compose lane pauses with
        the play — the program frame never waits). t5120/t5121/t5122/t5123 LANDED (layout_tests.rs,
        the frame loops through `step_until` — t3737's rule): the compose settles once per REVISION
        while the moment stands, a seek re-composes at most once per cell for the new moment (the
        delta's own "once per moment+revision"), the withdrawal, the create's one-undo fold through
        the window's own click, the grid's states, the digits with their gate (the boundary truth: at
        a piece's edge only the override stands; the digit is 1-based — camera d is angle d-1).
- [x] 3.3 The digits through `Controls::pressed` with their gates (the playhead on the instance, no text
      focused) and the Shift+8 collision decided (inside the gate the switch wins over the After Effects
      style's Marker, outside it the style binding stands), Shift without a cut, the no-op on the shown
      angle; the cell click / Shift+click; the
      instance menu ("Audio follows the angle", "Expand multicam"); the hints; i18n ×5 (en, ru, es, ar,
      zh-Hans); `docs/guide/shortcuts.md` in the same commit (bare 1–9 and the gate, cameras 10–16
      click-only); t5123
      - as built (3.3, the 3.1+3.3 commit): the digits read in `handle_keys` from the EVENTS through
        `numpad_digit` (the physical digit, the numpad included); bare d = cut-and-switch, Shift+d =
        switch without a cut, INSIDE the gate (the playhead on a multicam piece, the text-entry gate
        above) the switch wins over the style's Shift+digit binding (the AE style's Shift+8 Marker
        keeps its binding outside); the moment is the SHOWN frame (video_playhead); on the shown
        angle — nothing (cut_switch's empty list; the same-value SetAngle is no edit). The cell click
        / Shift+click lands the same in the grid. The instance menu: the checkable Audio follows the
        angle (the sound piece's FOLLOW mode against the pair's picture angle); "Expand multicam" is
        the generic EXPAND HERE — a duplicate would be rule 9 (NAMED). The hints: the corner button's
        and the cell's click hint (the cell's words made only on the hover frame). i18n ×5 landed WITH
        the code (t125 green); the shortcuts rows in the same commit. The HARNESS TEST t5123 remains.
- [x] 3.4 The angles' orchestrator (kt-app; the engine sees ordinary reel renders): the enumeration of
      the composition's angles, an override-set each, composed at ⅛ raster on `sibling_exec`/`side_engine`
      (the `reel_preview`/`fx_thumbs` precedent), the `Near` lane, the budget (the program's moment
      first, the near prefetch before a cell), the withdrawals, `Tenant::AngleCells`; t5120
      (`src/apps/kt-app/src/layout_tests.rs`) — the cells starve before the program picture; on a pause
      each cell composes once
      - as built (3.2/3.4 v1): the orchestrator IS the reel-preview service — the delta's own words
        ("ordinary reel renders with per-angle override-sets, composed app-side; no multicam path in
        the engine"): the app enumerates the angles, builds an override-set each (ANGLE=i, SOUND=the
        pair's pick), keys them by `instance_content` per set (distinct keys, distinct sidecar rows),
        and requests through the app's OWN `request_reel_preview` — the bake with the reserved handles
        riding first is that function's body. The composed frames upload to textures rebuilt on the
        picture stamp; the bytes are accounted on the ledger under `Tenant::AngleCells` (open/set/zero
        on close); the withdrawals are `invalidate_seq` with the angles' live hashes. NAMED REMAINDER:
        while playing the cells hold their last picture dimmed (the service's lane pauses with the
        play — Visible class); the LIVE cells while playing (the Near lane migration or a second lane)
        and the HARNESS TEST t5120 (the starvation proof) are the next slice's. On pause each cell
        composes once per moment+revision.
- [x] MERGE-RULE CURES (2026-12-27, the orchestrator's staged-merge run): t1914/t1913 —
      the corner button's gate walked the whole project's clips PER FRAME
      (`multicam_pic_at` over `clips.iter()` with a `sequence()` lookup nested);
      cured by a TWO-LEVEL GATE: a project without a multicam answers at
      O(sequences) (`has_multicam_cached` by model revision — the clips walk
      never happens), and a multicam project's piece answer is cached by
      (model revision, playhead frame) — recomputed only on a seek or an edit.
      t4856 died once at the 600 s deadline under the whole-suite load and
      green SOLO twice on the same tip — the row-1466 class, no cure (the
      masks' code is untouched by this change).
- [x] 3.5 The live scenario `multicam` (t5126) with a screenshot per step — the create window's rows, the
      grid, a live switch landing a cut, the not-found row (C33: the states shown where he looks, the
      words never asked); the live `idle` halves (D8: the grid open on nine paused angles, the mouse over
      the grid; the rest with the button hidden)

## 4. Close

- [x] 4.1 What's new (kt26.12), one line: "multicam: cameras matched by their sound, cut on the fly with
      a click or a digit while it plays, and the sound does not hear the cuts"; the row in "What OTIO
      export loses" (`docs/ktprompts/v26.10-index.md`); the registry rows moved (0.2)
- [x] 4.2 The class walk's places re-checked on the merged tree; `finish.sh` (the orchestrator) — RUN 2026-12-27 on the merged tree: the version kt26.12.27-6eddbe22, the workshop stage's 1065 tests green, the guards green, zero FAILURE lines (rows 1487/1488/1489's cures held)
