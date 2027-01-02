# Proposal: background-during-play

> DESIGN (spec-engine, 2026-12-08, orch `a8ad42f3`). The owner's H28 (kkt-26.12.05 line 37), read under his rule of
> 2026-12-06 (kkt-26.12.06 I2). Built by mosh-sharp. Tests reserved t4532–t4539.

## Why

The owner, kkt-26.12.05 line 37 (H28):

> "the analysis will not finish until I stop the playback... and I am not even told about it anywhere, I just sit and wait"

And his later rule, kkt-26.12.06 (I2), given for the disk cache:

> "we do caching even NOT AT REST! … otherwise in the region loop it will never build the cache at all until the user
> stops"

**What the program does.** Since one-scheduler (kkt-26.11.08 H15, "Yes"), a playing player raises a vote, and that vote
pauses the scheduler's `visible` and `background` classes. Those classes carry:
- file thumbnails, effect cells and composition strips;
- the index (waveform peaks), listen series and the media watch;
- posters, analyses (loudness, program, clips, tracks, reading, key) and the regular autosave;
- proxy copies.

**What that means for the person.** None of this moves while the project plays. A person who works in a region loop
never sees the analysis end, the waveforms of new media, or the strips. ui-classes-12-05 (t3756) made the bar SAY that
the play holds it. It did not make the work go on.

**Why the old rule no longer stands.** H15's "Yes" was permission to pause, not a requirement. The owner's later rule
says cached results are built during play. An analysis result, a peak pyramid and a thumbnail are all cached results:
they land in the sidecar or the cache folder.

## What Changes

- **The play no longer pauses background work.** The `PLAYING` reason stops pausing the `visible` and `background`
  classes.
- **A new pressure vote, `PRESSED`, pauses them instead,** exactly as `PLAYING` did, at the same checkpoints. The player
  raises it only while the play is short of time:
  - the audio ring runs low;
  - a preview frame is skipped;
  - the render thread loses its slack.
  It holds at least a second after the last sign.
- **The pausable classes run on a second, lowered pool.** Its workers are created lowered (lower CPU priority, idle I/O
  priority) and are leaves.
  - The normal pool keeps `now`, `answer`, `near` and `offline`.
  - A job's device class is already its lane's, so its GPU work waits behind the preview at the arbiter.
  - No job on the lowered pool may hold a lock or a gate that the play path takes (found-defects 1165's class).
- **An export still pauses them** (`EXPORT`), as does a close (`CLOSING`). Both are unchanged.
- **The analysis bar moves while playing.** It says it waits only while the pressure vote holds.
- **The contracts change:**
  - t2231: a play pauses nothing, and pressure pauses.
  - t2238: a thumbnail asked while playing is made while playing.
  - live `sched_pause`: the strips and waveforms fill in during play, and stop under pressure.
  - t3756: the bar moves while playing.
  - The insurance autosave's held case is now pressure, not play.
- **A measurement on the heavy showcase, judged.** With background work on and off during play:
  - V-skipped and callback underruns within the off run's spread;
  - the program at rest unchanged.

## Capabilities

- `media-index`: "Background work runs on one scheduler and pauses while playing" is renamed and rewritten ("… yields to
  the play"), with its scenarios t2231, t2238 and live `sched_pause` rewritten and new ones added.
- `durability`: the autosave sentence of "The person's media and save gestures make no blocking call on the UI thread",
  and "The insurance autosave reaches the recovery file while playing", whose held case is now a pressure vote.
- `ui-reach`: the bar requirement lives in the active change `ui-classes-12-05`. Its delta is edited in place (task 3.2),
  or turned into a MODIFIED here if that change is archived first.

## Impact

- kt-time `sched` (the pool, the reasons), kt-engine `player` (the pressure vote), kt-app (the bar, the lanes' walk).
- No file format, no OTIO change.
- Tests: t2231, t2238, t2495 and t3756 are rewritten by this request. Live `sched_pause` is rewritten. New tests are
  t4532–t4537. t4538–t4539 are spare.
