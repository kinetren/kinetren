## ADDED Requirements

### Requirement: No gesture of the interface waits for the disk
A gesture that needs the disk SHALL ask it on another thread; what comes back SHALL land within the frame or in a later one,
and a failure of what the person saved SHALL be said. A Save As SHALL wait for the project's lock without freezing the
window, SHALL say that it waits, and SHALL go on without the lock when it has not answered in 10 s. Every disk call of the
interface's code SHALL stand in such a job or in the guard's list with the thread that runs it.
Why: found-defects 911, 1002; the owner, 2026-11-07 — "No interface action waits".

#### Scenario: The guard of the interface's disk calls
- **WHEN** kt-app's sources are scanned for what reaches the disk
- **THEN** each call stands in a job or in the list, and every row of the list still names one
- **TEST** t3730 (`src/apps/kt-app/src/disk_tests.rs`)

#### Scenario: A save waits for the lock
- **WHEN** a save of a newly named project meets a lock that has not answered, and another one that never does
- **THEN** no blocking call is made and nothing is written; the save goes on when the lock answers, and after the bound without it
- **PATH** File → Save As… on a disk that stands → the window goes on drawing, the status line says "Saving when the project's lock answers…" → the disk answers → "Saved"
- **TEST** t3731 (`src/apps/kt-app/src/disk_tests.rs`)

#### Scenario: An answer lands in a later frame
- **WHEN** the disk stands and the render settings and the recovery list are asked for
- **THEN** the settings are drawn at once, no blocking call is made, and the answers land when the disk gives them
- **PATH** File → Render… on a disk that stands → the settings open at once; the line about missing sources comes when the disk answers
- **TEST** t3732 (`src/apps/kt-app/src/disk_tests.rs`)
