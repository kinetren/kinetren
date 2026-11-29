## ADDED Requirements

### Requirement: A key written before opens with its rows and the new rows raise the file by content
A greenscreen slot of an older file SHALL read with its rows as they are and SHALL be written back with the same text;
the new rows SHALL be omitted at their defaults, and a file holding any of them SHALL take the next free project file
version, which an older build refuses by naming it.
Why: R.70's rules; A22 changes the picture, not the file.

#### Scenario: Old keys keep their text, new rows raise the file
- **WHEN** a project with a key of the older rows is saved and opened, also with a curve on `tolerance` within the older range and with a formula on it; then each new row is set, `tolerance` goes past 200 by its value, by a key of a curve or by an instance's override, and a new row is published from a reel
- **THEN** the first text is format 1, holds none of the new rows and reads back the same, the curve with it; each of the others carries the new version; a version above what the build reads is refused naming it
- **TEST** t3561 (`src/libs/kt-model/tests/plugin_format.rs`)
