## MODIFIED Requirements

### Requirement: Loudness is measured in the export pass, without master gain
Export SHALL report the integrated loudness, the true peak, the LRA (BS.1770/EBU R128) and each channel's
loudness of what it hands to the encoder, measured as capability `audio-render` states it ("Loudness — BS.1770 /
EBU R 128", the rule's home: the finished buffer, no master gain). The master gain MUST NOT exist in the project
model: it is a monitoring loudness that lives only in the player. The render settings SHALL carry an optional
loudness target (integrated LUFS and a true-peak ceiling in dBTP); with a target, the export SHALL first measure
the range's sound in a sound-only pass, apply one constant gain to the target and the export's true-peak limiter
at the ceiling (capability `audio-render`, "The export's master stage"), and report the measured loudness, the
gain, what the limiter took and the result; the picture SHALL be composed once. Without a target the export
SHALL write the former sound byte for byte. No target is hard-coded anywhere: the report states the norm of the
chosen target, or that none is chosen.
Why: the number in the preview and the number in the file match BY CONSTRUCTION only if one code counts both over
the same material; normalizing after the fact would mean re-encoding the file. The owner's channel delivers
narrated video to a loudness target (kkt-26.11.20-channel, C7); T14: "не понятно что является нормой у каждого
параметра" — the former report compared every render with a fixed −23 LUFS nobody chose.

#### Scenario: Loudness hears the event level
- **WHEN** the same event is exported at 0 dB and at −10 dB
- **THEN** the difference is exactly 10 LU (±0.15), and the true peak matches the amplitude of the source
- **TEST** t406 (`src/libs/kt-engine/tests/export_loudness.rs`)

#### Scenario: The master gain is not in the measurement
- **WHEN** the project settings are printed and the export is repeated
- **THEN** there is no master-gain field in the project, and the number is deterministic
- **TEST** t407 (`src/libs/kt-engine/tests/export_loudness.rs`)

#### Scenario: The meter that export measures with
- **WHEN** the meter receives a calibration sine / an inter-sample overshoot / the same signal cut differently
- **THEN** 1 kHz at full scale = 0.0 LUFS; the true peak sees the overshoot between samples; the cutting does not change the result; the sums are in f64, because f32 accumulation over 10 minutes drifts by 0.37 LU (a guard of the APPROVAL, not of the code)
- **TEST** t403, t403b, t405 (`src/libs/kt-fx/tests/loudness.rs`) — the meter itself belongs to capability `audio-render`

#### Scenario: A normalized export lands on its target, the same bytes every run
- **WHEN** a speech-like project measuring about −24 LUFS with sparse peaks is exported with the target −14 LUFS / −1 dBTP twice, then with the target off, then the dense music project with the same target
- **THEN** the first two exports report the measured −24, a gain of +10 dB and a result of −14 ± 0.5 LUFS with the true peak ≤ −1.0 dBTP, and their audio streams are equal byte for byte; the target-off export equals the former export byte for byte (GOLDEN_AUDIO unchanged); the dense project reports what its limiter took and its result honestly, even when it lands short of the target
- **TEST** t4131 (`src/libs/kt-engine/tests/export_loudness.rs`)

#### Scenario: The pipelined export measures without composing twice
- **WHEN** the demo project is exported with a target by the pipelined and by the serial export, counting composed frames
- **THEN** both write the same packets and samples (t1451's rule holds with a target), each frame is composed exactly once, and the progress events carry a "measuring sound" phase before the audio phase
- **TEST** t4134 (`src/libs/kt-engine/tests/export_pipeline.rs`)

#### Scenario: The same sound is measured once
- **WHEN** a project is exported with a target, a title's text is changed, and it is exported again; then a fader of an audio event is moved and it is exported a third time
- **THEN** the second export runs no measuring pass and writes the same audio bytes as with the pass forced; the third measures again
- **TEST** t4138 (`src/libs/kt-engine/tests/export_loudness.rs`)

## ADDED Requirements

### Requirement: The loudness target is part of the render settings' text form
The text form of the render settings SHALL carry `loudness` (`off` or integrated LUFS from −36 to −5) and
`truepeak` (dBTP from −9 to 0, default −1), parsed back to the same settings; a bad value SHALL be an error naming
the key. Presets and the remembered last settings SHALL keep the target; a factory preset SHALL carry −14 LUFS /
−1 dBTP named by those numbers, never by a platform, and the first factory preset SHALL stay the former file.
kt-cli SHALL print, after every export, the loudness rows the render window shows, as text.
Why: one text form for kt-cli and presets (render-settings D9); rule 23 — a tool remembers what was entered.

#### Scenario: The target round-trips and is refused when out of range
- **WHEN** settings with `loudness=-14 truepeak=-1`, `loudness=-23.5 truepeak=-2`, `loudness=off` are written as pairs and parsed back; then `loudness=-50` and `truepeak=+1` are parsed; the factory presets are listed
- **THEN** the settings are equal; the two errors name `loudness` and `truepeak`; one factory preset sets −14/−1 and no factory name contains a platform's name
- **TEST** t4130 (`src/libs/kt-engine/src/export_settings.rs`), t4133 (`src/apps/kt-app/src/user_store.rs`)

#### Scenario: kt-cli normalizes and prints the result
- **WHEN** `kt-cli export demo.kt out.mp4 --set loudness=-14 --set truepeak=-1`, then the same without the target
- **THEN** the first prints the measured loudness, the gain, what the limiter took and the result against "target −14 ± 0.5"; the second prints the loudness with "no loudness target"; both exit 0
- **TEST** t4137 (`src/apps/kt-cli/tests/cli.rs`)
