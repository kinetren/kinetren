## ADDED Requirements

### Requirement: A live loudness meter measures the program output while it plays
While playing, the program output (after the program stage, before the monitoring gain) SHALL be measured by the same
BS.1770 meter the passes use: momentary (400 ms), short-term (3 s), integrated since its start, LRA and the maximum true
peak. A second instance SHALL measure the same output before the program stage. The meter SHALL count through a loop's
wraps; Reset and a seek out of the playing span SHALL clear it; a pause SHALL hold its last value. It SHALL NOT run on the
device callback, SHALL NOT read effect state, and SHALL do no work and request no repaint while nothing plays.
Why: the owner, kkt-26.12.05 з10 (H26); every surveyed editor but After Effects meters loudness live (F-AUD-015);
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

### Requirement: A track's loudness is matched by its gain
"Match track loudness" SHALL measure the track's stem alone (every other track muted, the program stage off) through the
track's own effects and set the track's gain so that it reaches the chosen target; its limit, silence and undo SHALL be
those of the clip match.
Why: the survey's track or bus level; the owner's "one number for everything" asks for corrections that differ along the
edit. program-loudness-levels D3.

#### Scenario: Three tracks matched to three targets
- **WHEN** a dialogue, a music and an effects track of different loudness are matched to −14, −22 and −18
- **THEN** each stem, measured with the others muted, reads its target within 0.3 LU; one Undo restores the three gains
- **TEST** t4502 (`src/libs/kt-engine/tests/program_loudness.rs`)

### Requirement: A match leaves a mark on what it moved
A clip or track match SHALL leave on the event or track a mark: the target, the value it measured, the gain before it and
the fingerprint of that event's or track's own sound. A hand edit of that gain SHALL drop the mark; "Clear match" SHALL
restore the gain before it and drop the mark in one undo step; a moved fingerprint SHALL show as "changed since
measured". The mark SHALL raise the project file by content and SHALL be written by the OTIO export into `metadata["kt"]`.
Why: the owner asks to correct, turn off and re-analyse (з10); Resolve and Premiere keep no mark, so matched gain cannot
be told from hand gain. program-loudness-levels D7.

#### Scenario: The mark follows the gain
- **WHEN** an event is matched, its sound changed by an effect, its gain then edited by hand; another event matched and cleared; the project saved, reopened and exported to OTIO
- **THEN** the first shows "changed since measured" after the effect and no mark after the hand edit; the second's gain is the one from before its match; the marks survive the file and appear in the OTIO metadata
- **TEST** t4503 (`src/libs/kt-model/tests/program_loudness.rs`), t4503b (`src/libs/kt-otio/tests/convert.rs`), t4503c (`src/libs/kt-engine/tests/program_loudness.rs`)
