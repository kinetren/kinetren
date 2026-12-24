# Proposal: media-identity-fresh

## Why

The media index trusts (path, size, mtime): a file rewritten to the same size within one tick of the
system's clock keeps its identity, and `ensure_media` answers the OLD content's id without hashing —
peaks, thumbnails, loudness and the series of the old content are served for the new one. Seen red on
the real runner (found-defects 1361/1362: twelve of two hundred writes fell into one tick). The owner's
word of 2026-12-24 00:47 («b.2»): the limit is NOT accepted and not written into the spec as a limit —
it is closed by the change: a file younger than the named margin is hashed.

## What Changes

- The identity rule of `media-index` gains a freshness clause: a file whose modification time is younger
  than the named margin (`FRESH`, 2.1 s) — or lies in the future — SHALL NOT be answered from the path
  map; it is hashed. The margin covers the time granularity of common filesystems (FAT/exFAT 2 s,
  ext3 1 s) and the width of the system clock's tick (1–15.6 ms), not only the tick.
- A hash of one (path, identity) already running in this process is shared by the lanes that join it, so
  N lanes make one hash; a joined lane re-verifies the file's modification time afterwards. (The order's
  time memo is refuted in the design by reading — a same-tick rewrite is invisible to
  (path, size, mtime) — and the sound form is implemented instead.)
- Files older than the margin keep the present behavior: a known identity is reused with no hash
  (t3829 and neighbours stand).
- Said in the design, not hidden: a future mtime (clock skew) hashes on every opening — a cost, not an
  error; a writer's hand-set mtime in the past is the writer's choice and is trusted.

## Capabilities

### Modified

- `media-index`: the identity rule of "The media index is kept by content, one file per entry" gains the
  freshness clause and the shared-hash rule; four scenarios added (t4828–t4831).

## Impact

- `src/libs/kt-media/src/index.rs` (`ensure_media`), `src/libs/kt-media/src/cache_folder.rs` (the shared
  in-flight hash on `Folder`), tests of `src/libs/kt-media/tests/` (t4828, t4829, t4830 in `index_db.rs`;
  t4831 in `sidecar_stall.rs`), `docs/found-defects.md` (row 1362). No What's new line: nothing new is
  visible to a person — the change removes a silent fault of the cache (the artifacts of a rewritten file
  stop being stale); there is nothing to choose and no new surface.
