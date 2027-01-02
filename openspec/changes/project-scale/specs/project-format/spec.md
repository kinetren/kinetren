## MODIFIED Requirements

### Requirement: Project file — its own format: each entity written once
The project SHALL be read and written in ITS OWN format, not in the exchange format.

**Each entity once.** Each entity of the document SHALL be written ONCE:

- A reel is stored with its body, and its instance on the edit is a reference to it.
- An effect chain used by two or more carriers is stored once, and its carriers refer to it by its content.
- The size of the file SHALL depend on the size of the MODEL, not on the number of instances or copies. Adding a second
  instance of the same reel MUST NOT increase the file by the size of its body.

**Version and refusal.** The file SHALL carry a FORMAT VERSION and a marker on its first line, by which it is recognised by
its content, not by its extension.

- A newer version SHALL be refused, reading only the first line, with an explicit error carrying the version number and
  the name of the item by which the file can be opened.
- A file MUST NOT be presented as the project while part of it is unread: "it opened, and part of the edit is missing" is
  worse than an honest refusal.
- Breaking changes of the format are ALLOWED (the owner's decision).

**Foreign passthrough.** The remnants of an imported exchange file SHALL travel in the project in a separate field and return
on export: foreign work must not be silently lost.

**Text, line by line, deterministic.** The file SHALL be TEXTUAL, LINE-BY-LINE and DETERMINISTIC: "indexable in git" (the
owner's requirement: "I am against binary junk"). It is a stream of records:

- one entity a line, each a compact JSON object with a fixed key order;
- a long curve continued on lines of at most 64 keys right after its owner;
- the events sorted by reel, start, kind and id.

This is measurable:

- editing one event SHALL change units of lines, not the file;
- one and the same model SHALL give the same bytes;
- for foreign passthrough, unordered maps SHALL be written by sorted keys, while the order of the FOREIGN keys of the
  document SHALL be preserved.

A binary format, compression and a file written as one line MUST NOT be applied to the project file. The program's view
(scroll, zoom, playhead) MUST NOT be written into the file.

**The write** SHALL be atomic and idempotent as the exchange file's ("Atomic write is honest to power loss" and "Write
idempotence and a canonical key order" are the rules' homes).

Why: in the JSON of the exchange format there is NO object identity; the body of a reel was written anew into each of its
instances (three reels gave 15 220 clips and 115 MB). Records a line keep the diff in units of lines per entity. The sorted
events are the file's own index for opening the middle first, with no table of offsets to go stale (the owner, 2026-11-30:
"why a "streaming" format cannot be made. I am for breaking changes").

#### Scenario: A second instance of a reel does not double the file
- **WHEN** a project with a reel is saved; then the same reel is placed as a second and third instance and the project is saved again
- **THEN** the growth of the file per each new instance equals the size of a REFERENCE, not of the reel's body; for a nested scene (a reel in a reel, several instances each) the file remains orders of magnitude smaller than the same project in the exchange format
- **TEST** t810 (`src/libs/kt-model/tests/project_file.rs` — growth per instance; `src/libs/kt-otio/tests/project_file.rs` — against the exchange file)

#### Scenario: The project's round trip field by field and byte by byte
- **WHEN** a project with reels, morphers, cameras, transitions, public parameters, shared chains, a curve of 1 000 keys and foreign passthrough remnants is written, read and written again
- **THEN** the read model equals the original field by field, the second round is byte-for-byte, the passthrough is intact
- **TEST** t811 (`src/libs/kt-model/tests/project_file.rs`)

#### Scenario: The version of its own format — refusal, not a partial read
- **WHEN** a file of its own format with a version GREATER than the current one and a malformed body is opened; separately — a file of version 11 or lower; separately — an exchange file `.otio`
- **THEN** the first is rejected with the version number, from its first line; the second is rejected with its version and the name of the import item; the third is rejected with the name of the import item, rather than being read as a project
- **TEST** t812 (`src/libs/kt-model/tests/project_file.rs`)

#### Scenario: The file is indexable in git
- **WHEN** a project of about fifty events is saved; then one event is shifted and the project is saved again; separately — the same model is saved twice in a row; separately — a project with foreign passthrough is saved twice; separately — one key of a 1 000-key curve is moved
- **THEN** the file has one line per event and more; the line-by-line difference between two saves is the shifted event's line (removed and added); two saves of one model are byte-for-byte equal, with passthrough too; the moved key changes one chunk line
- **TEST** t822 (`src/libs/kt-model/tests/project_file.rs`), t4187 (`src/libs/kt-model/tests/project_scale.rs`)

#### Scenario: The write is honest about power loss
- **WHEN** writing a project is interrupted between the temporary file and the rename
- **THEN** the disk keeps either the previous project entirely or the new one entirely; the outcome of the write is a type, and a refusal does not look like success
- **TEST** t813 (`src/libs/kt-otio/tests/project_file.rs` — the atomic writer lives there)

## ADDED Requirements

### Requirement: The project file is read in one typed pass and written without a copy
Reading a project file SHALL check the version on the first line before the body, and SHALL build the model from the records
in one typed pass, without an intermediate document tree. Writing SHALL serialise the project borrowed, without cloning it,
and the relativised media paths SHALL be written through a map, not through a cloned project.

Why: the owner, C2a ("a measurement is needed to look for the narrow places"); the double parse held the whole file twice, and the write
cloned the project twice.

#### Scenario: Allocations of a read stay near the model's size
- **WHEN** projects of 10 k and 100 k events are written and read back under the counting allocator
- **THEN** a read allocates at most 3× the bytes of the model it builds and grows at most 12× between the two sizes; a write allocates no copy of the project
- **TEST** t3924 (`src/libs/kt-model/tests/project_scale.rs`)

#### Scenario: A newer version is refused before the body is read
- **WHEN** a file with a version above the reader's and a malformed body is read
- **THEN** the refusal is `TooNew` with the version, not a parse error, and only the first line was read
- **TEST** t3925 (`src/libs/kt-model/tests/project_scale.rs`)

### Requirement: A repeated effect chain is written once and referred to by its content
The writer SHALL write every effect chain (slots, bypass flags, curves, master switch) that occurs on at least two carriers
once, as a `chain` record keyed by the hash of its canonical text, and each carrier SHALL refer to it by that key. A chain
that occurs once SHALL be written in its carrier's line. The reader SHALL expand every reference into an independent copy,
and an unknown key SHALL be a named error with the carrier's address.

Why: the owner, C2c, option A ("I will place an event with 100 identical effects ten thousand times … how much room it saves and reading
speed"), confirmed 2026-11-30 (Q71: "item 1"); in the program every copy stays independent.

#### Scenario: Ten thousand copies of a hundred effects
- **WHEN** an event with 100 effects and curves is copied 10 000 times at different positions and sources, written, read back, and one copy's effect is edited and written again
- **THEN** the file is at most 1/20 of the size without the chain records; the read-back model equals the original; the edit changes only that copy in the model and a few lines in the file
- **TEST** t3926 (`src/libs/kt-model/tests/project_scale.rs`)

#### Scenario: Deterministic, and a broken reference is named
- **WHEN** a project with repeats is written twice; then a file with a reference to a missing key is read
- **THEN** the two writes are equal; the broken reference is an error naming the event
- **TEST** t3927 (`src/libs/kt-model/tests/project_scale.rs`)

#### Scenario: OTIO export writes every chain in full
- **WHEN** the project of t3926 is exported to `.otio` and imported back
- **THEN** every event carries its full chain; the import equals the model
- **TEST** t3928 (`src/libs/kt-otio/tests/project_scale.rs`)

### Requirement: A project opens on its view first and becomes the project when read whole
Opening a project file SHALL read the first line and the head records, then find the remembered view's events of the root
reel and of the reels placed there by a binary search over the sorted event lines. The view's events are read from
`view start − the reel's longest event` to the view's end plus one screen each side. The program SHALL show and play this
view's project while the whole file is read, expanded, validated and built on a background thread. When the whole is ready,
it SHALL replace the view's project and become the project with its undo baseline.

The view's project SHALL never be saved, autosaved or put into undo. An edit gesture or a save during the read SHALL wait
for the whole, with the progress shown at its place, and SHALL then apply. If the lines are found out of order, the view
phase SHALL be skipped and the opening waits for the whole. An error of the whole read SHALL close the opening with the
error.

Budgets on the reference machine, release build, a flat project of a million events:

- the view in 2 s;
- the whole in 10 s;
- any edit, scroll or zoom in 16 ms afterwards.

Tests hold counts, not time.

Why: the owner, 2026-11-30 (Q70): "item 2. and I do not understand why a "streaming" format cannot be made"; 240 MB cannot be read
and checked whole in 2 s, so the view comes first.

#### Scenario: The view phase reads the window, not the file
- **WHEN** a flat project of 100 k events is opened at a remembered view in its middle, and again at its start, under a line counter
- **THEN** the view phase reads the head, at most 2·log₂(lines) probe lines and the window's lines; the view's project holds exactly the events that touch the window; the whole read then holds all 100 k
- **TEST** t4184 (`src/libs/kt-model/tests/project_scale.rs`)

#### Scenario: A hand edit out of order costs only the fast view
- **WHEN** two event lines of a saved project are swapped by hand, and the file is opened and saved
- **THEN** the view phase is skipped and named in the trace; the whole opens and equals the model; the save writes the lines in order again
- **TEST** t4185 (`src/libs/kt-model/tests/project_scale.rs`)

#### Scenario: An edit during the read waits and then applies
- **WHEN** a large project is opened and an event in the view is dragged before the whole is read, and Ctrl+S is pressed
- **THEN** the window keeps drawing, the status reads the opening's progress, the move and the save apply when the whole is ready, the undo holds the move, and no autosave was written from the view's project
- **PATH** open a large project → the view is there at once, "opening — N %" in the status → drag an event → it waits with the progress beside it → at 100 % it moves → Ctrl+S → the title loses its star
- **TEST** t4188 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A project file of an older version opens through the import
A project file of version 11 or lower (the former pretty JSON, under `.kt` or `.ktren`) SHALL be read only by
`File › Import older Kinetren project…`, which gives an unnamed document to be saved in the current version. The reader
SHALL not learn the old form. The recents, the last project and recovery SHALL open such a file through the import in one
click.

Why: the owner's rule R.67 (an old file goes through the import, the reader does not learn old forms); breaking changes
welcome (2026-11-30).

#### Scenario: A version 11 file imports and saves as the stream
- **WHEN** a version 11 project with reels, chains and passthrough is opened from the recents, then saved
- **THEN** it opens through the import as an unnamed document; the save writes version 12 records; the model equals the old file's
- **TEST** t4186 (`src/libs/kt-otio/tests/project_scale.rs`)

### Requirement: The program is measured at a million events
`kt-cli scale` SHALL build synthetic projects of a given size and shape (flat, nested, copies). It SHALL report wall time,
allocations and peak memory of:

- the view read and the whole read;
- the open to the view and to the whole;
- write, edit and undo;
- the middle view and the full view;
- the bin;
- the OTIO export.

The paths of the project file and the model SHALL grow at most linearly under the counting guard.

Why: the owner, 2026-10-30, question 3: "hundreds of thousands - a million, a measurement is needed".

#### Scenario: The tool runs and reports every path
- **WHEN** `kt-cli scale --events 10000 --shape copies` runs
- **THEN** it prints one row for each path with time, allocations and memory, and exits 0
- **TEST** t3929 (`src/apps/kt-cli/tests/scale.rs`)

#### Scenario: Linear growth of the file and model paths
- **WHEN** the flat and nested shapes of 10 k and 100 k events are read, validated, written and indexed for the middle view under the counting guard
- **THEN** walked elements and allocated bytes grow at most 12× for a 10× project; the middle view's index query walks at most 2× more at 100 k than at 10 k
- **TEST** t3930 (`src/libs/kt-engine/tests/build_cost.rs`), t3931 (`src/libs/kt-model/tests/project_scale.rs`)
