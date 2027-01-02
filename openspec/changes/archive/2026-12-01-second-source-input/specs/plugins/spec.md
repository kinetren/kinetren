## ADDED Requirements

### Requirement: An effect reads a second source from anything, by one address
A plugin SHALL declare its source inputs with their kinds; a source SHALL be an event of any kind, a track, a composition instance
or a place (what stands above, below or on a numbered track at the moment), taken as made or raw; it SHALL be planned as a read,
so its frames and bursts are in the order and the bars; past its end or with nothing at its place it SHALL give no source for that
moment; a source of the wrong kind, in another reel, or closing a cycle SHALL be refused by name. The former rows that chose a
place (`vectors_from`, the key's track, the generators' `track`) SHALL NOT exist; an older file SHALL be opened through the import
door, which turns them into sources.
Why: the owner, `kkt-26.11.29.txt` line 19 ("own/track above/belowe - just extremely cheap and crude") and `kkt-26.11.30.txt`
line 4 ("you can delete the old ones, I'm for breaking changes").

#### Scenario: The refusals
- **WHEN** a sound source is set on Datamosh's Vectors, a source in another composition, and a compressor whose key reads an event whose key reads the row that holds the first
- **THEN** each is refused with its name (`WrongKind`, `OutsideReel`, `SourceCycle` with the path); the project is unchanged
- **TEST** t4395 (`src/libs/kt-model/tests/sources.rs`)

#### Scenario: A cycle is only what plays as one
- **WHEN** two Datamosh events read each other's rows a minute apart (the owner's project of kkt-26.12.07 J7, its "track above" and "track below"), 5 s apart, and together; two compressors key from each other's rows together, touching end to start, touching with a crossfade into the second at the touching point, and together with one key read raw
- **THEN** every Datamosh case is valid and the command that sets the second source is applied; the two keys together, and touching with the crossfade (its handle plays the second where the first still sounds), are refused as a cycle with both in its path; touching or with a raw key they are valid. The check works on (event, slot): a slot depends on the slots before it; a read of a row takes the events the reader meets while it plays (its extent widened by a crossfade's handles; a sound row's events by their played extents too, a picture row's by their extents); a stream kind reads its source as made only up to the source's first stream slot, any other slot takes the source whole; a raw read is no edge
- **TEST** t3654 (`src/libs/kt-model/tests/sources.rs`)

#### Scenario: An old file comes in through the door
- **WHEN** a project with Datamosh "track_above", a compressor keyed by track 2 and a waveform generator hearing track 3 is opened by Open, then by the import item
- **THEN** Open refuses naming the import item; the import gives `Place::Above(1)`, `Track(2)` and `Place::Number(3)`, and renders as before
- **TEST** t4396 (`src/libs/kt-otio/tests/legacy_import.rs`)

#### Scenario: A source is read like any read
- **WHEN** Datamosh takes its vectors from an event on another track (as made), the event is moved by 2 s, then deleted; and a compressor keys from a composition instance's sound
- **THEN** the vectors come from that event's frames at the same timeline moment and are in the order's list; after the move they follow it; after the deletion the mosh uses its own vectors and the box says the source is gone; the key follows the instance's rendered sound
- **TEST** t4397 (`src/libs/kt-engine/tests/sources.rs`)

## MODIFIED Requirements

### Requirement: Every effect a person picks is a plugin; each reason it was core is a contract
Every user-facing effect SHALL be a plugin. What kept a kind in the core SHALL be a contract any
plugin can use:
- a POSITIONED tap: the stage's size, the sub-sample's coordinate and the burst index;
- a GEOMETRY program of the host's primitives with one open primitive, a plugin warp of the
  normalized centered space with one WGSL function;
- an exact LONE path for a series of length 1 without a scale change;
- a HOST-REFERENCE row: a camera, with a role the host routes by;
- a SOURCE declaration: the kind of what the slot's source input takes (a picture, a matte, a sound), which the host
  routes from the slot's source (second-source-input: the compressor's key);
- a TIME-WARP declaration: the slot whose rate consumes the source.
The core keeps only what is not a picked effect: the Geometry lead node, the strength marker
LayerMix and the read-only CamMotion form. The barrier kinds are plugins too, with a GPU
pass graph.
Why: the owner (2026-10-30): "take ALL the effects out — a mechanism as flexible and extensible as
possible". A kind kept core for a reason is a reason a third-party effect could never have.

#### Scenario: A positioned tap measures its own stage
- **WHEN** vignette, moved into a plugin, runs alone, inside a fused geometry series that zooms before it, and as a barrier between two blurs
- **THEN** the frames are within the point-wise tolerance of their stored frames (its radius measured on its own stage), the series stays one pass, and the assembled text passes the sub-sample's coordinate to the tap and the stage size in `b.zw`. Noise and greenscreen, whose barrier position is a kernel of its own (integer, K×), move with the barrier pass graph
- **TEST** t992 (`src/libs/kt-gpu/tests/parity.rs`)

#### Scenario: A geometry program fuses and keeps its rules
- **WHEN** the five warp kinds, corner_pin, event_grid and pan3d, moved into plugins, run in series of any length
- **THEN** the frames are within the geometry tolerance of their stored frames, a series of geometry plugins is one pass, event_grid's exact tile program still decides from the primitives, and pan3d's points behind the camera and outside the quad stay transparent
- **TEST** t993 (`src/libs/kt-gpu/tests/parity.rs`), t944, t298

#### Scenario: The exact lone path keeps a permutation's bytes
- **WHEN** a moved mirror runs alone without a scale change, and then in a series and with a change of scale
- **THEN** alone it takes the plugin's exact path and gives t297's bytes; in a series or with a scale change it is a step of the fused pass
- **TEST** t994 (`src/libs/kt-fx/tests/geo_fuse.rs`), t297

#### Scenario: A host-reference row routes without engine code
- **WHEN** a compressor, moved into a plugin, keys on another track through its slot's sound source; the project is saved, reopened and rendered; a second plugin with a sound source input, unknown to the engine, keys on the same track; the key track is deleted and a new track added
- **THEN** the file holds the key on the track's wiring (the slot's source, absent when none) and the device's own text has none; the reopened project sounds the same; the second plugin receives the key signal through its declared source with no engine code naming it; the deleted track's key is kept (rule 20, t772: no edit of another device on the user's behalf) and its id is never handed to the new track, so the key does not start listening to someone else's signal
- **TEST** t995 (`src/libs/kt-engine/tests/sidechain.rs`)

#### Scenario: A declared time warp drives the source the way the variant did
- **WHEN** Slowed+Reverb, moved into a plugin with a time-warp declaration, plays a curved signed rate on a linked A/V pair, is cut by a morpher layer and reversed
- **THEN** the source windows, the frame map, the link-group sync and `clip_slice`'s anchor equal those of the frozen variant, the per-kind sound table and `GOLDEN_AUDIO` do not move, and a second warp slot in one chain is refused
- **TEST** t996 (`src/libs/kt-engine/tests/plugin_sound.rs`), t973c, t11
