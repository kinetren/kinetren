# Media-identity-fresh — the delta of `media-index`

## MODIFIED Requirements

### Requirement: The media index is kept by content, one file per entry

The media index SHALL be kept under `media/` of the cache folder, in a folder per content id (the xxh3-128
of the whole file). A path map (path, size, modification time → content id) SHALL spare the hash on every
open; a path inside the project folder SHALL be written relative to it.

The identity rule SHALL stand:
- if the size and modification time match, the entry is trusted;
- otherwise the file is hashed: an equal content id is reused, and another is another entry.

The rule carries a freshness margin of 2.1 seconds — wide enough to cover the time granularity of common
filesystems (FAT/exFAT store 2 seconds, ext3 1 second) and the width of the system clock's tick
(1–15.6 ms), so a just-written file's computed age stays inside the margin on every common filesystem:

- a file whose modification time is younger than the freshness margin SHALL NOT be answered from the path
  map: it is hashed, and the answer is the id of the bytes as they are now;
- a file whose modification time lies in the future SHALL be hashed on every opening;
- while a hash of one (path, identity) runs in this process, the lanes that join it SHALL take the
  running hash's result instead of hashing again, and a lane that joined SHALL re-read the file's
  modification time afterwards and hash again if the file has changed;
- for a file older than the freshness margin the rule stands unchanged: a known identity is reused with
  no hash.

Each entry SHALL be one file:
- with a header that names its kind, the kind's version, the length and a checksum;
- written to a temporary name and renamed.

A header that does not verify, or another version of the kind, SHALL be a miss, and the file SHALL be
removed. The rest SHALL be untouched. Further rules:
- the packet index SHALL be kept, so a second opening does not scan;
- analysis numbers SHALL be stored as integers ×100;
- a sync offset SHALL be keyed by both content ids, so a replaced file on either side misses;
- the reel previews SHALL be kept under `reels/` by (reel, revision, file fingerprint).

A cache error SHALL fall back silently to the ordinary opening. The UI thread SHALL NOT touch the index.
Every one of several threads of one process opening the folder at the same moment SHALL succeed, and no
read or write of an entry SHALL wait for a lock of the folder: its one lock is for the cycle's drops and the
map's compaction, and it is only tried.

Why: the sidecar's rules (defect j; a schema bump wiped every media's index; f64 drifted in the last
digit; a uniform delete missed the second side of a pair) hold over files. A kind's version replaces the
whole-file schema bump, and the content id survives a renamed project folder, which the path-keyed rows
did not (project-cache-folder D1, D2). The freshness margin closes what the clock's tick hid: a file
rewritten to the same size inside one tick kept its identity and served the old content's artifacts
(found-defects 1361, 1362; the owner's word «b.2» of 2026-12-24 — the limit is not accepted).

#### Scenario: Invalidation by content
- **WHEN** the content of a file has changed; the mtime is touched without a change of content; an entry file is corrupt
- **THEN** only the entries of this media are recomputed (the neighbours are intact); the hash matched — reuse; the corrupt entry is removed and recomputed without a panic
- **TEST** t16 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A locked or half-written entry is a miss, not a broken index
- **WHEN** an entry is being written by another process (its temporary file present, the final name absent); then a garbage file stands under an entry's name
- **THEN** the first is a miss that leaves the writer's file alone and is reused once renamed; the garbage file is removed with no other entry touched (the SIGBUS of the former SQLite file, the vendor's half-written sidecar)
- **TEST** t872 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A dozen threads open one folder at once
- **WHEN** twelve threads released by one barrier open the same new folder and each write an entry, twenty times; then the same twelve open it again
- **THEN** every opening succeeds and every entry is there
- **TEST** t1171 (`src/libs/kt-media/tests/index_db.rs`); its UI consequence — the second opening renders the reel zero times — t640 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A held lock of the folder stands in nobody's way
- **WHEN** another process holds the folder's lock and does not let go (its disk does not answer), and two threads each open the folder, note a new content, write a loudness and read it back
- **THEN** both finish with no error, the map is compacted by no one, and compacts at the next note once the lock is free (before: one connection's fsync under SQLite's locks made the others outwait their busy timeout)
- **TEST** t1460 (`src/libs/kt-media/tests/sidecar_stall.rs`)

#### Scenario: A file rewritten inside the freshness margin is hashed anew
- **WHEN** two writes of one length put the file's modification time by hand at one moment (now), and the file is ensured after each write
- **THEN** the second ensure answers a NEW content id — the file was hashed, and the path map's answer for the shared identity is not served for a fresh file
- **TEST** t4828 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: An old file with a known identity is reused with no hash
- **WHEN** a file's modification time lies older than the freshness margin and the path map knows its identity, and the file is ensured a second time
- **THEN** the same content id is answered and no file is hashed: the hash count of the folder stands
- **TEST** t4829 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: N lanes opening one just-written file hash it once
- **WHEN** three lanes released by one barrier ensure the same just-written file
- **THEN** the folder counts one hash, every lane answers the same content id, and a lane whose file changed while it joined hashes again
- **TEST** t4830 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: The map holds a line per written content on a machine of any tick
- **WHEN** another process holds the folder's lock, and two threads rewrite their files a hundred times each without setting modification times by hand — the t1460 scene as its writer would leave it
- **THEN** both finish with no error and the map holds a line per written content (200) on a machine of any clock tick: a fresh file is hashed and never answered from the map
- **TEST** t4831 (`src/libs/kt-media/tests/sidecar_stall.rs`)

#### Scenario: The batch index survives opening
- **WHEN** the file is opened a second time with the same cache folder; the file has changed
- **THEN** the second opening does not scan, the index is byte-for-byte equal to a fresh one and functionally equivalent (keyframe_before, sample-accurate audio); the changed file is rescanned, the unchanged is not
- **TEST** t34 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Analysis entries are exact, invalidation is two-sided
- **WHEN** loudness and sync offset are written and read; the file is replaced
- **THEN** the round trip is byte-exact (integers ×100); for the replaced file the loudness and ALL pairs involving it miss, a foreign pair still hits; the observer of the pyramid sees every burst
- **TEST** t401, t402, t401b (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: The reel preview is keyed by content (container: capability `compositions`)
- **WHEN** a reel without a file puts frames and peaks into the cache folder
- **THEN** the key is (reel, revision, file fingerprint); any divergence → None, one version per reel of a project; removing a media's entries does not touch the reels; two projects of the same reel keep their versions
- **TEST** t639 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A renamed project folder still hits
- **WHEN** a project folder holding its media is renamed and the project is opened again
- **THEN** every media entry hits through its relative path line, and no file is hashed
- **TEST** t3829 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: An untitled project caches its media
- **PATH** File → New → drag two clips into the bin: their waveforms and filmstrips draw → close the bin and open it again: they draw at once, with no Loading
- **WHEN** clips are added to an untitled project
- **THEN** peaks and thumbnails are read back from the user folder's cache after the bin is reopened, with no decode
- **TEST** t3830 (`src/apps/kt-app/src/layout_tests.rs`)
