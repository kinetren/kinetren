# Spec Delta

## MODIFIED Requirements

### Requirement: One text form of the render settings for kt-cli and presets
The render settings SHALL have one text form, ordered `key=value` pairs (`container`, `video`,
`encoder`, `rate`, `quality`, `bitrate`, `maxrate`, `keyint`, `bframes`, `speed`, `depth`,
`matrix`, `range`, `audio`, `abitrate`, `size`, `fps`, `title`, `comment`), parsed back to the same
settings; an unknown key or a bad value SHALL be an error naming it. `kt-cli export` SHALL take them
as `--set key=value` and as `--container`, `--video`, `--rate`, `--quality`, `--bitrate`, `--audio`,
`--size`, `--fps`; the third positional argument stays the forced encoder.
Why: the GUI and the CLI must be able to ask the same file (export spec, kt-cli).

#### Scenario: The pairs round-trip and refuse what they do not know
- **WHEN** every option is set to a non-default value, written as pairs and parsed back; then
  `speed=warp` and `colour=red` are parsed
- **THEN** the settings are equal; the two errors name `speed` and `colour`
- **TEST** t2800 (`src/libs/kt-engine/src/export_settings.rs`)

#### Scenario: kt-cli writes what its flags ask
- **WHEN** `kt-cli export demo.kt out.mkv libx264 --container mkv --audio flac --set keyint=1
  --set title=Demo --fps 25`, then `--set speed=warp`
- **THEN** the file is MKV with H.264 at 25 fps, FLAC audio and the title; the second run exits
  non-zero naming `speed`; without a video device — skip with the child's words where the test's own process
  makes no engine either, `KT_REQUIRE_GPU=1` requires it
- **TEST** t2808 (`src/apps/kt-cli/tests/cli.rs`)
