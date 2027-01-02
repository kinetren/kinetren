# Design: media-identity-fresh

## Context

`ensure_media` (`src/libs/kt-media/src/index.rs:282`) knows a file by (path key, size, mtime_ns): the
path map (`media/paths.tsv`, one row a note) answers a known identity with the content id — the
xxh3-128 of the whole file — and only an unknown or diverging identity is hashed. The real runner
twice red the scene where twelve of two hundred same-length writes fell into one tick of the clock:
the identity of write *i* equalled write *i−1*'s, the old id was answered without a hash, and the map
came 188 lines short (found-defects 1361; the limit itself is row 1362). The owner's word «b.2»
(2026-12-24 00:47): the limit is not accepted — a file younger than the named margin is hashed.

The capability's design already says the identity is "size/mtime/xxhash, and only the affected part is
rebuilt" (`openspec/specs/media-index/design.md`, "The sidecar DB as a cache"). The freshness clause
keeps that decision and closes its blind corner; no "Revision" item is needed — nothing earlier is
reverted, the trusted side of the rule is narrowed to the files where it can be trusted.

## Decision 1 — the margin is 2.1 s, and why exactly

A just-written file's computed age (`now − mtime`) can exceed its true age by the ROUNDED-DOWN
storage of the mtime: FAT/exFAT keep 2-second granularity (a write at `:00.9` is stored `:00.0` —
up to 2 s early), ext3 1 second; the finer filesystems (ext4, NTFS, APFS, HFS+) keep 10–100 ns. On
top of that stands the width of the clock's tick that stamps the write: 1–15.6 ms on Windows, 1–4 ms
Linux jiffies. The margin must therefore exceed the largest rounding (2 s) plus the largest tick
(15.6 ms) for the computed age of a just-written file to stay inside it on every common filesystem:

    FRESH = 2.1 s  =  2.0 s (FAT/exFAT granularity)  +  0.016 s (the tick)  +  ~0.08 s of slack

The orchestrator's guess of 2.1 s is confirmed by this arithmetic: 1.1 s would miss FAT (a just-written
file computed at up to ~2.9 s of age would be TRUSTED — the very fault returns); 3 s and more would
hash files that sit untouched for seconds (the cost is one hash of a file opened twice within the
margin — the files that move at all). A clock stepped BACKWARDS between the write and the ensure makes
a fresh file look old: it is trusted — that is the cost of mtime identity at all, said here (the
order's item 4 spirit).

On the wire: `FRESH: Duration = Duration::from_millis(2100)` in `src/libs/kt-media/src/index.rs`, the
freshness test by `mtime_ns` against `SystemTime::now()`'s nanoseconds: fresh when
`now_ns − mtime_ns < FRESH_NS` (an mtime in the future — `mtime_ns > now_ns` — is fresh too).

## Decision 2 — where the rule lives

In `ensure_media`: the identity is read as today; a fresh or future mtime skips the map lookup (the
map is neither trusted nor consulted), and the file goes to the hash; the note, the compaction and the
`held`/`Rebuilt` verdict keep their shape (`held` falls to "the folder holds `media/<id>`" — the map
side of the verdict is empty for a fresh file). Files older than the margin walk the present path:
a known identity is `Reused` with no hash (t3829, t4829), an unknown one is hashed (t16).

## Decision 3 — the process memory: the sound form (the order's item 2, taken with a named deviation)

The order words a TIME memo: (path, identity) → hash time, alive no longer than the margin, so N lanes
make one hash. **That memo is refuted by reading**: a same-tick rewrite is invisible to
(path, size, mtime) — the rewrite stores new bytes under the SAME identity — so a memo hit within the
margin would serve the previous content's hash for new bytes and re-create the 1361 fault inside the
margin. The witness is t1460 itself: twelve of two hundred writes collided on the runner, and the
order's own test (c) demands that scene green WITHOUT the test setting mtimes by hand — a time memo
fails it (each collision takes the memo's old id, the map stays 188 lines).

The sound form implemented instead: **a single-flight hash per (key, identity) on the folder**. The
first lane to hash a (key, identity) registers the in-flight hash, hashes, notes, and removes the
registration; the lanes that JOIN while the hash runs wait for its result and take it — N lanes that
open the file at the same moment make one hash (the order's "N lanes = one hash", test (b)). A joiner
re-reads the file's modification time after the wait and hashes itself if the file changed while it
waited. What remains unsound and is said here: a rewrite that lands during a joined hash AND inside
the same clock tick as the registered identity is still invisible — the window is ONE HASH'S DURATION
under concurrency, not the margin; the filesystem offers no finer change marker (the same class of
limits as the margin itself). The leader's ERROR frees the joined lanes at once: the registration is
removed before the wake and each joiner hashes on its own. The first cut's bare `?` kept the
registration with an empty slot — a LEAK: every erroring identity left an entry in the map forever —
and its waiters were never woken (they led themselves, so the condvar loop of the first cut was dead
code; the trap stood for any future leader path that filled the slot late — the reviewer's W-2 on
`e100edee`). The observable is the folder's in-flight count (t4833 asserts it zero after the error).
The panic of the hash itself is not guarded: there is nothing there to panic
with, and a guard would duplicate the release path (said, per the reviewer's word). No threads of the
store's own are spawned — the map is a plain
`Mutex<HashMap<(String, FileIdentity), Arc<(Mutex<Option<ContentId>>, Condvar)>>>` on `Folder`
(`src/libs/kt-media/src/cache_folder.rs`), so t4117's subject (named threads and actors) is not
touched.

## Decision 4 — the old path stands

Files older than the margin: a known identity is `Reused` with no hash (t3829 — a renamed project
folder hashes nothing; t4829), an unknown identity is hashed and noted (t16). The freshness clause
only narrows the trusted side.

The scenes of `tests/cache_folder.rs` are scenes about OLD files — renames, adoptions and copies of
an existing cache that must hit with nothing hashed (the order's item 3 names t3829 and neighbours
under "for old files") — so their shared fixture `media_file` sets the written file's mtime an hour
back by hand, beyond the margin. A cache of media written seconds ago re-hashes it on the next open
within the margin: that is the rule's cost on purpose, and the runner's red of found-defects 1361 is
its proof.

## Said, not hidden (the order's item 4)

- A future mtime (clock skew, a writer ahead) → the file is hashed on EVERY opening while it stays in
  the future — a cost, not an error; the design names it.
- A writer that sets mtime by hand into the past makes its file look old: the identity is trusted —
  the writer's choice, not covered. The test kit's own fix of 1361 relies on it (t1460's hand-set
  mtimes at `UNIX_EPOCH + i` seconds are "old" and stay on the trusted path), and the change leaves
  that test as it stands.
  The reviewer's word of 01:33 names t1460 itself the natural case of this OLD side: the youth
  predicate is against NOW, and the 1970-side mtimes never collide with it — every write there makes
  its own identity by its own hand. Its neighbour case stands as t4832: an old file with a known
  identity is `Reused` with no hash.

## What's new

No line: a person sees no new behavior — the change removes a silent cache fault (the artifacts of a
rewritten file stop being stale); there is nothing to choose and no new surface. The orchestrator's
estimate confirmed.

## The guards this change stands before

- t4117 (named threads and actors): the single-flight spawns no thread of its own — a map plus a
  condvar on the existing lane threads; nothing to name.
- t3686, t4658 (the dist guards): no new files, no new crates.
- t933 (no Cyrillic outside declared data): the new tests and comments are Latin only.
- t1671 (waits by `test_deadline()`): the new tests' joins and waits go through it.

## Open Questions

None — the margin is confirmed by arithmetic, the item-2 deviation is decided here and named for the
orchestrator's report.
