# Spec Delta

## ADDED Requirements

### Requirement: A native death on Windows is recorded in the data folder
On Windows the editor's process SHALL carry the native-death catcher from its start — not behind a
variable — and its records SHALL be written into `<data>/kt-app-crash.raw` (`journal::NATIVE_RAW`),
appended lazily by the handler itself, so a person's launch (no stderr anywhere) leaves the module, the
offset and the named frames of the death in the data folder, where the supervisor's report takes them.
The record budget SHALL be spent on hardware exceptions only: a C++ exception (`0xE06D7363`) SHALL be
counted in one line and SHALL NOT spend a record.
Why: the owner's stand (Windows 10, Intel HD 4000) died in `ig7icd64.dll` and the report said "access
violation" alone; the stand's run with the catcher proved the records name the module and the frames —
and that C++ exceptions of the debug layer ate the whole budget of eight in 0.46 s before the real crash.

#### Scenario: A person's launch leaves the death's record in the data folder
- **WHEN** the editor dies natively after a launch with no variables
- **THEN** `<data>/kt-app-crash.raw` carries the record: the code, the module and its offset, the frames
  with their names; the supervisor's report carries the record whole
- **TEST** t4683 (`src/libs/kt-time/src/fault.rs`: the sink's policy — the file's writes; the supervisor's
  read is the journal's own tests)

#### Scenario: C++ exceptions do not spend the record budget
- **WHEN** benign C++ exceptions (`0xE06D7363`) are raised — the debug layer's probes raise dozens
- **THEN** they are counted in one line ("N C++ exceptions were caught and are not recorded") and the
  record budget stands for the hardware exceptions that follow
- **TEST** t4684 (`src/libs/kt-time/src/fault.rs`)
