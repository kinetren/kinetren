## MODIFIED Requirements

### Requirement: A folder the program removes is let go first
Before the program removes a folder it made, it SHALL let go of the handles it keeps in that folder, whatever
lane keeps the folder — the owner lock of an untitled project's cache folder first of all. A file a decoder of
this process is still reading or writing at that moment, the folder's `lock` of a drop cycle in flight at the
save, and a file another program holds, SHALL be left to the system's answer, and a later pass or the next
start SHALL take it. When the system still refuses the removal, the program SHALL say so in one record of its
trace: the folder and the system's answer. A folder the program let go this way SHALL make nothing under its
old name, whatever lane still holds it: an entry written through it keeps nothing, and an owner that writes its
own files is refused. An untitled folder that has no owner and was named more than an hour before SHALL be taken
by the next start's sweep.

Why: found-defects 1044 — Windows removes no file while a handle holds it, Linux unlinks it. The cache folder
of an untitled project stayed in the person's data folder after the project's first save until the next start's
sweep, and nothing said so. Found-defects 1049: a lane that still held the folder made it again without an
owner, and no sweep took it.

#### Scenario: An untitled cache is gone after the first save while a lane holds it
- **WHEN** an untitled project with peaks, reel previews and picture results is saved for the first time while a lane still holds the folder of its caches
- **THEN** the cache is in the new folder after the save with nothing hashed or computed again, the program no longer holds the owner lock of the untitled folder, and that folder is gone on every system
- **PATH** a project that had no name (clips in the bin, the preview played) → File → Save project → name it → Save: the caches are beside the new project's file, and the folder `untitled-…` is gone from `project-caches` in the data folder (on Windows too; before kt26.12 it stayed until the next start)
- **TEST** t3838 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A refusal of the removal is said
- **WHEN** the system refuses the removal of the untitled folder after the carry (a file of it still open, its parent taking no change)
- **THEN** the cache is in the new folder all the same; one record of the trace names the folder and the system's answer, and `kt-cli trace` prints the line; the folder stays for the next start's sweep
- **TEST** t4805 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A late write through the forgotten folder makes nothing
- **WHEN** a lane still holds the untitled folder after the first save and writes through it: an entry, an append, a store's own files, the stamps
- **THEN** nothing is made under the untitled name (before kt26.12 the folder came back without an owner and no start's sweep took it); the project's folder has what was carried and nothing of the late writes; a folder opened by its path afterwards is a new one with an owner
- **TEST** t4804 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: An old untitled folder without an owner is swept
- **WHEN** an untitled folder without an `owner` file was named two hours ago, and another a minute ago, and the start's sweep runs
- **THEN** the old one is taken; the young one stays (it may still be being made)
- **TEST** t4806 (`src/libs/kt-media/tests/cache_folder.rs`)
