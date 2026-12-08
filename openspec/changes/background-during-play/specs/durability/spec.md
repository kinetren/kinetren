## MODIFIED Requirements

### Requirement: The person's media and save gestures make no blocking call on the UI thread
Ctrl+S SHALL write the project — its text, the write and both fsyncs — on the scheduler's save lane;
the UI SHALL take the outcome within a few milliseconds or in a later frame, and the unsaved mark
SHALL clear only if no edit came while the file was written; a save in flight is finished before
the program exits. A file brought onto the timeline, a card placed from the bin, Undo and Redo of a
media's arrival and a file that came back SHALL open their file, swap or release a decoder on the
media lane, and the gesture lands when it answers. Autosave writes on a background lane, which a
playback no longer holds but the play's pressure vote and an export do (capability `media-index`), except
the insurance autosave ("The insurance autosave reaches the recovery file while playing"). On these
gestures the UI thread SHALL make no blocking call.
Why: `found-defects.md` row 98 (Ctrl+S stood 6.7 s on a busy disk) and row 148 (the UI thread opened
files and joined a decoder on media gestures); the owner: "No interface action waits".

#### Scenario: Media and save gestures block nothing
- **WHEN** a real file is brought onto the timeline, placed again from the bin, its arrival undone twice and redone twice, and the project saved with Ctrl+S
- **THEN** every gesture lands (the clips, the media, the file on disk, no unsaved mark) and the UI thread counted no blocking call; one inline open on the UI thread turns it red
- **TEST** t2236 (`src/apps/kt-app/src/ui_wait_tests.rs`)

### Requirement: The insurance autosave reaches the recovery file while playing
An autosave due after two intervals of playback or a gesture SHALL run on a lane no pause vote holds,
off the audio and the interface threads, so the recovery file holds the edit while the playback goes on.
An autosave posted and then held by the play's pressure vote or an export for another interval SHALL be
taken by that lane; the write SHALL happen once, by whichever lane starts it first.
Why: stream-memo-budget (row 513) — the "write anyway after two intervals" gate posted the job on the
Background lane the player's vote held, so nothing reached the recovery file until a pause: a crash
during a long playback lost every edit since it began. Since background-during-play a playback alone
holds no lane, and the pressure vote is what can hold the regular autosave.

#### Scenario: Written while playing
- **WHEN** an edited project plays past two autosave intervals; separately, an autosave is posted with the play's pressure vote raised and stays held for another interval
- **THEN** the recovery file holds the edit while the play goes on, in both cases
- **TEST** t2495 (`src/apps/kt-app/src/ui_wait_tests.rs`)
