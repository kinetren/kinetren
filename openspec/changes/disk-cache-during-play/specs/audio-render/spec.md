## ADDED Requirements

### Requirement: The kept final mix reaches the disk while it plays
The mix tier's writer SHALL write kept bursts as they are kept, while playing, paused or editing, on a thread of its own
at a lowered priority that no pause vote holds; the render thread SHALL never wait on it, and a burst it could not take
in time SHALL stay pending under the same bound as before. A play longer than the pending bound SHALL reach the disk
whole. With nothing pending the writer SHALL wake for nothing.
Why: the owner, kkt-26.12.06 I2 — "мы делаем кэширование даже НЕ В ПОКОЕ! в этом же и смысл!!!"; written only at rest, a
long play kept only its last 2.9 min on disk (durable-history-and-mix D11, B3). disk-cache-during-play D3.

#### Scenario: A five-minute play reaches the disk whole, with no rest
- **WHEN** a five-minute range with Slowed and a reverb plays through at 1× with no pause, input arriving throughout, and the player is then dropped without a rest and a new one opens the project
- **THEN** every block of the range was written during the play, the render thread never waited on the writer, and the new player hands the whole range out with no effect run
- **TEST** t4527 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The writers rest when they have drained
- **WHEN** a heavy loop plays until its frames and mix are on disk, then the player is paused and the mouse moves over a static place for a minute
- **THEN** after the last write neither writer runs nor wakes, and the processor load matches the program with the persistent cache off
- **TEST** t4529 (`src/libs/kt-engine/tests/render_cache.rs`), live `idle` on the heavy showcase
