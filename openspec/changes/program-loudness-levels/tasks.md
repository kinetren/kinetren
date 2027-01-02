# Tasks: program-loudness-levels

> DESIGN (spec-engine, 2026-12-05). Tests t4500–t4508 (t4509 spare). Areas: kt-fx (meter readouts), kt-engine (probe meter,
> play record, scopes, track match, render step), kt-model (marks, render preset), kt-app (meters column, Loudness panel,
> menus, render dialog, analysis window). H27 and H28 may go first, alone (section 1). Read: design D1–D9, F-AUD-015,
> loudness-norms D1–D10 (archive), kt-engine and kt-app `AGENTS.md`.

## 0. Notes first

- [x] 0.1 F-AUD-015 (survey); proposal, design, deltas `audio-render`, `export`, `ui-reach`; `--strict`
- [x] 0.2 The owner's answer to the open question (design D9: one programme number, stated plainly) recorded in `docs/user-feedback.md`

## 1. The waiting job (H27, H28)

- [x] 1.1 The analysis window's bar and its waiting reason from the pause mask (D5); t4506

## 2. The live meter

- [x] 2.1 kt-fx `LiveMeter` (the pass meter drained into 0.01 LU histograms: momentary, short-term, integrated, LRA, true
      peak); the render thread's pre- and post-stage instances and the play's record (D1, D4); t4500
- [x] 2.2 The readout (two lines, LUFS over dBTP, coloured against the target) and the monitor row in the meters column;
      t4507, live `loudness_meter`

## 3. Scopes, the play measurement, the track match

- [x] 3.1 `measure_range` over a scope (the project, the region, the selection's span) through the stage, a reading that moves
      nothing; `match_program` and the render's normalization share one gain search (`gain_toward`) (D2); t4504
- [x] 3.2 The play record and its refusals (`play_measurement`, `stage_from`); "Use this play" lands and cancels the queued job (D4); t4501
- [x] 3.3 `match_tracks` (the stem alone: the others muted, no stage), the track menu's "Match track loudness…" (D3); t4502
- [x] 3.4 Matched marks (`Project::matched`, `SetMatchMarks`; a hand edit drops one, a removed target takes its mark, format
      15), Clear match, the file and OTIO, the event chip's "≈−14" and the stale dot; "What OTIO export loses" row; t4503, t4503b, t4503c

## 4. The panel and the render step

- [x] 4.1 The Loudness panel (D6) in the program window's place (`kt_program`, detachable); t4508, live `loudness_meter`
- [x] 4.2 The render preset's normalization (`normalize=off|project|<LUFS>/<dBTP>`, the window's Normalize row, kt-cli), measured
      before the export with its own bar, its report line (D8); t4505, t4508
- [x] 4.3 Guide (`docs/guide/export.md` Loudness) and What's new

## 5. The revision of 2026-12-09: computed levels and the person's corrections (kkt-26.12.09 K4)

> DESIGN (spec-features, 2026-12-09, orch `0f1ea4a5`). Read design D10–D17 and the deltas' new requirements (audio-render,
> ui-reach, project-format). Tests t4540–t4550. By the owner's K4, t4502 and t4503/t4503b/t4503c are retired: their
> assertions ("a hand edit drops the mark", "Clear match restores the gain before", "a track's stem matched to its target")
> are the behaviour he refused. Their places are t4540, t4542, t4545 and t4547b.

- [x] 5.1 kt-model: `Level`/`LevelTarget`/`Computed`, `Project.levels` and `Sequence.levels` (swapped by `swap_reel`),
      `SetLevels`, `Project.auto_level`, the door (only while on: `resolve_reel` adds `add_event_gain(gain_db, computed.db)` held at +6.02 dB;
      `Project::track_gain`), `reconcile_levels` at every root and reel, `ProgramStage.trim_db`. `SetGain` and
      `SetTrackProps` no longer touch the list. Remove `matched`, `MatchMark` (`SetMatchMarks` went with 5.4a). Format by content (D16);
      t4540, t4545
      (applied 2026-12-25: the door takes the reel's own list from `Reel::levels`, and `SetLevels` names the root and the
      reels BY ID, trading the two through the entry's swap — a job landing inside a reel puts each list in its own
      container; `reconcile_levels` keeps a level while its id exists anywhere in the view, so an open band's reel
      keeps its levels; the mark chip went with the marks — the A3 hover question dissolves, D14's chip comes with 5.4)
      (spec-features' A3 on K5, before the branch: a mark — `loud.track.{i}.mark`, the event chip — has no hover and
      nothing to act on since Clear match went; if 5.1 slips past a master merge, it gets its hover by rule 10)
- [x] 5.2 kt-engine: the audio builder and the probe read `track_gain`; `program::level` (events, where an equal sound is
      measured once, short ones with their like; staged tracks' compensation; reels bottom-up; the program stage last;
      only what is missing or stale); the switch's job and its undo (t4550); `clip_sound`/`track_sound` with the person's part at 0; the stage plays computed +
      trim. `match_clips` and `match_tracks` become its parts; t4541–t4544, t4546
      (applied 2026-12-25: the job measures at unity — the person's part is never read (D10), so his correction
      survives by construction; the equal-sound key is the fingerprint at unity plus the aim; the builder reads the
      heard gain through `track_gain_in` in its build's reel context. t4541–t4544, t4546, t4550 green; the audio-path
      suites audio_graph/program_player/export_loudness green 18/18; the WHOLE kt-engine run is still owed — the disk
      stood at 54 GB, under the 55 GB floor, when it was due; the orchestrator runs it on the merged tree)
- [x] 5.3 kt-otio: two `KT_FIXES` rows (marks → computed parts, the stage's total → trim), the reader's refusal of the old
      keys naming the import item; the export's heard gain and `metadata["kt"]["levels"]`; t4547, t4547b. Rewrite the
      "What OTIO export loses" row
      (applied 2026-12-25: the plain Open refuses `matched` and the stage's total `gain_db` naming the import item; the
      door splits them with every heard level unchanged and auto-level on for a marked file; the exchange file's clip
      and track gains are the HEARD ones and `metadata["kt"]["levels"]` carries the computed part with the person's
      part beside it, a reel's own list in its envelope — v23 by content; the import takes both parts back, the model's
      gains are the person's part again. t4547, t4547b green; the WHOLE kt-otio suite green 91/91 under the lock)
- [x] 5.4 kt-app: the "Auto-level loudness" switch (panel top, Edit menu; on = one undo step with its job's levels) and
      "Level again" (panel, event and track menus; greyed with its reason while off), the panel's count, the track rows' aim and
      stage part, the program row's computed gain and trim; the level line's tick, the chip with the correction, the hover;
      "Remove my correction", "Leveled by the program"; remove the "Match loudness…" window, the track row's Match and
      "Clear match"; five catalogs; t4548, t4549, the t4508 path as rewritten; live `loudness_levels` with a screenshot per
      step
      (applied 2026-12-25: the switch and "Level again" start the job on the analysis lane and its lists land joining the
      switch's step (`amend_batch`); the count reads "everything is leveled" and is laid out once per revision — at rest
      the floor is the project's own autosave tick, nothing of the leveling's asks smaller (t4549); the level line, its
      zone and the drag stand at the heard level with the tick at the computed one, the drag edits only the person's
      part; the chip reads the aim and the correction, the hover names both parts (rule 10). t4548, t4549, t4508 green;
      the loudness + i18n neighborhood 28/28; live `loudness_levels` written (the run is the merge's, per the orchestrator))
- [x] 5.4a (the owner's K5, kkt-26.12.09 line 18 "Remove the old", index row K5) the removal half of 5.4, ahead of the
      switch: the "Match loudness…" window (events and the track header's menu), the track row's "Match…", "Clear match"
      (the panel, the event and track menus) and the panel's selection section go, with their catalog keys ×5, the
      remembered pick (`match_pick`), the windows-registry row and the live steps (`loudness_meter`, `render_norms`);
      t4502, t4503, t4503b, t4503c are retired by K5; t3922 and t4508 lose their window parts (their program, play and
      render parts stand); the main specs' requirements that offered the window are MODIFIED in the ui-reach and
      audio-render deltas. `SetMatchMarks` goes too: nothing creates it any more (t252). The model's marks
      (`matched`, `MatchMark`, the event chip: what a file carries) stay for 5.1, the engine's `match_clips`/`match_tracks`
      for 5.2
- [x] 5.5 Guide (`docs/guide/export.md` Loudness: the two parts, "not a leveler") and a What's new line in human words. Line 14 answered the
      open question: nothing levels by itself; an explicit switch turns auto-level on.
      (applied 2026-12-25: the guide's Loudness section carries the switch, the aims, the two-layer
      level and "not a leveler"; the What's new line names what a person can do and that nothing
      levels by itself. The battery on THIS tree: kt-model whole 321/321, check --workspace clean,
      clippy clean of new warnings, the guards (specs-user-path, features-index, ktprompts-index,
      live-coverage, live-sleeps, capture-guard, dist-check, readme-check) rc 0, validate 82/82;
      the disk fell to 48-49 GB, under the 55 GB floor, mid-battery: the kt-engine and kt-app whole
      runs are the orchestrator's on the merged tree (kt-engine's was already owed from 5.2 and
      covered by the merge rule).)
