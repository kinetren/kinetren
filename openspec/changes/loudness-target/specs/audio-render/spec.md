## ADDED Requirements

### Requirement: The export's master stage — one gain and a true-peak limiter
With a loudness target, the export's audio pass SHALL apply, after the mix and before the meter and the encoder,
one constant gain (target minus the measured integrated loudness, computed once in f64) and a true-peak limiter at
the ceiling. The limiter SHALL detect peaks on the ×4 oversampled signal with the meter's own interpolator (one
home of its coefficients), SHALL be compensated for its look-ahead so its output is sample-aligned with the mix,
and SHALL report its largest reduction and the loudness it took. The stage is a core node, not an effect a person
picks; it SHALL NOT exist on any path but an export with a target and the player's "Listen as delivered"; offline
paths that are not an export (reel previews, probe) SHALL NOT run it. Its output SHALL be the same bytes on every
run and on every path that runs it over the same range.
Why: the Limiter effect holds SAMPLE peaks; a target's ceiling is a TRUE peak (BS.1770 Annex 2), and a meter and a
limiter reconstructing differently would disagree about the same file.

#### Scenario: The limiter holds the true peak and keeps time
- **WHEN** a quarter-rate sine at 45° (samples at −3 dBFS, the wave at 0) raised by 10 dB, followed by a single click at a known sample, passes the stage with a −1 dBTP ceiling
- **THEN** the meter reads the output's true peak ≤ −1.0 dBTP; the click comes out at the same sample index as it went in; the stats report a reduction of at least 10 dB; two runs give the same bytes
- **TEST** t4132 (`src/libs/kt-fx/tests/true_peak_limiter.rs`)

### Requirement: The meter reports each channel
The loudness meter SHALL report, besides the summed result, each channel's integrated loudness and true peak,
gated per channel with the same gates; the summed result SHALL be unchanged byte for byte. A channel below the
absolute gate while the other is above it SHALL read "silent"; the report SHALL flag channels more than 3 LU
apart.
Why: T14 — "сильным неприятным gain на одном канале или например на тишине у другого": the summed number hides a
lop-sided or dead channel.

#### Scenario: A loud left and a silent right are seen
- **WHEN** a tone on the left only, then the left 6 dB louder than the right, then both equal, are measured
- **THEN** the first reports the right channel silent; the second reports the channels 6 LU apart (± 0.1); the third reports them within 0.1 LU; the summed LUFS/LRA/dBTP of all three equal the former meter's to the last bit
- **TEST** t4135 (`src/libs/kt-fx/tests/loudness.rs`)

### Requirement: Listen as delivered plays the export's master stage
With "Listen as delivered" on, the player's render thread SHALL apply the master stage of the chosen target to the
mix it plays — the kept final mix included — before the master gain, with the gain measured for the play range by
the export's measuring pass run as an offline analysis job; the stage's state SHALL belong to the render thread and
reset on seek; its look-ahead SHALL count as the chain latency so the picture stays in sync. Until the measurement
lands the player SHALL play the mix and say so. Off, the player SHALL be as before.
Why: Q2 (a) — the person hears the delivered sound without rendering; the fader stays his listening volume.

#### Scenario: The preview's stage is the export's stage
- **WHEN** a range is played with "Listen as delivered" on after its measurement landed, the played samples before the master gain are collected, and the same range is exported with the same target
- **THEN** the samples equal the export's audio over the range byte for byte; with the switch off they equal the former preview
- **TEST** t4139 (`src/libs/kt-engine/tests/player_dynamic.rs`)
