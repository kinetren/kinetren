## ADDED Requirements

### Requirement: Edit versions raise the file by content; the OTIO door writes one version
A project with edit versions SHALL be written with the next free project file version, the main version
at the root and each further version in `versions`, one event per line; a project without versions
SHALL be written byte for byte as before; a build that reads an older version SHALL refuse such a file
naming its version, never open it with the versions dropped. The OTIO export SHALL write the chosen
version as the exchange file's timeline, or one file per version on "all versions"; versions SHALL NOT be
carried in the `kt` metadata; the OTIO reader SHALL keep refusing a collection root.
Why: the R.70 format rules (version by content, no partial read); the project lives in `.kt`, OTIO is a
door (CORE section of `ktprompts_v26.10`); t146 stays.

#### Scenario: Version by content and the round trip
- **WHEN** a project without versions and one with a Short (raster, markers, limit, region) are saved and read back, and the second is given to a reader of the previous version
- **THEN** the first keeps its version and bytes; the second carries the new version, round-trips exactly (both versions, the version stood in), and the older reader refuses naming the version
- **TEST** t4376 (`src/libs/kt-model/tests/project_file.rs`)

#### Scenario: An old file opens as one version
- **WHEN** files of every earlier project file version (the fixtures of t812) are opened by the new build
- **THEN** each opens as a project with only the main version, by the plain reader, with no import-door fix
- **TEST** t4377 (`src/libs/kt-model/tests/project_file.rs`)

#### Scenario: One timeline per exchange file
- **WHEN** a project with a main version and Short sharing one composition is exported to OTIO standing in Short, and then with "all versions"
- **THEN** the first file's timeline is Short with the composition inline and no trace of the main version; "all versions" writes `<name>-Main.otio` and `<name>-Short.otio`; reading a collection root is still refused
- **TEST** t4378 (`src/libs/kt-otio/tests/versions.rs`)
