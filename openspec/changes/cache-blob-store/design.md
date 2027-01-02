# Design: cache-blob-store

## Context

The project's cache folder stores one file per entry. It was set by project-cache-folder D1 (2026-11-24), which replaced the SQLite
sidecar, and media-index design 600–624 says why it uses files: SQLite's fsyncs stalled the index lane (t1460). The owner (z3, H10)
asks for an fs-in-fs: blobs of N MB, worked in, new blobs as needed, rotation inside the blobs at the limit, no blob file re-created,
mind btrfs.

## Measurements

**Where.** This machine, ext4 on `/dev/sdb1`, the disk the other sessions build on, so it is noisy. The scripts are kept in the
orchestrator's shared notes (`cache-bench/bench.py`, `bench2.py`). The second of two repetitions is quoted; the first was disturbed by another
session's writes, and a blob write then took 23 ms per slot.

| Operation | Files (one per entry, tmp + rename) | Blob slots (preallocated 64 MiB, `pwrite`) |
|---|---|---|
| write 24 KiB, no fsync | 0.02 ms/file | — |
| write 24 KiB, fdatasync each / every 16 | 1.50 ms/file (4.28 in rep 1) | 0.10 ms/slot |
| write 512 KiB, fdatasync each / every 16 | 2.73 ms/file | 1.25 ms/slot |
| read 24 KiB, warm | 4–6 µs/file (open + read) | 3 µs/slot |
| delete | 7–26 µs/file | — (reuse) |
| extents | 1.00 per file (ext4 delalloc) | 1–2 per 64 MiB blob |

**What the measurements say:**
- **Fragmentation.** Small cache files do not fragment on ext4 (one extent each).
- **Write cost without fsync.** It is negligible either way, and the folder's policy is no fsync (durability spec, "no fsync for
  stamps").
- **With fsync.** Per-file fsync costs 15–40× more than a blob slot. That matters only if the folder ever syncs.

**What was not measured, and why it is the owner's case:**
- **btrfs.** None here.
  - Every create, rename and unlink copies metadata.
  - Files of 2 KiB or less are stored inline in metadata.
  - A snapshot of the subvolume holding `~/Documents` (Timeshift, snapper) pins every byte of cache churned since.
- **NTFS.** Defender scans each new file on close. MAX_PATH is 260 characters, and our deepest relative path is 71 characters
  (`pairs/<32hex>-<32hex>`) under `<project folder>/kinetren-cache/`.
- **An HDD after weeks of churn.** Free space cut into holes.
- **Sync clients.** Dropbox is marked as not syncing; others count files.

So the store must be built so that the bench (D11) settles it on his disk, not on ours.

**Counts by tenant** (from code constants, 10 minutes played once):

| Tenant | Unit | Files today |
|---|---|---|
| Mix | 64-burst block, 512 KiB + manifest | about 880 (the pending bound keeps the last 2.9 min: about 256) |
| Frames | segment of up to 250 heavy moments, `.mkv` + `.idx` | 2 per segment; worst case 120 |
| Media | one file per kind per medium | about 9 per medium |
| Reels | strip + peaks per version, plus a ref per project reel | about 3 per reel version |

## The survey (F-PRJ-007)

- **Chromium** packed entries into block files ("blockfile"): fixed-size blocks, an index, and a journal of the eviction lists only.
  - After a system crash it threw the whole cache away.
  - Its Simple Cache, one file per entry plus an index flushed periodically, starts "with a stale cache, rather than have to drop
    its entire cache".
  - The lesson is the recovery, not the file count.
- **Firefox cache2** keeps a file per entry and lives with block slack: about 100,000 files per GB.
- **CacheLib** (Meta's flash cache, OSDI'20) has two engines.
  - The large-object cache appends into 16 MB regions and evicts whole regions FIFO. Device write amplification fell from 1.5× to
    1.05×.
  - The small-object cache does random 4 KB in-place writes, at about 6.5× application write amplification.
  - The lesson: **append and reclaim whole regions; never rotate single entries in place.**
- **SQLite** reads blobs under about 100 KB faster than files (35 % on Linux, up to 5× on Windows). Its writes are 5–15× slower than
  its reads, and we left SQLite on purpose (t1460).
- **btrfs:**
  - nodatacow (`chattr +C`) can only be set on an empty file, or on a directory whose new files inherit it. It disables checksums and
    compression.
  - A snapshot forces copy-on-write once more, even on nocow files.
  - Preallocation does not survive the first write under copy-on-write.
  - Reflink works within one file system, across mounts since 5.18.
  - Databases and VM images are the textbook case of extent explosion under random overwrites.
- **Editors** keep a file per medium or segment plus a database:
  - Resolve: `CacheClip/<id>/…dvcc`;
  - Premiere: `.cfa`/`.pek` plus the media cache database;
  - FCP: render files in the library;
  - Avid: precompute MXF plus `msmMMOB.mdb`;
  - Kdenlive: `~/.cache/kdenlive`.

  None preallocates blobs. So the owner's request goes past the editors, toward what flash caches learned.

## Decisions

### D1. Region store: append into blobs, reclaim whole blobs

- **The files.** Under the folder, `blobs/<family>-<NN>.ktb`. Each is a file of a fixed size: 64 MiB by default, and 256 MiB for
  frame segments (stage 2).
- **Writing.** An entry is written once, at the blob's write cursor.
- **Reclaiming.** At the folder's room limit (project-cache-folder D3, unchanged), a whole blob is reclaimed:
  1. its live entries are dropped (`ring`) or copied forward (`keep`, D2);
  2. its generation number goes up;
  3. its index entries go;
  4. it is written again from offset 0.
- **The blob file itself** is never deleted or re-created while the cap holds. When the cap is lowered, trailing blobs are removed
  whole.
- **Why not in-place slots.** That is the owner's "rotation inside the blobs" at blob granularity. Rotating single entries in place
  is CacheLib's small-object form (6.5× write amplification), and on btrfs without nocow every overwrite allocates a new extent.

### D2. Two families by what an entry costs to make again

- **`ring`**: mix blocks, and frame segments in stage 2.
  - They are rebuilt from the cut.
  - Reclaim picks the blob with the least value per byte (sum of its live entries' `value()`), oldest first among ties. That is the
    one order by value (project-cache-folder D3, the owner's B2) at blob granularity.
  - A blob's entries were written together, from one stretch of play (disk-cache-during-play writes while playing), so their
    values are close and the coarser granularity
    loses little.
- **`keep`**: the media index (peaks, packets, thumbs, posters, loudness, series, camera), sync pairs, reel strips, peaks and refs.
  - When a `keep` blob is reclaimed, its live entries are copied forward into the open blob first (compaction).
  - They are small, about 9 entries per medium, and costly to recompute (a decode of the whole medium).
  - The family is reclaimed only after `ring` holds nothing droppable. That is the order today: Frames/Mix/Copy, then Reel, then
    Media.
- **Copies** (proxy `.mov`, `media/<id>/copy-*.mov`) stay files, for three reasons:
  - FFmpeg opens them by path as media sources;
  - they are hundreds of MB each;
  - btrfs/XFS can reflink them when a project is moved or copied (D9).
- **Control files stay files:** `CACHEDIR.TAG`, `README.txt`, `.gitignore`, `usage.tsv`, `lock`, and the index (D4).

### D3. Entry format

- **Header (64 bytes).** It extends today's `KTC1`:
  - magic `KTE1`;
  - tenant and kind;
  - the 32-byte key (content id plus kind, or the segment, block or reel key);
  - the salt;
  - the blob's generation;
  - the payload length;
  - xxh3-64 of the payload.
- **Alignment.** Entries start at 4 KiB in `ring` and at 512 B in `keep`. Slack is at most 4 KiB on entries of 24 KiB and more, and
  tiny `keep` entries (loudness, pairs) pack.
- **Validity.** A header whose generation is not the blob's current one, or whose checksum fails, is not an entry. A torn write,
  or a stale entry beyond the cursor after a crash, therefore reads as a miss.

### D4. The index, published at rest; a bounded tail after a crash

- **The file.** `blobs/<family>.idx` holds key → (blob, offset, length, generation) and, per blob, its generation, its cursor and its
  value sums.
- **When it is written.** By tmp then rename, at the moments `usage.tsv` is written today: at most every 30 s, after a drop, and at
  close. There is no fsync, as the folder's policy is today.
- **At open** it is read whole. There is no scan of the folder: media-index design 600–624 forbids "a scan at open or at rest".
- **Entries written after the last publish** are found by reading headers forward from each blob's indexed cursor until one fails.
  That tail is bounded by what was written in the 30 s before a crash, not by the folder's size.
- **Missing or corrupt index.** Each blob is read header by header from 0. This is the one full walk, and it happens only when the
  index is gone. Chromium's blockfile threw everything away in that case.

### D5. Writing

- **Who writes.** One writer per family per process holds the open blob, by an exclusive non-blocking `flock` on the blob file. It
  appends with `pwrite` at the cursor, with no fsync.
- **A write that does not fit** the blob seals it, and the next blob is opened (a free one, a new one under the cap, or a reclaimed
  one).
- **Entries larger than a blob** are not stored. In stage 2 a segment's length is bounded by the blob, which shortens long segments
  at large preview sizes, as `SEGMENT_FRAMES` already shrinks for small folders.
- **The owners' write paths** keep their lanes: the index lane, `mix-disk`, the render-cache thread. Only the target changes from
  "a new file" to "an entry".

### D6. Reading, and a reader racing a reclaim

- **Reads** are a `pread` at the indexed offset, with no lock. The header is checked (key, generation, checksum) and a mismatch is
  a miss. That covers another process reclaiming the blob between the index lookup and the read.
- **Frame segments (stage 2)** are read by FFmpeg through an I/O context on (fd, offset, length), instead of a path. The demuxer
  never sees a file. The reader thread's four open readers stay.

### D7. Several processes on one folder

- Projects in one folder in two processes share the folder today. Each process writes into blobs it holds by `flock`, and blob
  choice skips locked ones.
- At publish, a process merges the other processes' newer index entries, by generation, as `usage.tsv` is merged today.
- Drops stay under the folder's `lock` file.
- An entry another process wrote becomes visible here at that process's next publish, at most 30 s later. Today it was visible at
  once. That is accepted: the case is rare, and a miss only computes again.

### D8. Migration

- **On the first open of a folder with no `blobs/`:**
  1. `media/<id>/` and `reels/` files are imported into `keep` on the index lane, in the background;
  2. each imported file is removed;
  3. the copies stay where they are.
- `mix/` and `results/` are removed, because they are rebuilt from the cut.
- The old sidecar's importer (ktindex, see "ktindex" below) writes into the store directly.

### D9. btrfs, ext4, XFS, NTFS

- **btrfs.** Detected by `statfs` (`BTRFS_SUPER_MAGIC`). When `blobs/` is created:
  - it is created as a **subvolume** (`BTRFS_IOC_SUBVOL_CREATE`) where the kernel allows it to this user. Snapshots are not
    recursive, so Timeshift/snapper snapshots of the home no longer pin cache churn. If refused, a plain directory;
  - `FS_NOCOW_FL` is set on it while it is empty, so the blobs created in it overwrite in place: rotation does not allocate new
    extents, and preallocation holds. The checksums and compression it gives up are covered: the entry header carries xxh3, and the
    payloads are JPEG, H.264 or f32 PCM, which compress poorly;
  - copies and blobs move between cache folders (Save As into another folder, a project moved) with `copy_file_range`, which
    reflinks within one btrfs or XFS and copies otherwise.
- **ext4, XFS.** The blobs are preallocated with `fallocate` (one extent measured).
- **NTFS.**
  - Preallocated by `SetEndOfFile`.
  - Defender scans a blob on close, not every entry.
  - The deepest path under the folder becomes `blobs/keep-07.ktb`.
  - The bench (D11) measures the scan's cost on his machine.
- **Unknown or network file systems.** Behave as ext4. Dropbox folders stay marked as not syncing.

### D10. What stays as today

- The folder's place (H8, mosh-sharp's).
- The cap, the reserve, the one order by value, PROTECT, and "never a frame this process used in the last minute".
- The no-fsync policy, the salts and keys, and what each tenant stores. The restart restore (H11, mosh-sharp's) reads through the
  same keys.

### D11. Measured first: `kt-cli cache-bench` and the owner check

- **What it does.** `kt-cli cache-bench <dir> [--minutes N]` builds a synthetic tenant mix of N played minutes in `<dir>`:
  - the mix blocks;
  - nine media entries per medium for ten media;
  - reels;
  - optionally frame segments of the preview size.

  It runs it in both layouts: writes, a warm read pass, a cold read pass where the OS allows dropping the file's pages
  (`posix_fadvise DONTNEED`), and a churn of three cap-fills.
- **What it prints:**
  - per-operation p50/p99;
  - files created and deleted;
  - extents (FIEMAP on Linux);
  - the file system type and mount options;
  - whether nocow and the subvolume took.
- **Stage 1** (`keep` and the mix blocks) is built in any case. The owner asked for it, and on btrfs/NTFS it removes the operations
  that cost.
- **Stage 2** (frame segments through FFmpeg I/O on a blob span) is built when the bench on his machine shows the segment files
  costing, or when he says so. The owner-check row in `docs/owner-checks.md` asks him to run the bench on the disk his projects
  live on and send its output.

## ktindex (H12)

The owner asks: "if there are thumbs inside the cachedir, then as I see it - we no longer need ktindex?"

- **The answer: it is no longer used.** Since project-cache-folder (2026-11-24), everything `<project>.ktindex.db` held lives in
  the cache folder's `media/` and `reels/`: peaks, packet index, thumbs, posters, loudness, series, sync pairs, reel previews.
- **What is left** is a one-time importer. At a project's open it reads an old `.ktindex.db` into the folder, then deletes it
  (`kt-media/src/old_sidecar.rs`, `kt-app/src/util.rs:185`). Nothing else reads or writes SQLite.
- **What remains to decide.** When the importer, and with it `rusqlite`, goes (project-cache-folder D10). The cost: a project last
  opened by a build older than 2026-11-24 rebuilds its thumbs and peaks once instead of importing them. That is a question for the
  owner; this change only moves the importer's target into the store (D8).
- The doc comments that still say "sidecar" (`kt-app/src/thumbs.rs:5, 43, 57, 407`, `kt-media/src/ffmpeg.rs:286`) are corrected
  with this change.

## Rejected

- **SQLite as the blob store.** Its small-blob reads win, but its writes are 5–15× slower than its reads, and t1460 removed it for
  its fsync stalls on the index lane.
- **Rotating single entries in place.** CacheLib measured 6.5× write amplification for that form, and on btrfs without nocow every
  overwrite fragments.
- **`mmap` of the blobs.** A reclaim or truncation by another process, or a full disk, becomes a SIGBUS in a reader.
- **One giant blob.** The unit of reclaim would be the whole cache.
- **Keeping one file per entry and adding fsync.** Measured at 1.5–4.3 ms per file, against 0.10 ms per blob slot.
- **Leaving the file layout as it is because ext4 here shows no fragmentation.** The owner's machine and file system are not ours;
  the bench decides stage 2, not stage 1.

## Risks

- **A storage engine has to be correct.** D3/D4's generation and checksum make every crash and race a miss, never a wrong entry.
  The tests kill the writer between every step.
- **Value is coarser per blob.** A blob mixing one valuable segment with cheap blocks loses the segment with them. The families
  and the write locality limit this, and stage 1 has no segments.
- **A subvolume** cannot be removed by `rm -rf` on older kernels without `user_subvol_rm_allowed`. "Delete the cache" in
  Preferences removes it with `BTRFS_IOC_SNAP_DESTROY` when allowed, and otherwise empties it and says so.

## Tests (reserved t4512–t4519)

- **t4512.** Store round trip: entries of every tenant written, read, reclaimed (`ring` drops, `keep` copies forward). The blob
  files keep their inode across reclaims.
- **t4513.** Crash: the writer is killed after the header, after the payload, before the index publish, and in the middle of a
  reclaim. Each reopens with a stale index and a bounded tail, every entry reads right or as a miss, and none reads another's bytes.
- **t4514.** A reader racing a reclaim by another process reads a miss, never wrong bytes.
- **t4515.** Two processes on one folder: both write, each sees the other's entries after its publish, and drops stay single.
- **t4516.** Migration: an old folder's `media/` and `reels/` come into `keep`, `mix/` and `results/` go, copies stay, and the bars
  and thumbs read the same.
- **t4517.** btrfs where the test machine has it (a loop image when the runner allows; otherwise skipped with its reason): the
  subvolume, nocow on `blobs/`, extents after three cap-fills under 2 per MiB, reflink of a copy.
- **t4518.** `kt-cli cache-bench` prints both layouts and its file-system line on tmpfs and ext4.
- **t4519.** The index publish happens only at the moments `usage.tsv` is written. An idle folder writes nothing (rest-costs-nothing).
