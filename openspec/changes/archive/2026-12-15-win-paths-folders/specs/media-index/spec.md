# Spec Delta

## ADDED Requirements

### Requirement: A folder the program removes is let go first
Before the program removes a folder it made, it SHALL let its own handles of that folder go, whatever lane
keeps the folder: no file of a folder being removed SHALL stay open in the process at the removal. A file
another program holds, or a decoder of this process still reads, SHALL be left to the system's answer, and a
later pass or the next start SHALL take it.

Why: found-defects 1044 — Windows removes no file while a handle holds it, Linux unlinks it. The cache folder
of an untitled project stayed in the person's data folder after the project's first save until the next start's
sweep, and nothing said so.

#### Scenario: An untitled cache is gone after the first save while a lane holds it
- **WHEN** an untitled project with peaks, reel previews and picture results is saved for the first time while a lane still holds the folder of its caches
- **THEN** the cache is in the new folder after the save with nothing hashed or computed again, the program no longer holds the owner lock of the untitled folder, and that folder is gone on every system
- **TEST** t3838 (`src/libs/kt-media/tests/cache_folder.rs`)
