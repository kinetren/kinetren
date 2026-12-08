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
| Any Background job the play holds (analysis, reel strips, thumbnails, the disk prerender) | — | none says it waits | — | **D5 for analysis.** The others are idle work the person does not wait for, with one exception: the disk prerender's state, which `cache-graphs` D3 says |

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

- **Unchanged.** The analysis lane stays `Background`, so a play pauses it. Real time first: invariant 6, and
  deadline-thread-priority D6.
- **What the progress window says.**
  - It gets its bar (H27; the fraction exists, `app.rs:2560`).
  - While the scheduler holds the job, it says why, from the pause mask: "Waiting: playback is running", or "Waiting: a render is
    running".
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

## Rejected

- **Re-matching automatically as the edit changes.** It changes the mix under the person's hands. No surveyed program does it. A
  stale mark is shown instead, and a clean play refreshes the reading for free (D4).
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
- **t4502.** Track match. Three tracks of different loudness are matched to −14/−22/−18. Each stem measures its target ±0.3 with
  the others muted, and one Undo restores the gains.
- **t4503.** Matched marks:
  - a hand edit clears the mark;
  - Clear match restores the gain;
  - an event's fingerprint moving shows the amber sign;
  - the file and OTIO round-trip.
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
