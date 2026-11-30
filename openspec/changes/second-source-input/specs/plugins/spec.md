## ADDED Requirements

### Requirement: An effect reads a second source from anything, by one address
A plugin SHALL declare its source inputs with their kinds; a source SHALL be an event of any kind, a track, a composition instance
or a place (what stands above, below or on a numbered track at the moment), taken as made or raw; it SHALL be planned as a read,
so its frames and bursts are in the order and the bars; past its end or with nothing at its place it SHALL give no source for that
moment; a source of the wrong kind, in another reel, or closing a cycle SHALL be refused by name. The former rows that chose a
place (`vectors_from`, the key's track, the generators' `track`) SHALL NOT exist; an older file SHALL be opened through the import
door, which turns them into sources.
Why: the owner, `kkt-26.11.29.txt` line 19 ("own/track above/belowe - ну прям крайне дешево и топорно") and `kkt-26.11.30.txt`
line 4 ("старые можешь удалить, я за breaking changes").

#### Scenario: The refusals
- **WHEN** a sound source is set on Datamosh's Vectors, a source in another composition, and an event whose Vectors read a track that holds the event
- **THEN** each is refused with its name (`WrongKind`, `OutsideReel`, `SourceCycle` with the path); the project is unchanged
- **TEST** t4395 (`src/libs/kt-model/tests/sources.rs`)

#### Scenario: An old file comes in through the door
- **WHEN** a project with Datamosh "track_above", a compressor keyed by track 2 and a waveform generator hearing track 3 is opened by Open, then by the import item
- **THEN** Open refuses naming the import item; the import gives `Place::Above(1)`, `Track(2)` and `Place::Number(3)`, and renders as before
- **TEST** t4396 (`src/libs/kt-otio/tests/legacy_import.rs`)

#### Scenario: A source is read like any read
- **WHEN** Datamosh takes its vectors from an event on another track (as made), the event is moved by 2 s, then deleted; and a compressor keys from a composition instance's sound
- **THEN** the vectors come from that event's frames at the same timeline moment and are in the order's list; after the move they follow it; after the deletion the mosh uses its own vectors and the box says the source is gone; the key follows the instance's rendered sound
- **TEST** t4397 (`src/libs/kt-engine/tests/sources.rs`)
