# Spec Delta

## ADDED Requirements

### Requirement: A segment that goes takes its open reader with it
The disk tier's reader thread SHALL let a segment's reader go before the segment's files are removed — a
segment evicted for room, an entry of another salt, a segment that does not read back — and a reader whose
frame did not read back SHALL NOT be kept. Where the cache folder removes a segment's files itself — its
cycle out of room, Delete — the disk tier SHALL forget the segment and hand it to the reader thread when it
takes the folder's list of the dropped, and the thread SHALL let the reader go and finish a removal the open
handle refused. A lookup — whether a moment is still held — SHALL wait for no reader and touch no file: it
runs on the displayed frame's thread, and the wait belongs to those about to remove the files themselves.
Windows removes no file a handle of the process still holds: a reader left open kept the segment on disk
while the index and the folder counted its bytes free.
Why: found-defects 1194 — under wine t2980 found the truncated segment still on disk; on Linux an open
file is removed just the same, so the red was Windows's alone.

#### Scenario: A reader that failed, a segment that goes
- **WHEN** a segment's reader fails its frame, and again a segment just read is evicted for room or asked under another salt
- **THEN** the failed reader is dropped before the miss is answered and its segment's files are gone; the evicted or refused segment's reader is let go before its files are removed
- **TEST** t3687, t3688 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A segment the cache folder dropped
- **WHEN** a segment just read is dropped by the cache folder — Delete, or its cycle out of room — and the tier is asked again
- **THEN** the segment is a miss and is held no more; its reader is let go and its files are gone by the reader thread's next turn — on Windows too, where the folder's own removal met the open handle
- **TEST** t3689 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A lookup waits for nobody
- **WHEN** the displayed frame's thread asks whether a moment the cache folder dropped is still held while the reader thread stands in a reader's drop
- **THEN** the answer comes while the reader still stands, and the asking thread removes no file; the reader is let go and the files are removed when the thread's turn comes
- **TEST** t4901 (`src/libs/kt-engine/src/render_cache.rs`)
