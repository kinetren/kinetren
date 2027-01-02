## ADDED Requirements

### Requirement: The cache folder keeps its entries in blobs reclaimed whole
The project's cache folder SHALL keep its media index, reel previews and mix blocks as entries appended into a few
preallocated blob files (`blobs/<family>-<NN>.ktb`). Each entry SHALL be written once with a header naming its tenant,
kind, key, salt, the blob's generation, its length and a checksum of its payload. At the folder's room limit a whole blob
SHALL be reclaimed: the `ring` family (mix blocks; frame segments when stage 2 lands) drops the blob of least value per
byte, the `keep` family (media index, sync pairs, reel previews) copies its live entries forward first and is reclaimed only
when `ring` holds nothing droppable; the reclaimed blob's generation SHALL rise and it SHALL be written again from its start,
the file neither deleted nor re-created while the cap holds. Copies (proxy `.mov`) and the folder's control files SHALL stay
files. The cap, the reserve, the one order by value and the protection of what this process used in the last minute SHALL
hold as before.
Why: the owner, kkt-26.12.05 z3 (H10) — "fs-in-fs … we reach the room limit - we begin rotation inside the blobs.. and even
the blob files themselves need not be recreated"; CacheLib's region eviction (F-PRJ-007). cache-blob-store D1–D3.

#### Scenario: Write, reclaim and rotate
- **WHEN** entries of every tenant are written past a small cap three times over, a `keep` entry is read after its blob was reclaimed, and the blob files' inodes are compared before and after
- **THEN** every entry within the cap reads its bytes; the `ring` blob of least value went first; the `keep` entry was copied forward and reads; each blob file kept its inode, its generation rose with each reclaim
- **TEST** t4512 (`src/libs/kt-media/tests/blobs.rs`)

#### Scenario: A reader racing a reclaim reads a miss
- **WHEN** one process reads an entry while another reclaims its blob between the index lookup and the read
- **THEN** the read is a miss by the header's generation or checksum, never another entry's bytes
- **TEST** t4514 (`src/libs/kt-media/tests/blobs.rs`)

#### Scenario: Two processes on one folder
- **WHEN** two processes with projects in one folder write entries at once and publish
- **THEN** each wrote into blobs it held, each sees the other's entries after the other's publish, and a drop runs in one of them only
- **TEST** t4515 (`src/libs/kt-media/tests/blobs.rs`)

### Requirement: The store's index is published at rest and a crash costs a bounded tail
The store SHALL publish its index (key → blob, offset, length, generation; per blob its generation and cursor) by tmp and
rename at the moments the folder's stamps are written, with no fsync. At open it SHALL read the index whole and SHALL NOT
scan the folder; entries written after the last publish SHALL be found by reading headers forward from each blob's indexed
cursor until one fails. Only a missing or unreadable index SHALL cause a walk of the blobs from their starts. An idle folder
SHALL write nothing.
Why: Chromium's blockfile cache was thrown away after system crashes, its Simple Cache starts "with a stale cache, rather
than have to drop its entire cache" (F-PRJ-007); media-index design forbids a scan at open or at rest. cache-blob-store D4.

#### Scenario: The writer killed at every step
- **WHEN** the writer is killed after an entry's header, after its payload, before the index publish, and in the middle of a reclaim, and the folder is opened again each time
- **THEN** the open reads the index and a tail bounded by what was written since its publish; every entry reads its own bytes or a miss
- **TEST** t4513 (`src/libs/kt-media/tests/blobs.rs`)

#### Scenario: At rest the store writes nothing
- **WHEN** a project is open and idle for two minutes after a play
- **THEN** the index is published only at the stamps' moments and then not again; no blob is written
- **TEST** t4519 (`src/libs/kt-media/tests/blobs.rs`)

### Requirement: An old folder is brought into the store
On the first open of a folder with no `blobs/`, its `media/` and `reels/` files SHALL be imported into the `keep` family on
the index lane in the background and removed; `mix/` and `results/` SHALL be removed; copies SHALL stay.
Why: the media index costs a decode of each medium to rebuild; mixes and frames are rebuilt from the cut.
cache-blob-store D8.

#### Scenario: A folder of the file layout opens
- **WHEN** a project whose folder holds media entries, reels, mix blocks, frame segments and a copy opens with this build
- **THEN** its thumbs, peaks and reel strips read the same from the store; the mix and frame files are gone; the copy plays
- **TEST** t4516 (`src/libs/kt-media/tests/blobs.rs`)

### Requirement: The store uses the file system it is on
On btrfs the store's directory SHALL be created as a subvolume where the kernel allows it and SHALL be marked no-copy-on-write
while empty; copies and blobs SHALL move between cache folders by `copy_file_range`. Elsewhere the blobs SHALL be preallocated.
Why: the owner, "btrfs must be kept in mind"; btrfs fragments random overwrites under copy-on-write, a snapshot of the home pins
churn, nocow is settable only on an empty file or directory (F-PRJ-007). cache-blob-store D9.

#### Scenario: On btrfs
- **WHEN** a folder is created on btrfs (a loop image where the runner allows it; otherwise the test says why it is skipped) and filled past its cap three times
- **THEN** `blobs/` is a subvolume or, refused, a directory, and carries the no-copy-on-write flag; the blobs hold under 2 extents per MiB; a copy moved to another folder on the same file system shares its extents
- **TEST** t4517 (`src/libs/kt-media/tests/blobs.rs`)

### Requirement: The bench measures both layouts on the folder's own disk
`kt-cli cache-bench <dir>` SHALL build a synthetic tenant mix in both layouts in `<dir>` and print per-operation p50/p99 of
writes, warm and cold reads and three cap-fills, the files created and deleted, the extents, the file system and its mount
options, and whether no-copy-on-write and the subvolume took.
Why: on this machine's ext4 a cache file is one extent and costs 0.02 ms to write; the owner's file system decides whether
frame segments move into blobs (stage 2). cache-blob-store D11.

#### Scenario: The bench on tmpfs and ext4
- **WHEN** the bench runs for one played minute in a tmpfs folder and an ext4 folder
- **THEN** it prints both layouts' lines and the file system line, removes what it wrote, and exits 0
- **TEST** t4518 (`src/apps/kt-cli/tests/cli.rs`)
