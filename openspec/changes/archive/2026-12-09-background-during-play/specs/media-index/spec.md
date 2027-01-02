## RENAMED Requirements

- FROM: `### Requirement: Background work runs on one scheduler and pauses while playing`
- TO: `### Requirement: Background work runs on one scheduler and yields to the play`

## MODIFIED Requirements

### Requirement: Background work runs on one scheduler and yields to the play
Every background service — file thumbnails, effect cells, posters, composition strips, offline
analysis, the index, the media watch, autosave — and every job that answers a person's gesture (a
save, a media open, a decoder released) SHALL run as a job on one scheduler: job classes in a fixed
order (now, answer, near, visible, background, offline), each producer on its own lane (its own
order, one job at a time), cancellation by tokens (a lane closes with its owner), per-class counters.
The now, answer, near and offline classes SHALL run on a pool sized from this machine's cores at run
time (a quarter of them, 3 to 6); the visible and background classes SHALL run on a second pool of
lowered workers (a quarter of the cores, 1 to 3), each lowered in CPU and I/O priority at its start and
creating no thread, so a person's answer never waits behind background work and background work never
competes with the play as an equal. A playing player SHALL NOT pause the visible and background
classes; while the play is short of time — the audio ring below a third of its target, a preview frame
skipped, or an audio pass over three quarters of the time it covers — the player SHALL raise a pressure
vote, held a second after the last sign, and while it or an export runs the visible and background
classes SHALL start nothing and a running job SHALL wait at its next checkpoint. A job on the lowered pool
SHALL NOT hold a lock, a gate or a device queue that the play path takes; it reaches them through a
normal-priority aside or the arbiter. The insurance autosave runs on a lane no vote holds (capability
`durability`). A worker with nothing to run SHALL park with no clock. A ready LRU of thumbnails or
effect cells SHALL never evict what the last two UI frames drew. Decoder owners stay threads of their
own (invariant 5); a lane's job drops any source it opened before it ends.
Why: the owner, kkt-26.11.08 H15 (the scheduler may pause thumbnails, analysis and the index while
playing): "Yes" — a permission; kkt-26.12.05 line 37 (H28): "the analysis will not finish until I stop the
playback... and I am not even told about it anywhere, I just sit and wait", read under kkt-26.12.06 I2: "we
do caching even NOT AT REST!" — an analysis, a peak pyramid and a thumbnail are cached results, and
in a region loop they never ended; `docs/engine-audit.md` §2b counted about ten queue disciplines and
seven timers at rest; a filmstrip wider than its cap ordered its own pictures round in a circle (row 114).

#### Scenario: Lanes are FIFO one at a time, classes run in order, an answer never waits
- **WHEN** sixty jobs go to one lane; a pump is kicked many times over its own queue; the lowered pool's slots are held while a visible, a background and an answer job are queued
- **THEN** the lane runs them in order, never two at once; the kicks coalesce; the answer runs at once on the normal pool, then visible before background when a lowered slot frees
- **TEST** t2230 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: The background classes run on lowered workers
- **WHEN** a background job, a visible job, an answer job and a now job are posted
- **THEN** the background and visible jobs run on `sched-low` workers, lowered at their start and creating no thread; the answer and now jobs never land there
- **TEST** t4532 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: Playing pauses the background classes
<!-- the name is kept for the archive; since background-during-play: playing pauses nothing, pressure pauses the background classes -->
- **WHEN** a visible job runs to a checkpoint while a player's playing vote is up, and visible and background jobs are queued; then a pressure vote is raised, then dropped
- **THEN** under the playing vote alone they all run; under the pressure vote the checkpoint waits and nothing starts while an answer job runs, and it holds a second after the last raise; when it drops all of them run
- **TEST** t4533 (`src/libs/kt-time/src/sched/tests.rs`), t2231 (`src/libs/kt-time/src/sched/tests.rs`, rewritten: an export's vote pauses them as before)

#### Scenario: The play raises pressure only when it is short of time
- **WHEN** a play starves its output ring; separately a preview frame is skipped; separately an audio pass takes more than three quarters of the time it covers; and separately a play keeps up
- **THEN** each of the first three raises the pressure vote; the play that keeps up raises none
- **TEST** t4534 (`src/libs/kt-engine/tests/player_dynamic.rs`)

#### Scenario: A lowered job never holds what the play waits for
- **WHEN** every lane is busy during a play (thumbnails, strips, effect cells, the index, an analysis)
- **THEN** the trace's lock waits of the play path (the engine's lock, the GL gate, the cache's insert) name no `sched-low` holder
- **TEST** t4535 (`src/libs/kt-engine/tests/player_dynamic.rs`)

#### Scenario: Cancellation, supersede, a panic
- **WHEN** a lane closes with a job running and one queued; five keyed saves are queued behind a held one; a token is cancelled while its job waits at a paused checkpoint; a job panics
- **THEN** the running job sees the close and the queued one never runs; only the newest save runs; the checkpoint releases; the next job of the panicked lane runs
- **TEST** t2232 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: An abandoned answer ends its wait
- **WHEN** the job whose answer is waited for is superseded or cancelled before it answers
- **THEN** the waiter is told at once, not at the end of its grace
- **TEST** t3725 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: The cap never evicts what is on screen
- **WHEN** ten pictures stand under a cap of four and six of them were drawn this frame; then two frames pass
- **THEN** only the four undrawn are evicted; after the frames move on the cap holds, oldest first
- **TEST** t2237 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: Thumbnails wait out playback
<!-- the name is kept for the archive; since background-during-play: a thumbnail asked while playing is made while playing, and waits out pressure -->
- **WHEN** a thumbnail is asked while a player plays; then again under a pressure vote
- **THEN** the first is made while playing, on a lowered worker; the second waits and is made when the vote drops; the service has no thread of its own
- **TEST** t2238 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: A person plays while thumbnails and waveforms are pending
<!-- the showcase, not the heavy one: on the live stand (llvmpipe) the heavy one plays at a few frames a second, every skipped frame raises the pressure and its background rightly waits the whole play (D5) -->
- **WHEN** the showcase project has just opened (its files being indexed, its filmstrips ordered) and loops, Space starts playback and the timeline zooms; then pressure is forced and the timeline zooms again; then it drops
- **THEN** while playing, visible and background jobs start; under the forced pressure none starts and the new thumbnails wait; after it they start again and the pending work drains while the play goes on; no callback underrun is counted; a stop after it draws no frame
- **PATH** open the project → the filmstrips and waveforms start filling in; press Space → it plays, and they keep filling in; the pressure is forced → the filling stops, the new thumbnails wait; the pressure drops → the filling goes on and finishes while it plays; press Space → playback stops and nothing more is drawn
- **TEST** live `sched_pause` (`src/scripts/live/sched_pause.py`), t4537 (`src/libs/kt-engine/tests/player_dynamic.rs`)
