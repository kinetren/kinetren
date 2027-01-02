# Spec Delta

## ADDED Requirements

### Requirement: A loss of a video device is one block in the journal and one event of the trace
At the moment a video device is lost, refuses a frame or is restarted by the program, the journal SHALL
receive one record for the loss (`GPU-LOSS`) and one line per attempt (`GPU-RESTART`), and the block SHALL
name: the time; the role of the device (display, preview, headless, export, compute); the source — lost
(wgpu's reason and the driver's message), refused (the site and wgpu's words) or validation (wgpu's
words); the adapter's name, type, backend and vendor:device; the driver and its version; the program's
version and the operating system; the bytes held on the device by each tenant of the memory ledger; the
work in flight — the actors of the video path that work and why, whether the preview plays, whether an
export or a wand pass runs; the number of uncaptured errors seen on each role before, with the last line
of each; and the attempt's number. The same facts SHALL be one typed event of the trace, and each
attempt and its result an event. The block SHALL be built without a lock of the player or of the model,
on any thread, and its absence SHALL never be a reason to fail.
Why: the owner's kkt-26.12.20 M8 — "we need either to understand now why it is lost, or for the future
place traces for understanding, or were the current trace files enough to understand past problems?". By the
rows of found-defects they did not: 682 (who held the GL context was inferred, not seen), 934 and 994 (one
thread's stack), 600 (no symbols of the driver), 1187 (no stack, "a ranking, not a proof"); and no row of
a lost device names its cause, for the journal line said the one word. What the trace already had — the
adapter and the driver per role — it had only when the trace was on, and never next to the error.

#### Scenario: A loss is read from the journal
- **WHEN** the preview's executor is lost
- **THEN** the journal's file holds one `GPU-LOSS` record with every line of the block, and one line per attempt
- **TEST** t4663 (`src/apps/kt-app/src/video_recovery.rs`: the lines of the block), t4664 (the same file: the journal's file)

#### Scenario: The block costs nothing where nothing is lost
- **WHEN** no device is lost in a session
- **THEN** no record of a loss is written and no lock of the player is taken for it
- **TEST** t4664 (`src/apps/kt-app/src/video_recovery.rs`, its second scene)
