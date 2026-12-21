## ADDED Requirements

### Requirement: What an export paused resumes at its end
A thread that parks while an export runs (the prerender of heavy moments, the source copies) SHALL be woken by
the export's end alone.

Why: found-defects 915 — parked under the export's vote the prerender slept until the person played or edited:
after a render the heavy moments stayed unprepared, and a project opened during one kept its bars dim.

#### Scenario: The export ends and nobody touches the program
- **PATH** A project with a heavy effect at rest → render it → the render ends → without a click the bars over the heavy range grow bright
- **WHEN** an export's vote goes down while the prerender has moments to make
- **THEN** it makes them
- **TEST** t2984 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: A vote's end is heard
- **WHEN** the last vote of a reason goes down
- **THEN** the threads registered for it are told, and nothing is told past a registration
- **TEST** t3261 (`src/libs/kt-time/src/sched/tests.rs`)
