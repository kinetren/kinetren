## ADDED Requirements

### Requirement: The kept final mix survives a restart, loaded off the render thread
The kept final mix SHALL have a durable tier, the `mix/` tenant of the project's cache folder (capability
`media-index`): kept bursts SHALL be written as they are kept, while playing too (change disk-cache-during-play), in grid-aligned blocks of 64 bursts of raw f32 per
context (linear play, a loop region's laps), a manifest per block written last, keyed by `(context, burst, mix(scene_hash, salt))` with the salt
naming the decoder's major, what makes the sound (the audio path's code and the external crates that make samples, the audio plugins of the chains, a sounding generator's plugin — not the whole build) and the identities of the SOUNDS heard in the burst's
widened range (a source whose picture plays from a copy keeps its original's). After a restart a lane of its own SHALL read the blocks matching the current scenes 8 s ahead of
the playhead and over the loop region and hand them to the render thread through a bounded lock-free channel, waiting for room when it is full; neither the prefetch thread nor the render thread SHALL call the disk for it;
the render thread SHALL take them into its store as first recordings at the start of a chunk and SHALL
never read a file (invariant 2). A restored burst SHALL behave as a kept one, its leaving settled as the
continuous play (kept-mix-settle). The export SHALL never read it.
Why: found-defects 771 — the kept mix was the render thread's memory, and every covered range was rendered
live again after a restart; durable-history-and-mix D5.

#### Scenario: A covered range plays from disk after a restart
- **WHEN** a range with Slowed and a reverb is played until kept, the mix is written, the player is dropped and a new one opens the same project and plays the range
- **THEN** the render thread hands the range out with no decode and no effect run once the runs are loaded, the samples equal the first run's kept samples, and the render thread opened no file
- **TEST** t3346 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: A stale run is not restored
- **WHEN** stored runs are asked after an event's effect value changes, after a source file is replaced with the same name, and after the store's salt changes (the decoder's major)
- **THEN** the changed bursts are misses and are rendered live, the others are restored
- **TEST** t3347 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: A copy of the picture does not lose the kept sound
- **WHEN** a source reads its picture from a copy, and the salt's list is compared with its code
- **THEN** its sound identity is its original's (the kept mix stays when the copy comes or goes), a plain source's is its identity, a sounding generator's key carries its plugin's version, and `AUDIO_PATH_VERSION` is the hash of the files and crate entries `audio-path.txt` names
- **TEST** t4145, t3347b (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: Laps and linear play stay apart on disk
- **WHEN** a loop is played for three laps and linear play passes the same range, both written and restored
- **THEN** the lap context replays only in laps after the first and the linear context only in linear play, each with the samples it was recorded with
- **TEST** t3348 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: Leaving a restored range settles the effects
- **WHEN** play leaves a restored range into an unkept one
- **THEN** the effects are brought back through the replayed frames or the settle, and the samples after the edge equal a continuous play's
- **TEST** t3349 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The handoff never blocks the render thread
- **WHEN** more restored bursts than the channel holds are read, and the render thread drains ten at a time
- **THEN** the loader waits for room and throws nothing away, every burst the disk holds comes through, and the drain never takes more than it asked
- **TEST** t3350 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The bars show restorable bursts
- **WHEN** after a restart the scan at rest finds runs for the current scenes
- **THEN** the kept-mix band shows those bursts, and they are handed out without work once loaded
- **TEST** t3351 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The audio export does not read the tier
- **WHEN** a project is exported over a filled mix tier and with it off
- **THEN** the audio outputs are byte-equal and the tier's read counter does not move
- **TEST** t3352 (`src/libs/kt-engine/tests/mix_durable.rs`)
