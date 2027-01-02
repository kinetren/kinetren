# Proposal: cache-blob-store

> DESIGN (spec-engine, 2026-12-05, orch `bca9f4ce`). The owner's z3 (kkt-26.12.05 H10; H12 answered in design §"ktindex"). Survey:
> F-PRJ-007. Tests reserved: t4512–t4519. The default folder location (H8) and the restart restore (H11) are mosh-sharp's; this
> change follows them.

## Why

The owner (kkt-26.12.05 z3, H10):

> "What bothers me is how the cachedir is arranged.. what long paths there are in reels.. how many small files there are... that is a straight road to
> excessive fragmentation.. why not do fs-in-fs? you allocate a blob of, say, N MB - you work inside it, the room runs out - you create a
> new one - and so on - we reach the room limit - we begin rotation inside the blobs.. and even the blob files themselves need not be recreated
> - you work inside them and that is it.. and btrfs must be kept in mind, it seems to speed things up somehow and can reuse chunks
> automatically. one must approach cachedir with care."

What the folder is today (project-cache-folder D1, durable-history-and-mix D11, render-cache-codec D1):
- **One file per entry**, written as tmp then rename, with no fsync.
- **Files per tenant:**
  - Frames: two files per H.264 segment.
  - Mix: two files per 1.37 s block, about 880 files for 10 minutes played.
  - Media: about nine files per medium.
  - Reels: two files per version.
- **Path lengths:** up to 71 characters inside the folder, for example `pairs/<32hex>-<32hex>`, and 62 for
  `reels/<16hex>-<16hex>-<16hex>`.
- **Eviction** deletes whole files.

Measured on this machine (ext4, a disk the other sessions share, design §Measurements):
- On ext4 a cache file is one extent, and a write without fsync costs about 0.02 ms. So today the file count costs little HERE.
- The costs the owner fears are real elsewhere:
  - btrfs: metadata copy-on-write on every create, rename and unlink, and snapshots of `/home` that keep gigabytes of cache;
  - NTFS: antivirus scans every new file, and MAX_PATH is 260 characters;
  - folders that sync to the network;
  - an HDD's free space cut into holes by churn;
  - file counts that grow with play time (thousands per played hour).

## What Changes

- **A region store inside the cache folder.**
  - Entries live in a few preallocated blob files (`blobs/<family>-<NN>.ktb`, 64 MiB by default).
  - Each entry is written once, at the blob's write cursor, with a self-describing header.
  - At the limit a whole blob is reclaimed and written again from its start: rotation inside the blobs, and no blob file is
    deleted or re-created.
  - This is the form flash caches use (CacheLib's region eviction), not in-place rotation of single entries.
- **Two families**, split by what an entry costs to make again:
  - `ring`: the mix blocks, and later the frame segments. They are rebuilt from the cut, and the oldest blob of least value goes
    first.
  - `keep`: the media index and the reel previews. Small and costly to recompute, so live entries are copied forward when their
    blob is reclaimed.
- **Copies (proxy `.mov`) stay files.** FFmpeg opens them by path as media, they are hundreds of megabytes, and a reflink can copy
  them.
- **An index published at rest**, as tmp then rename like `usage.tsv`. After a crash the program starts from a stale index plus a
  bounded tail read, never "rebuild everything". Chromium lost its whole blockfile cache on system crashes; this design does not.
- **btrfs:**
  - `blobs/` becomes its own subvolume where the kernel allows it, so snapshots of the home do not hold the cache;
  - it is marked no-copy-on-write while empty, so rotation overwrites in place;
  - copies move between folders by reflink (`copy_file_range`).
- **ext4/XFS/NTFS:** the blobs are preallocated.
- **Measured first.** `kt-cli cache-bench <dir>` runs both layouts on the folder's own disk and file system, and prints per-operation
  costs, file counts and extents. The frame segments move into blobs only when that bench, on the owner's machine, shows a gain
  (stage 2).

## Capabilities

- `media-index`: the folder's storage form, its index, rotation, families, btrfs handling, the bench.

## Impact

- kt-media: `cache_folder.rs` gains the region store (`blobs.rs`); `MediaStore` and `ReelStore` write entries instead of files.
  `mix_disk.rs` writes blocks as entries. In stage 2, `render_cache.rs` segments are written and read through FFmpeg I/O on a blob
  span.
- kt-cli: `cache-bench`.
- Migration: the old `media/` and `reels/` files are imported into `keep` on the index lane, then removed. `mix/` and `results/` are
  dropped, because they are rebuilt from the cut.
- Invariants:
  - 4: the bars still read what is kept;
  - 5: the store is per process, with no decoder shared;
  - 11: the cache stays invisible to determinism;
  - the cache rules (keyed by what decides the result, bounded) hold;
  - the program at rest writes nothing once the writers have drained (disk-cache-during-play writes while playing).
