## ADDED Requirements

### Requirement: A live loudness meter measures the program output while it plays
While playing, the program output (after the program stage, before the monitoring gain) SHALL be measured by the same
BS.1770 meter the passes use: momentary (400 ms), short-term (3 s), integrated since its start, LRA and the maximum true
peak. A second instance SHALL measure the same output before the program stage. The meter SHALL count through a loop's
wraps; Reset and a seek out of the playing span SHALL clear it; a pause SHALL hold its last value. It SHALL NOT run on the
device callback, SHALL NOT read effect state, and SHALL do no work and request no repaint while nothing plays.
Why: the owner, kkt-26.12.05 z10 (H26); every surveyed editor but After Effects meters loudness live (F-AUD-015);
F-AUD-005 deferred "the live EBU mode of the meter" as its own stage. program-loudness-levels D1.

#### Scenario: The live meter equals the pass meter
- **WHEN** the golden audio project plays from its start to its end at 1× and is measured by the export pass
- **THEN** the live meter's integrated loudness, LRA and true peak equal the pass's within 0.01 LU / 0.01 dB, and its momentary and short-term series equal the pass meter's fed the same samples
- **TEST** t4500 (`src/libs/kt-engine/tests/program_player.rs`)

#### Scenario: At rest the meter costs nothing
- **WHEN** a project with heavy effects is paused after a play, and the mouse moves over the meters
- **THEN** no meter work runs and the readout requests no repaint; the readout holds its last value
- **TEST** t4507 (`src/apps/kt-app/src/program_tests.rs`), live `idle` on the heavy showcase

### Requirement: A clean play of a scope is a loudness measurement
A play SHALL keep a record of its pre-stage integrated loudness: the span played, its laps, the scope's sound
fingerprint at the start and the end, whether any burst starved (a callback underrun, a render underrun, a chunk
filled with silence because it was late), whether the rate stayed exactly 1×, and whether it was sought. When it covered
a whole scope with no starve, at 1×, unsought and with the fingerprint unchanged, it SHALL be offered as that scope's
measurement and SHALL land as an analysis result does; otherwise the offer SHALL be refused and the reason SHALL be said.
A landed play measurement SHALL cancel a queued analysis of the same scope.
Why: the owner waited for a pass while he played the project anyway (H28). The forward play and the export are
byte-equal from the same start (t3919b); a starve puts silence into the stream (invariant 6), and silence would lower
the integrated value. program-loudness-levels D4.

#### Scenario: A clean play matches the program as the pass does
- **WHEN** the project is played once through at 1×, then "Use the measurement of this play" is pressed; separately "Match the program" runs on the same project
- **THEN** both land the same gain within 0.05 dB and the same measured value
- **TEST** t4501 (`src/libs/kt-engine/tests/program_player.rs`)

#### Scenario: A play that is not clean is refused with its reason
- **WHEN** a play starves once, a play is sought, a play runs at 2×, an event's gain changes during a play, and a play starts at 0:30
- **THEN** each is refused, and the reason names the starve's time, the seek, the rate, the changed sound and the start
- **TEST** t4501 (`src/libs/kt-engine/tests/program_player.rs`)

### Requirement: A measurement has a scope the person chose
Measuring and matching SHALL take a scope: the project, the region (the loop region when one is set), or the selection,
as one block or each event on its own. Measuring a region SHALL give a reading and SHALL NOT move the program stage.
Why: Vegas measures the timeline selection when there is one; Resolve's Relative/Independent (F-AUD-015).
program-loudness-levels D2.

#### Scenario: A region measured alone equals its render
- **WHEN** a region of the golden project is measured alone, and the same region is rendered
- **THEN** the reading equals the render report's integrated loudness within 0.05 LU, and the program stage is unchanged
- **TEST** t4504 (`src/libs/kt-engine/tests/program_loudness.rs`)

### Requirement: Every computed level has the person's correction beside it
Every level the program computes (an audio event's, a track stage's compensation, the program stage's gain) SHALL be kept
apart from the person's part of that level: the computed part in the document's level list (`Project.levels`, a reel's
own `Sequence.levels`), the person's part in the field he edits (`ClipEvent.gain_db`, `Track.gain_db`,
`ProgramStage.trim_db`). What is heard SHALL be their sum, given by one door (`resolve_reel` for events,
`Project::track_gain` for tracks), a mute staying a mute and a sum held at the level's top without the person's part being
written. An analysis SHALL write only the computed part; a re-analysis SHALL replace only it; no analysis SHALL write or
clip the person's part. A project with no computed levels SHALL sound and resolve byte for byte as before.
Why: the owner, kkt-26.12.09 K4: "so that one can re-run the computation 100500 times and the corrections still stay
the person's (and not "baked in")". program-loudness-levels D10, D13.

#### Scenario: The two parts add at one door
- **WHEN** an event with a computed −6.2 dB has the person's +2.0 dB; another the person muted; another sums above +6.02 dB; a project with no levels is resolved
- **THEN** the first is heard at −4.2 dB, the muted one is silent, the third is held at +6.02 dB with the person's field still at its value; the last resolves byte for byte as before
- **TEST** t4540 (`src/libs/kt-model/tests/program_loudness.rs`)

#### Scenario: A re-analysis keeps the correction
- **WHEN** an event is leveled, corrected +2 dB, its effect changed so its loudness moves, and leveled again, five times over
- **THEN** each time only the computed part moves, the correction stays +2.0 dB and the heard level is the new computed part + 2 dB
- **TEST** t4541 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: The program stage keeps its trim
- **WHEN** the program stage is leveled, trimmed +0.5 dB, then leveled again and then given a clean play's measurement
- **THEN** only its computed gain moves; the trim stays +0.5 dB
- **TEST** t4546 (`src/libs/kt-engine/tests/program_loudness.rs`)

### Requirement: Auto-level is switched on explicitly, then levels everything, and re-analyses on request
The project SHALL have one switch, "Auto-level loudness" (`Project.auto_level`), off by default; while it is off no computed
part SHALL be heard. Turning it on SHALL be one explicit action and one undo step with the levels it lands while nothing
else happened. It SHALL level every audio event of every audio track, at the root and in every reel bottom-up, to the
project target plus its track's aim (`aim_lu`: Dialogue 0, Music −8, Effects −4, a number, or Off), each measured alone and
short events with their like; it SHALL set a computed part on each track that has its own stage, equal to the loudness the
stage takes away or adds; it SHALL level the program stage last over the whole heard mix. It SHALL leave alone events
marked "Not leveled", every event of a track whose aim is Off, video and silent events (named), and the person's parts.
While on, "Level again" SHALL re-analyse on request, any number of times. Each run SHALL measure only what has no computed
part or a stale one, an equal sound once, and write the list in one undo step, none when nothing changed. Nothing SHALL be
leveled by itself after an edit. Turning it off SHALL stop the computed parts being heard, keep them stored, and leave the
person's parts and "Not leveled" marks untouched.
Why: the owner, kkt-26.12.09 K4: "the algorithms stamped levelling everywhere", and line 14: "do not make it fully automatic
- make it so there is an explicit action for switching on the auto-levelling"; "Not leveled" survives because nothing grows
back (rule 20); no background re-level, as D9 refused changing the mix under his hands. program-loudness-levels D11, D12,
D14.

#### Scenario: Turning it on reaches everywhere
- **WHEN** a project with three audio tracks (aims 0, −8 and Off), one of them with a stage, and a reel placed twice, has auto-level turned on
- **THEN** every event of the first two tracks, measured alone, reads its aim within 0.3 LU; nothing on the Off track has a computed part; the staged track's computed part equals its stage's loudness change within 0.3 LU; the reel's insides are measured once and its two placements once; the program stage is leveled last
- **TEST** t4542 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: A second request measures only what changed
- **WHEN** the project is leveled, then leveled again with nothing changed, then one event's effect is changed and "Level again" is pressed
- **THEN** the second request measures nothing and adds no undo step; the third measures that event alone (and the program stage)
- **TEST** t4543 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: The switch, on and off
- **WHEN** a fresh project is checked; auto-level is turned on and undone; turned on again, then off, then on; an event is edited while on
- **THEN** it starts off with nothing computed heard; on levels everything in one undo step and Undo removes both; off makes every event's resolved gain equal its own `gain_db` with the list and the corrections kept; on again is heard at once and measures nothing unchanged; the edit levels nothing by itself
- **TEST** t4550 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: Not leveled stays
- **WHEN** a leveled event is marked "Not leveled", the project leveled again, the step undone and redone, the file saved and reopened
- **THEN** the event has no computed part after each, its person's part unchanged
- **TEST** t4545 (`src/libs/kt-model/tests/program_loudness.rs`)

### Requirement: A computed part says when it is stale
A computed part SHALL keep the target's own sound fingerprint with the person's part left out, and the aim it reached
for. A different sound or aim SHALL show it as "changed since leveled"; the person's correction SHALL NOT. A stale part SHALL
keep playing as it is until the next request.
Why: a correction is not a change of what is measured (D15); the stale sign is what a re-analysis on request needs.
program-loudness-levels D15.

#### Scenario: What makes it stale
- **WHEN** a leveled event is corrected by hand; another has an effect edited; another is trimmed; another is moved to a track of another aim
- **THEN** the first is not stale; the other three are
- **TEST** t4544 (`src/libs/kt-engine/tests/program_loudness.rs`)

## MODIFIED Requirements

### Requirement: Clips are matched to a target, short clips measured together
Matching chosen events to a target (the engine's `match_clips`, a part of the leveling job since the revision of
2026-12-09; its "Match loudness…" window is removed by the owner's K5) SHALL set each event's gain so that its own
integrated loudness through its chain reaches the chosen target; events shorter than 3 s on one track from one source
SHALL be measured as one material and get one correction; an event with no loudness SHALL be left and named; one whose
level ends at its largest (+6.02 dB) short of the target SHALL be named; the whole match SHALL be one undo step of
ordinary gains.
Why: Premiere's Auto-Match and Resolve's Normalize Audio Levels; Premiere's flaw with short clips.

#### Scenario: Dialogue lines of different loudness and a short one
- **WHEN** five dialogue events of different loudness, two 1 s lines 10 dB apart of one track and source and an event of silence are matched to −14, and a music event to −22
- **THEN** each long line measures −14.0 (±0.3), the music −22.0 (±0.3); the two short lines take one correction, neither its own; the silence is left and named; one Undo restores every gain
- **TEST** t3920 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: The measuring jobs yield to playback and to edits
<!-- the name is kept for the archive; since background-during-play the play's pressure holds the jobs, a play alone does not -->
- **WHEN** "Match the program" runs while the play is short of time (its pressure vote), then the pressure drops, then an event's level changes before the job ends
- **THEN** the job waits while the pressure is up and goes on after it; a play that keeps up holds nothing (background-during-play D3); its result is dropped with the notice that the sound changed; no gain is written
- **TEST** t4203 (`src/apps/kt-app/src/program_tests.rs`)
