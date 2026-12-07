## ADDED Requirements

### Requirement: The kept final mix reaches the disk while it plays
The mix tier's writer SHALL write kept bursts as they are kept, while playing, paused or editing, on a thread of its own
at a lowered priority that no pause vote holds; the render thread SHALL never wait on it, and a burst it could not take
in time SHALL stay pending under the same bound as before. A play longer than the pending bound SHALL reach the disk
whole. With nothing pending the writer SHALL wake for nothing.
Why: the owner, kkt-26.12.06 I2 — "мы делаем кэширование даже НЕ В ПОКОЕ! в этом же и смысл!!!"; written only at rest, a
long play kept only its last 2.9 min on disk (durable-history-and-mix D11, B3). disk-cache-during-play D3.

#### Scenario: A five-minute play reaches the disk whole, with no rest
- **WHEN** a playing player is handed a five-minute range's kept bursts block by block, faster than real time, with no pause
- **THEN** every block of the range is on disk, each slot named, while the play still runs; handing over takes only the pending lock (the render thread never waits on the writer)
- **TEST** t4527 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The writers rest when they have drained
- **WHEN** a heavy loop plays until its frames and mix are on disk, then the player is paused and the mouse moves over a static place for a minute
- **THEN** after the last write neither writer runs nor wakes, and the processor load matches the program with the persistent cache off
- **TEST** t4529 (`src/libs/kt-engine/tests/mix_durable.rs`), live `idle` on the heavy showcase

#### Scenario: A restored mix survives the source's arrival
- **WHEN** a restart's player opens with its source opened after it (the editor's deferred opening), restores a kept loop, and the render thread then clears its kept mix for the source's facts
- **THEN** the cleared blocks are asked of the disk again and the bars show the whole loop (found-defects 1155)
- **TEST** t3652 (`src/libs/kt-engine/tests/mix_durable.rs`), live `reopen_cache`
