# Design: program-loudness-levels

## Context

- loudness-norms (archived 2026-11-25, D1–D10) built:
  - the project target;
  - the program stage: one gain plus a true-peak limiter at the output of the mix;
  - "Match the program": two passes over the whole project;
  - "Match loudness…": per event, short lines measured together;
  - the render report.
- The owner's з10 (H26) reads the result as cheap. The survey (F-AUD-015) says where it parts from professional programs: not in what
  it measures, but in how few levels a person can see and in the scope being fixed.

## The class (owner's rule: a problem is a class)

**The mechanism: a correction computed once and kept as a number the person cannot see from where they work.** It is reached
through a surface that does not say what it is, and a stale value gives no sign where the person looks. Places walked:

| Place | Computed once? | Visible where it acts? | Stale sign? | Verdict |
|---|---|---|---|---|
| Program stage | yes (two passes) | only behind the "Program" row | amber on the row | **this change**: readout + panel (D1, D6) |
| Clip match ("Match loudness…") | yes | the event's gain line moves; nothing says it was a match | none | **this change**: `Matched` mark (D7) |
| Track loudness | not offered | — | — | **this change**: track match (D3) |
| Bin media loudness (`AnalysisKind::Loudness`) | yes, cached per medium | on the bin card | the content id keys it, so it cannot go stale | fine |
| Sync by audio (`pairs/`) | yes | applied as a move of the event (visible) | the content ids key it | fine |
| Chroma key "Analyze" (`AnalysisKind::Key`) | yes | written into the key's parameters (visible in the FX window) | its revision drops a late result | fine |
| Auto-ducking | live (sidechain, R.65) | the compressor's own meter | not applicable | fine |
| Magic wand (H7) | per frame, by click | the mask | — | **same class, another change**: the owner asks for a mask that follows by itself. Named to the orchestrator; not here |
| Any Background job the play holds (analysis, reel strips, thumbnails, the disk prerender; since background-during-play only the play's pressure holds them) | — | none says it waits | — | **D5 for analysis.** The others are idle work the person does not wait for, with one exception: the disk prerender's state, which `cache-graphs` D3 says |

## Decisions

### D1. A live loudness readout of the program output

- **What it shows.** Under the peak meters, one line: integrated loudness and true peak (`−16.2 LUFS · −1.3 dBTP`). It is coloured
  against the project's target:
  - green within ±1 LU and under the ceiling;
  - amber when further off;
  - red over the ceiling.
  The panel (D6) shows the full set:
  - momentary (400 ms);
  - short-term (3 s);
  - integrated since its start;
  - LRA;
  - the maximum true peak;
  - the span it covers.
- **What it measures.** The program OUTPUT (after the stage, before the monitoring gain). It uses kt-fx's BS.1770 meter, the one
  every pass uses, which gains momentary and short-term readouts. A second instance measures the same output BEFORE the stage, for D4.
- **When it starts and ends.**
  - It starts at Play and keeps counting through the loop's wraps.
  - Reset clears it. A seek out of the playing span clears it too, and the panel names the span: "0:12–1:40, 1 lap".
  - It holds its last value while paused.
- **Where it runs.** Where the output is already produced for the peak meters. Never on the device callback (invariant 6), never
  reading effect state (invariant 2). It costs nothing at rest: no play, no samples, no repaint (invariant 12, rest-costs-nothing).
- **Cost.** A K-weighting biquad pair, a 100 ms block sum and a 4× true-peak interpolator per channel, a few µs per burst. It is
  measured by the change's idle and playing checks, on the heavy showcase.
- **Why.** The survey's first common point: every program but After Effects has it. It is also the deferred stage of F-AUD-005
  ("the live EBU mode of the meter … is a separate stage").

### D2. A measurement has a scope the person chose

- The scopes are:
  - **the project**;
  - **the region** (the loop region when one is set);
  - **the selection**: chosen events as one block, or each its own (Resolve's Relative/Independent).
- `match_program` takes the scope's range. The program stage is still matched over the project by default, because the
  programme's integrated loudness is what the delivery is judged by.
- Measuring a region gives a reading ("this scene: −19.8 LUFS") and does not move the stage. The person corrects the scene at event
  or track level.
- **Why.** Vegas measures the timeline selection when there is one, and the whole timeline otherwise. A measurement whose scope is
  not shown cannot be trusted after an edit.

### D3. Track match

> Superseded by the revision of 2026-12-09 (D11): a track's aim, and its computed part compensating its stage.

- **What it does.** "Match track loudness" measures the track's stem alone, with every other track muted and the program stage off,
  through the track's own effects. It then sets the track's gain (`Track::gain_db`, an existing field) so the stem reaches the chosen
  target.
- **Targets.** The match window's presets apply: Dialogue = target, Music = target − 8, Effects = target − 4, or a number.
- **Limits.** The same as the clip match: +6.02 dB at most, and silence named and left.
- **Undo.** One step.
- **Why.** The survey's second level (a track or bus fader). The owner's "one number for everything" was a wish for corrections
  that differ along the edit. They live on events and tracks.

### D4. A clean play is a measurement

- **What is recorded.** While a play runs, the pre-stage instance of D1 keeps its integrated value with a record:
  - the span played;
  - the laps;
  - the sound fingerprint at its start and end (`sound_bytes` of the scope, as `ProgramMeasured.sound`);
  - whether any burst starved (a callback underrun, a render underrun, or a chunk filled with silence because it was late);
  - whether the rate was exactly 1×;
  - whether any seek happened.
- **When it is offered.** If the play covered a whole scope (the project, or the region for one full lap) with:
  - no starve;
  - rate 1×;
  - no seek;
  - an unchanged fingerprint;

  then the Loudness panel offers "Use the measurement of this play" for that scope. It lands like an analysis result: the same
  `ProgramMeasured`, and the stage's gain from the same rule, including pass 2 when the ceiling would be crossed. Pass 2 needs a
  render through stage copies, so in that case only pass 1 is saved and pass 2 runs as a job.
- **When it is refused.** The button is grey and the panel says why ("the play starved at 1:12", "the sound changed during the
  play", "the play started at 0:30").
- **Why it may stand in for the pass.** The play's mix is the export's mix: the forward play and the export are byte-equal from the
  same start (t3919b). The starve rule exists because invariant 6 turns a late chunk into silence, and silence would lower the
  integrated value. BS.1770's gate drops it only below −70 LUFS absolute, and its relative gate does not cover a short gap.
- **Why it matters.** The owner sat waiting for a pass while he played the project anyway (H28). No surveyed program offers this.

### D5. The measuring job says when it waits (H27, H28)

- **The analysis lane stays `Background`.** Since background-during-play (archived after this was written) a play alone
  pauses nothing: the lane waits only while the play is short of time (its pressure vote) or a render runs. Real time
  first still holds through that vote: invariant 6, and deadline-thread-priority D6. (Corrected 2026-12-09: this
  paragraph said a play pauses it, and t4506 kept asserting it; found-defects 1032.)
- **What the progress window says.**
  - It gets its bar (H27; the fraction exists, `app.rs:2560`).
  - While the scheduler holds the job, it says why (`analysis_held`): "Waiting while the play needs the machine: it goes on
    after" under the play's pressure, "Paused while the render runs: it goes on when the render ends" under a render. A
    play that keeps up says nothing: nothing holds the job.
  - While a play of the job's scope runs, it adds: "Playing it through to the end measures it too" (D4).
- **What landing a play measurement does.** A play measurement that lands for the same scope cancels the queued job for that
  scope.
- **Rejected:** running the pass during play at a lowered priority. It competes with the render thread for cores and with the
  decoders for the disk, and the play measurement gives the same number for free.

### D6. The surface: readout, panel, and the monitor's own row

- **The meters column, top to bottom:**
  1. the peak meters;
  2. the loudness readout (D1);
  3. the monitor row: mute, the listening fader, and a small "Listen" label.
- The readout replaces the "Program" row. It shows numbers, so it says what it is before it is pressed (H29). Its stale sign: the
  integrated value turns amber with a dot when the scope's fingerprint moved since the stage was matched.
- The monitor row is drawn as one band and is visibly the listening control. Today's "M" stands above "Program" as if one control.
- **The Loudness panel** opens on a click of the readout. It is a dockable panel (detached-windows rules), not a modal window.
  Top to bottom:
  1. **The live meter**: M/S/I/LRA/TP, Reset, the span.
  2. **The target**: the standard, or a number and the ceiling. This is the same value as Project settings → Audio → Loudness, and
     both edit it.
  3. **The scope**: Project / Region / Selection (D2).
  4. **Program stage**: on/off, gain (editable), "Measured −19.5 LUFS over the project, 2 min ago" or "changed since measured",
     "Measure again", "Use this play" (D4).
  5. **Tracks**: one row per audio track, with its gain, its last measured loudness (or "—"), Match, and the matched mark (D7).
  6. **Selection**: the selected events, "Match loudness…" as today, and Clear match.
- **What changes in the menus.** None of today's entries go away. The event and track context menus keep "Match loudness…" and gain
  "Clear match".

- **As built (applied, 2026-12-06; spec-features' review of 41ce1050).**
  - There is no separate "Measure again": "Match the program" is the measuring pass (it measures, then sets the gain), and
    "Measure" under the scope reads a scope without moving the stage. Two buttons for the one pass would be rule 24's copy.
  - "Measured −19.5 LUFS over the project" carries no age ("2 min ago"): an age changes by itself, and a line that ticks
    asks for frames at rest (rest-costs-nothing, t4507). "Changed since measured" is what the age stood in for, and it is
    said exactly, by the scope's fingerprint.
  - A track row shows its gain and, when matched, its mark "≈−14" (amber with a dot when stale); it does not show a last
    measured loudness of a track never matched: nothing measures a track but a match, and the mark keeps what that
    match measured (`MatchMark::measured_lufs`).
  - The panel's first place is beside the meters column, over the preview's right side (placed at its bottom it covered
    the timeline's tail and the toolbar's right buttons, and the analysis window stood on its corner). A window with no
    place stood at the screen's top-left over the menu bar and the bin; the class walk (t4509) found 13 more windows of
    the registry with no first place (fx, track_window, project_settings, kt_match_loudness, kt_diag, kt_ffmpeg,
    kt_prefs, kt_guide, morph, transition, camera, paste_names, preset_save): the shell now puts a window with no place
    under the menu bar. Windows with an anchor (kt_analysis, kt_render_settings, the centred questions) were clear.
  - The analysis window, placed by its bottom edge, fitted its body down to the screen's bottom it already stood on:
    the body came out zero-high and the bar unseen (the owner's H27 again). A window placed by its bottom edge grows up
    as it fits (`window_shell::grows_up`), and a window whose lines come and go refits when they change
    (`Shell::refit_on`): the analysis window kept an earlier opening's size and put the play line into its scroll (t4510).
  - The play's refusal reasons ("the play stopped at 0:03, before the end") are in the error colour (checklist 16).
  - What holds an analysis stands under its bar, wrapped, not on it: written on the bar it was cut mid-word in the
    260-point window (checklist 7). A bar's own text (the FFmpeg download, the render's measuring) is laid out by
    `widgets::bar_text`: one row within the bar, cut with an ellipsis (t4511).

### D7. A match leaves a mark on what it moved

> Superseded by the revision of 2026-12-09 (D10, D14–D16): the mark becomes the computed layer, and the person's gain is
> never written by an analysis.

- **The type.** `Matched { target_lufs, measured_lufs, sound: u64 }`. It is an `Option` on an event and on a track. `sound` is the
  fingerprint of that event's or track's own sound, as the match measured it.
- **Changed since measured.**
  - The event's label shows "≈−14" (a matched sign) when the mark holds, and the sign turns amber when the fingerprint moved.
  - A hand edit of the gain clears the mark: the value is no longer the match's.
- **Clear match.** It restores the gain from before the match and drops the mark, in one undo step. For that the mark keeps
  `gain_before`.
- **The file.** Raised by content (the version rule of project-format). An `.otio` export writes the mark into `metadata["kt"]`, a
  row in "What OTIO export loses".
- **Where the mark lives (applied, 2026-12-06).** Not an `Option` field of the event and the track, as first written, but the
  document's list `Project::matched` keyed by `MarkTarget::{Clip, Track}`, edited whole by `SetMatchMarks`. An event field
  would have changed the event's `Debug` text — the content hash of every event of every project, once — and 279 literal
  constructions across the tests; the list changes neither, and a project without marks writes not a byte more (format 15
  by content). The rules stay the design's: `SetGain` and a gain-changing `SetTrackProps` drop the target's mark in the
  model, a removed event or track takes its mark (`reconcile_marks`, at the root only: the root's list is not a reel's), a
  match sends its gains then the list, Clear match the gains from before then the list. `sound` is the fingerprint of the
  target alone (`program::clip_sound`, `track_sound`); the interface lays the stale signs out once per model revision.
- **The live meter (applied).** `kt_fx::audio::loudness::LiveMeter` is the pass meter fed live, its block vectors drained into
  0.01 LU histograms after each feed: the gate and the percentiles read a bin's centre (within 0.005 LU of the sorted
  values), a warm feed allocates nothing (t2684's render path stays allocation-free). It measures up to the project's end
  on a linear play (the pass measures that far), all of a loop region. Measured where the render thread renders, the ring
  (341 ms) ahead of what is heard: a readout, and the play record compares positions, not times.
- **The normalization (applied).** The export's audio sources are opened once and consumed, so the measuring passes cannot run
  inside it: whoever starts the export (the render window's job, kt-cli) runs `program::normalize_step` first — the same
  gain search as "Match the program" (`gain_toward`) over the range after the stage — and hands the step in
  `ExportOptions::normalize`; the export applies it as its own stage instance after the program stage
  (`render_raw_audio_normalized`: the step's look-ahead dropped at the head and flushed at the end, the same frames out).
- **Why.** The survey's "visible, editable, re-runnable". Resolve and Premiere write clip gain and keep no mark, so a person cannot
  tell matched gain from hand gain. We keep the mark because the owner asked to "re-analyse", and re-analysing needs to know what was
  matched to what.

### D8. A render may normalize itself

- **The setting.** A render preset field: `normalize: Off | ProjectTarget | Custom { target, ceiling }`. The default is Off.
- **The step.**
  1. It measures the rendered range's mix after the program stage. This is pass 1, and a pass 2 through stage copies when the ceiling
     would be crossed, as `match_program` does.
  2. It applies a gain plus the true-peak limiter (the program stage's kernel, its own instance) after the program stage.
  3. It renders.
- **Where it shows.** The report adds a line: "render normalization: +2.4 dB to −14.0 LUFS, the limiter took 0.3 LU".
- **What it leaves alone.** The project is not changed. A region render is normalized over its region.
- **Invariant 11.** Off renders byte for byte as today (t4200's golden). On is deterministic: two renders are byte-equal.
- **Cost.** One extra audio pass over the range (two when the ceiling binds). The render dialog says "measuring the sound" during
  it.
- **Why.** Premiere/Media Encoder's export step and Resolve's Deliver step. With it, one project delivers −14 and −23 without editing
  between renders.

### D9. What stays

- The program stage is one gain plus a limiter. The programme's integrated loudness is one number by the standard's own
  definition. The owner's "one number for everything" is answered by:
  - the levels below it (D3, D7);
  - the scoped reading (D2);
  - telling him plainly that the delivery norm is judged over the whole programme.
- The note says it, and the guide page says it.

## Revision of 2026-12-09: computed levels and the person's corrections (kkt-26.12.09 K4)

> DESIGN (spec-features, 2026-12-09, orch `0f1ea4a5`). It supersedes D3 (the track match) and D7 (the mark), and it narrows
> D9's rejected "re-matching". Tests t4540–t4550.

The owner's answer to C23, verbatim (`docs/ktprompts/kkt-26.12.09.txt`, row K4):

> "A хватает, выравниватель не нужен, но если что - я против чтобы я полностью всё выравнивал.. типо нужно же чтобы
> алгоритмы проставляли выравнивания везде и их уже можно было подкорректировать.. причем так, чтобы можно было еще пересчет
> сделать 100500раз и коррекции все равно оставались пользовательские (а не "запекались")"

He asks three things:
1. The program sets the levels everywhere by itself.
2. He corrects them, and any number of re-analyses keep his corrections, because they are never baked into the computed
   value.
3. No leveler: D9 and its rejected time-varying stage stand.

"100500" means "any number of times", not a count to reach or to show. The design names no number for it.

**What is built (orch `0f1ea4a5`) and why it fails him.**
- The match writes its result INTO the person's own field: `ClipEvent.gain_db`, `Track.gain_db`, `ProgramStage.gain_db`.
- The mark remembers only the gain from before.
- So a hand edit after a match drops the mark. A second match then overwrites the hand edit: the correction is baked and
  lost. That is exactly the "запекались" he refuses.
- Leveling is also manual, per selection and per track row. He asks for the opposite.

### The class (owner's rule: a problem is a class)

**The mechanism: a computed value written into the field the person also edits, so a re-run overwrites what he set.** Places
walked:

| Place | Computed into the person's field? | Re-run keeps his edit? | Verdict |
|---|---|---|---|
| Event loudness match | yes, `gain_db` | no | **this revision** (D10, D11) |
| Track loudness match | yes, `Track.gain_db` | no | **this revision**: the track's computed part is its stage's compensation (D11) |
| Program stage | yes, `ProgramStage.gain_db` | no ("Match the program" rewrites a hand-set gain) | **this revision** (D13) |
| Render normalization (D8) | no, a step of one render, not stored | not applicable | fine |
| Chroma key "Analyze" (chroma-key-upgrade D7) | yes, the key's colour and tolerance rows | no: a second Analyze rewrites a tuned tolerance | **same class, another change**: named to the orchestrator. Its result is a starting point a person tunes once, rarely re-run, so it is not taken here |
| Magic wand following (wand-follow D5) | no: a correction is a reference key, and the pass re-lays only the spans beside it | yes | fine, the model this revision copies |
| Point tracker (point-tracker) | no: a correction is a `manual` sample that the run continues from | yes | fine |
| Sync by audio | a move applied once, on request | a second sync moves again | fine: a placement made on request, not a level re-computed over an edit |
| Bin media loudness, sync pairs | readings keyed by content, edit nothing | not applicable | fine |
| Auto-ducking (R.65) | live sidechain, nothing stored | not applicable | fine |

### D10. Two layers on every level: computed and the person's

- **The rule.** Every level the program computes has two parts:
  - the **computed** part, which only an analysis writes and every re-analysis replaces;
  - the **person's** part, which only he writes and no analysis touches.

  What is heard is their sum. A re-analysis never reads the person's part to decide the computed one, except where the
  standard demands it: the program stage, D13.
- **The person's part is the field he already edits.** It keeps its meaning of "my level":
  - an event: `ClipEvent.gain_db`, the level line and the gain field;
  - a track: `Track.gain_db`, the fader;
  - the program stage: a renamed field, D13.

  A project never leveled sounds exactly as today, because the computed part is absent.
- **The computed part is the document's list**, as D7's marks were, keyed by the target. It is not a field of the event, so
  an event's `Debug` text, its fingerprint and every file without levels stay as they are.
  ```text
  Project.levels: Vec<Level>          // the root's; a reel's own list in Sequence.levels, swapped with it (swap_reel)
  Level { target: LevelTarget,        // Clip(ClipId) | Track(TrackId)
          off: bool,                  // "Not leveled": kept by every re-analysis, the computed part dropped (D14)
          aim_lu: f64,                // a track only: its events' aim relative to the project target (D11); 0 by default
          computed: Option<Computed> }
  Computed { db: f64,                 // the computed gain
             measured_lufs: f64,      // what the analysis measured
             aim_lufs: f64,           // what it aimed at
             sound: u64,              // the target's own sound as measured, the person's part left out (D15)
             held: bool }             // the computed gain reached its limit short of the aim
  Project.auto_level: bool            // the explicit switch (D12); off: nothing computed is heard
  ```
- **One door adds them, only while the project's auto-level is on (D12).** `Project::resolve_reel` (and so `effective_clips`, the engine, `sound_bytes`, the meters and the
  export) gives each audio event `add_event_gain(gain_db, computed.db)`, held at the event's top (+6.02 dB).
  - A mute stays a mute: the person's floor wins, as in a nested event's sum.
  - A track's level is read through `Project::track_gain(id)`, which is `gain_db + computed.db` held in
    `TRACK_GAIN_MIN_DB..=TRACK_GAIN_MAX_DB`. It is the one reader the audio builder (`audio.rs` `track_gain`) and the
    probe use.
  - A reader of the raw `gain_db` is the person's control only: the line, the field, the fader.
  - The held sum is never written back, so the person's part is never clipped by the computed one. That is what "not
    baked" means in the code.
- **The ranges.** The person's part keeps today's range: −60 (mute) to +6.02 dB on an event, −60 to +24 on a track. Over a
  computed part a correction moves the heard level at most 6 dB above it, and down to mute. A level further above the aim
  is the track fader's job. Nothing in the file widens.
- **Why the person's part keeps the old field, not the computed one.** The fields already mean "what he set": the level
  line, the gain field and the fader edit them, links and published parameters address `gain_db`, and a project made
  before this change reads its levels as his, which they are. Putting the computed value in the old field would have made
  every existing hand level a "computed" one, overwritten by the first analysis.

### D11. "Everywhere": what the program levels, and to what

- **Events.** Every audio event of every audio track is leveled, at the root and inside every reel, except:
  - those marked "Not leveled" (D14);
  - those on a track whose aim is Off.
  - **The aim:** the project target plus its track's `aim_lu`.
  - **Measured alone:** as the clip match does today (`program::alone`: its chain, its curves, the layers over it; no
    track stage, no neighbour, no fade). Short events (under 3 s) are measured together with the others of one track and
    source (`match_groups`), and events of an equal sound are measured once.
- **A track's aim** is the person's setting, not a correction: Dialogue (0 LU), Music (−8), Effects (−4), a number, or Off.
  These are the presets D3 already offered, now a property of the track.
  - The default is 0, so "level everything" needs no setup.
  - A music bed is one choice on its track, not a correction on each event.
- **Tracks.** A track's computed part compensates its own effect stage, and only that. It is the stem's loudness without
  its stage minus with it, the events at their heard levels; it is measured only on a track that has a stage.
  - Without a stage the stem is its events, and a computed track level would only repeat them.
  - The fader stays wholly the person's.
  - Why not "bring the stem to its aim" as D3 did: that would cancel the person's corrections on the track's events. A
    correction of +3 dB on one line would be pulled back by the track.
- **Compositions.** A reel's events are leveled inside the reel, against the reel's own track aims: its list is the
  reel's, shared by every placement.
  - A placement is an event on its parent's track and is leveled there like any event, measured as its sub-mix with its
    overrides.
  - Placements of an equal sound (no overrides) are measured once.
  - Reels are leveled bottom-up, so a placement is measured over its leveled insides.
- **The program stage** is leveled last, over the whole mix with every level below at its heard value (D13).
- **Left alone:**
  - video events;
  - a silent event: it is named "silent" and keeps no computed part;
  - the person's parts;
  - the render normalization (D8, a render's step);
  - curves on gain: they are the person's and stay on top of the sum.

  A muted event is still leveled, so that unmuting it gives its level.

### D12. Auto-level is switched on by one explicit action; re-analysis is on request

The owner's follow-up of the same day (`kkt-26.12.09.txt` line 14), verbatim: "не надо прям совсем автоматом делать - сделай
чтобы явное действие было для включения автоподгонки..". The computed layer never appears by itself: the person turns
auto-leveling on, and only then does the program set the levels everywhere.

- **The switch.** `Project.auto_level: bool`, off by default, one per project. It covers the root and every reel inside,
  and it is not a button per track. It is a check item "Auto-level loudness", which stands:
  - at the top of the Loudness panel;
  - in the Edit menu.

  A project that was never switched on sounds exactly as today.
- **Turning it on** is one explicit action and one undo step.
  - It sets the switch and starts the leveling job: every event not marked "Not leveled" on every track whose aim is not
    Off, the staged tracks, then the program stage when the stage is on (D11).
  - The job's list (`SetLevels`) lands in the same undo step while nothing else happened since (`amend_batch`), otherwise
    as a step of its own. One Undo then turns it off with its levels.
  - The job runs on the `Background` lane: the play's pressure and a render hold it, as D5 says; a play alone does not.
- **While on: re-analysis on request, any number of times.** "Level again" stands in the panel beside the switch, and in
  the event and track menus for a selection.
  - It measures only what has no computed part or a stale one (D15). An unchanged target would give the same number
    (invariant 11), so a press after nothing changed measures nothing and adds no undo step.
  - On a selection it forces its targets.
  - The panel counts what waits, for example "3 events new or changed since leveled".
  - Nothing re-levels by itself after an edit: "не надо прям совсем автоматом", and D9's reason (an edit's own loudness
    change pulled back under his hands).
  - New events wait in the count until the next "Level again".
- **Turning it off** is one undo step, and it changes the computed layer only.
  - The computed parts are no longer heard: the door adds them only while the switch is on (D10), and the stage plays
    its trim alone.
  - They stay in the file, so turning it on again is heard at once. That press measures only what is missing or stale.
  - His corrections and his "Not leveled" marks are not touched. With it off, what is heard is his parts alone: the
    project as it was before auto-leveling, plus whatever he set since.
  - Dropping the computed parts when it is turned off was rejected. It would make "on again" a full re-analysis, and the
    file loses nothing by keeping them while they are not heard.
- **While off,** "Level again" and the menu items are greyed. Their hover says "Auto-level loudness is off: turn it on in
  the Loudness panel" (checklist: a disabled control says why). The chips and the level line's tick are not drawn,
  because nothing computed is heard.

### D13. The program stage: computed gain and the person's trim

- `ProgramStage { trim_db, measured }`. `measured.gain_db` is the computed part, and `trim_db` (default 0) is the
  person's. The stage plays `measured.gain_db + trim_db`, held in `PROGRAM_GAIN_DB`.
- The stage is aimed at the target over the mix, the person's levels below included.
  - Here the analysis reads his parts, by necessity: the delivery is judged on what is heard.
  - His trim is not read: it stays on top, so a re-analysis keeps "+0.5 over the target" as +0.5.
- "Use this play" (D4) lands the computed part only.
- The old `gain_db` is renamed, so no file reads a total as a trim (D16).

### D14. How a correction shows and is edited

- **An event.**
  - **The level line** is drawn at the heard level. A short tick on the event's left edge marks the computed level, where
    the person's part is 0.
  - **Dragging the line** edits the person's part (heard − computed), within its range.
  - **The chip** "≈−14" says it is leveled to −14 LUFS. A correction adds its sign and value ("≈−14 +2"). The chip is
    amber with a dot when stale.
  - **The hover:** "Leveled −6.2 dB by the program, +2.0 dB yours: −4.2 dB heard".
  - **The menu:**
    - "Level again" (the selection, D12; greyed with its reason while auto-level is off);
    - "Remove my correction": the person's part to 0, one step;
    - a check item "Leveled by the program". Unchecked, it is "Not leveled": the computed part goes, the person's stays,
      and the state outlives every re-analysis. Rule 20: nothing grows back.
- **A track.**
  - **The header's fader** is the person's, as today.
  - **The Loudness panel's track row** shows the aim (a choice: Dialogue, Music, Effects, a number, Off), the stage's
    computed part when there is one ("stage −3.1 dB"), the fader as "yours", and the stale dot.
  - **The track menu** has the same aim choice under "Loudness aim", and "Level again".
- **The program stage.** Its panel row shows "computed +5.4 dB · yours +0.5 dB" and the trim, editable. "Match the
  program" becomes the panel's switch and "Level again"; it is not a second button (rule 24).
- **Removed from the interface:**
  - the "Match loudness…" window: its target and presets are now the track's aim;
  - the track row's "Match";
  - "Clear match", which became "Remove my correction" and "Not leveled".

  One action, one place each. Rule 9: no two controls of one meaning.
- **Texts.** "Auto-level loudness" and "Level again": "level" is the industry word for "make loudness even", and the guide says it is not a leveler (no
  change inside an event). The five catalogs carry every new line.

### D15. Stale: what "changed since" means now

- An event's `sound` is its own sound (`program::clip_sound`) with its gain field set to 0. A track's is the stem with its
  stage, its fader at 0.
  - So the person's correction never makes the computed part stale. Today's fingerprint includes `gain_db`, so a hand
    edit would read as "changed".
  - An effect, a curve, a trim, a new source or a layer over it does make it stale.
- `aim_lufs` differing from today's aim (another target, another track aim, the event moved to a track of another aim)
  makes it stale too.
- A stale computed part keeps playing as it was until the next "Level again". The chip says so.
- The interface lays the stale signs out once per model revision, as D7 does.

### D16. The file, the import door, the OTIO export

- **The file.** `levels` is written only when not empty, `auto_level` only when on, and `trim_db` only when not 0. The
  version is raised by content when any of them is present: the next free number at the merge, 20 after wand-follow's 19.
- **An older file** with `matched` (format 15–19) or with `program.gain_db` is refused by the plain Open, naming "Import
  older Kinetren project…" (R.67). Two `KT_FIXES` rows turn it into the new form:
  - each mark becomes `computed.db = gain_db − gain_before`, and the event's or track's `gain_db` goes back to
    `gain_before`. The mark existed only while the gain was the match's, so the person's earlier level is his part again
    and nothing heard changes;
  - the stage becomes `trim_db = gain_db − measured.gain_db`, or all of `gain_db` when nothing was measured;
  - a file with any mark gets `auto_level = true`, because its matched levels were asked for explicitly and must stay
    heard. The import runs no job: the other events wait in the count until "Level again".
- **OTIO.** The export writes the HEARD gain into the clip's and the track's gain, so a foreign editor hears what we hear.
  The two layers go into `metadata["kt"]["levels"]`. Our import reads them back from there; a foreign file's gain is the
  person's part with no computed one. The row in "What OTIO export loses" is rewritten.

### D17. Tests t4540–t4550

- **t4540.** Two layers in the model:
  - the door adds them, a mute stays a mute, a sum over +6.02 is held;
  - the person's field is never written by `SetLevels`, and `SetGain` never touches the list;
  - a project with no levels resolves byte for byte as before.
- **t4541.** A re-analysis keeps the correction:
  - level an event, correct it +2 dB, change its effect so its loudness moves, level again;
  - the computed part moved, the correction is still +2.0, and the heard level is the new computed + 2;
  - done five times in a loop, the same.
- **t4542.** Everywhere:
  - three tracks (aims 0, −8, Off) with events of different loudness, one with a stage, and a reel placed twice;
  - turning auto-level on levels every event on the first two tracks to their aims (±0.3 LU, measured alone);
  - nothing on the Off track is leveled;
  - the stage's compensation equals its gain change (±0.3);
  - the reel's insides are leveled once, the placements once;
  - the program stage lands last.
- **t4543.** Incremental: a second press with nothing changed measures nothing (counted passes 0) and writes nothing (no
  undo step). One changed event is the only one measured.
- **t4544.** Stale: a correction does not make it stale; an effect edit, a trim, a move to a track of another aim do.
- **t4545.** "Not leveled": it survives a re-analysis, Undo, and the file.
- **t4546.** Program stage: the trim survives "Level again" and "Use this play", and only the computed part moves.
- **t4547.** The file and the import door: an older file with marks and a stage is refused by Open with the import's name,
  and imported with the same heard levels (every event's resolved gain equal) and the layers split as D16 says. The new
  file round-trips byte for byte.
- **t4547b.** OTIO: the export carries the heard gain and the layers in `metadata["kt"]`; the round trip keeps both.
- **t4548.** UI: drag the level line on a leveled event; the hover shows both parts; "Remove my correction"; the chip's
  correction sign; the panel's count and its one button. Its PATH is in the ui-reach delta; the live scenario
  `loudness_levels` is to be written with it.
- **t4550.** The switch (line 14):
  - a fresh project has it off, and "Level again" is greyed with its reason;
  - turning it on levels everywhere in one undo step, and Undo turns it off with its levels;
  - turning it off makes the heard levels equal his parts alone (each event's resolved gain equals its `gain_db`) and
    keeps the list and his corrections;
  - on again is heard at once and measures nothing unchanged;
  - no edit while on levels anything by itself.
- **t4549.** Rest cost: the panel open with its count, on the heavy showcase, paused. No repaint and no work: the count is
  laid out once per revision.

## Rejected

- **Re-matching automatically as the edit changes.** It changes the mix under the person's hands. No surveyed program does it. A
  stale mark is shown instead, and a clean play refreshes the reading for free (D4). The revision keeps this refusal for the
  BACKGROUND (D12). What the owner asked for is an explicit switch, then re-analysis on request that keeps his corrections
  (line 14: "не надо прям совсем автоматом").
- **The computed value in the old field, and the person's part in a new one** (revision). Every existing hand level would
  read as "computed" and be overwritten by the first analysis (D10).
- **Deriving the correction as heard − computed, with only the heard level stored** (revision). A sum held at the event's
  top would clip the correction, and the next re-analysis would read the clipped value: baked after all.
- **A per-event aim** (the old match window's target for a selection) (revision). A difference along a track is a
  correction, and a whole track's difference is its aim. A third place for the same number would be rule 24's copy.
- **Bringing a track's stem to its aim** (D3 as first built) (revision). It cancels the person's corrections on that
  track's events (D11).
- **Speech/music detection to pick a track's aim** (revision). It is an analysis of its own, with its own errors. The aim
  defaults to 0, and setting it is one choice per track.
- **A time-varying program stage** (the stage's gain follows the edit by region). That is a leveler or AGC, an effect of its own
  with its own artefacts. It is not a normalization. If the owner wants one, it is a separate effect note.
- **Measuring the live meter on the device callback.** That breaks invariant 6.
- **A peak "Normalize".** Vegas and Premiere have one, and users confuse it with loudness (the survey's point 3). We do not add a
  second meaning to the word.

## Risks

- Three places that touch loudness: the program stage, the track and event matches, and the render step. The panel shows all of
  them in one list, top to bottom in signal order, so the person sees which acted.
- The live meter's integrated value differs from the analysis when the play starved. D4 refuses that play, but the readout itself
  still shows the starved value. The panel marks it "starved: 2 gaps" so it is not trusted.

## Tests (reserved t4500–t4511)

- **t4500.** The probe meter equals the pass meter: momentary, short-term, integrated, LRA and TP over the golden audio, ±0.01 LU.
- **t4501.** The play measurement:
  - a clean 1× play of the project lands the same gain as "Match the program" (±0.05 dB);
  - a starved play, a seek, a 2× play, an edit during play and a partial play are each refused, with their reason.
- **t4502.** *Retired by the owner's K5 (5.4a): the track match goes; its successor is the switch's levels, t4542.* Track
  match. Three tracks of different loudness were matched to −14/−22/−18, each stem measuring its target ±0.3 with the
  others muted, and one Undo restoring the gains.
- **t4503.** *Retired by the owner's K5 (5.4a): nothing makes a mark; its successors are t4540, t4545 and t4547b, and until
  5.1 removes the marks t4634/t4634b hold what a file carries (round trips, a hand edit, a removal).* Matched marks:
  a hand edit cleared the mark; Clear match restored the gain; an event's fingerprint moving showed the amber sign; the
  file and OTIO round-tripped.
- **t4504.** Scoped measurement. A region of the golden project measured alone equals a render of that region measured by the
  render report.
- **t4505.** Render normalization:
  - Off is byte-equal to the golden;
  - ProjectTarget −14 measures −14.0 ±0.2 with TP ≤ the ceiling;
  - two renders are byte-equal;
  - a region render normalizes over its region;
  - the project is unchanged.
- **t4506.** The waiting progress window: a play during "Match the program" shows "Waiting: playback is running" and the bar
  fraction; a render shows its own reason.
- **t4507.** The readout at rest: no repaint and no meter work while paused (idle harness counters). The live idle check runs on
  the heavy showcase.
- **t4508.** Reach: readout → panel → Match track → Use this play → Render with normalization. A live scenario with
  screenshots is written with the panel.
- **t4509.** Spare.
