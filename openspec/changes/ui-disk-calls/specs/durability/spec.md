## ADDED Requirements

### Requirement: No gesture of the interface waits for the disk
A gesture that needs the disk SHALL ask it on another thread; what comes back SHALL land within the frame or in a later one,
and a failure of what the person saved SHALL be said. A Save As SHALL wait for the project's lock without freezing the
window, SHALL say that it waits, SHALL be a save in flight (another project and a close wait for it), and SHALL go on when it
has not answered in 10 s; a late answer SHALL still be taken. An answer about a project SHALL NOT land in another one nor in a
closing program; what the person asked to be written SHALL go on over another project and be waited for by the close. Every disk call of the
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

#### Scenario: A save waiting for its lock is not lost
- **WHEN** a Save As of a document nobody edited waits for its lock and File → New is asked; two files are claimed in turn and the second is another copy's; a lock answers after the bound that another copy holds it; a Save As waits at the close
- **THEN** the new project comes after the file is there; nothing is written over the other copy's project and the question is asked; the late answer is asked about at the next save; the close writes the file
- **PATH** File → Save As… on a disk that stands → "Saving when the project's lock answers…" → File → New → the file is written, then the new project
- **TEST** t3738 (`src/apps/kt-app/src/disk_tests.rs`)

#### Scenario: An answer lands where it was asked
- **WHEN** a share that stands holds a question of the project, the program's question and a write are asked beside it, another project is opened, the share answers; a question and a write stand at the close
- **THEN** the program's and the write's answers come while the share stands; the project's question lands nowhere; the close waits for the write and drops the question
- **TEST** t3739 (`src/apps/kt-app/src/disk_tests.rs`)

#### Scenario: A late removal takes no newer recovery
- **WHEN** a recovery file's removal waits for the disk and a newer state is written there, with revisions of another app
- **THEN** the newer state stays; with none written the file is gone
- **TEST** t3740 (`src/apps/kt-app/src/disk_tests.rs`)

#### Scenario: What the person saved is tried again at the close
- **WHEN** a kept write fails and another waits on a standing disk at the close; an unreadable file's first write fails before it was moved aside
- **THEN** the first is written again and named when it fails again, the second is named when the bound runs out; the next write moves the unreadable file aside
- **TEST** t3728, t3741, t3743 (`src/apps/kt-app/src/later.rs`)

#### Scenario: A render starts once and from its window
- **WHEN** Render is pressed twice while the disk has not said whether the chosen file is there, and the settings are cancelled; then Render is pressed again with the disk answering
- **THEN** one question was asked and said; the answer of the cancelled window starts nothing; the second press starts one render, and the file it makes is not asked about
- **PATH** File → Render… → Render → a file on a disk that stands → "Looking whether the file is there…" → Cancel → the disk answers → nothing starts
- **TEST** t3744 (`src/apps/kt-app/src/disk_tests.rs`)

#### Scenario: A save at the close takes its recovery away
- **WHEN** a save is writing as the program closes and the disk lane holds the removal of the recovery file it made stale
- **THEN** the project is saved and its recovery file is gone before the close ends
- **TEST** t3745 (`src/apps/kt-app/src/disk_tests.rs`)
