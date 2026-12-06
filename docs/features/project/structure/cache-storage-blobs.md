---
id: F-PRJ-007
title: Cache storage on disk — one file per entry or blobs reclaimed whole
status: candidate
priority: C
cost: M
category: project/structure
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: partial
crates: [kt-media, kt-engine, kt-cli]
invariants: [4, 5, 11]
ui_rules: []
round: null
point: null
tests: []
depends_on: []
checked: 2026-12-05
---

# F-PRJ-007 — Cache storage on disk — one file per entry or blobs reclaimed whole

## Essence

An editor keeps thumbnails, waveforms, rendered previews and mixes on disk so that a reopened project does not compute them again.
How those bytes are laid out decides several things:
- how many files the folder holds;
- what a crash costs;
- how the file system copes with constant churn: copy-on-write, snapshots, antivirus, sync clients.

The owner (kkt-26.12.05 з3) asks for an fs-in-fs: a few blobs of N MB worked inside, rotated at the limit, never re-created.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| Vegas Pro | 2026 | peak files `.sfk`; no persistent preview render | one `.sfk` beside each medium |
| Premiere | 26 | Media Cache Files, Media Cache database | conformed audio as one `.cfa` and peaks as one `.pek` per medium, plus a shared database for Premiere, AME and AE |
| Resolve | 21 | CacheClip | a hidden folder on the first media-storage volume, with subfolders of `.dvcc` render files |
| Final Cut Pro | 12 | Render Files, analysis, thumbnails | inside the library bundle or a chosen cache location, one file per segment [the folder names are unverified] |
| After Effects | 26 | Disk Cache | a folder of cached frames, shared with the media cache database |

**Outside the core.** The question is how a cache lays out bytes, and browsers and flash caches answered it at scale.

| Program | Version | What it is called | How it works |
|---|---|---|---|
| Chromium | 145 | blockfile, Simple Cache | **blockfile** packs entries into block files with an index (fs-in-fs) and is still used on Windows. **Simple Cache** keeps one file per entry plus an index flushed periodically |
| Firefox | current | cache2 | one file per entry under `cache2/entries` plus an index |
| CacheLib (Meta) | OSDI'20 | Large Object Cache | appends into 16 MB regions on flash and evicts whole regions FIFO |

## The trick behind it

- **What decides is crash recovery, not file count.** Chromium's blockfile journaled only its eviction lists, and after a system
  crash it threw the whole cache away. Simple Cache starts "with a stale cache, rather than have to drop its entire cache"
  (chromium.org, very-simple-backend). An fs-in-fs is worth building only with a self-describing entry and an index that may be
  stale.
- **Rotation must be by region, not by entry.**
  - CacheLib evicts whole regions in order, and device write amplification fell from 1.5× to 1.05×.
  - Its small-object engine rewrites 4 KB slots in place, at about 6.5× application write amplification.
  - On btrfs an in-place overwrite under copy-on-write allocates a new extent every time, unless the file was created no-cow, which
    is only possible while it is empty.
- **No editor preallocates blobs.** They all keep a file per medium or segment, plus a database. The owner's request goes past
  them, toward the flash caches.

## Pros

- Few files, short paths, and no unlink churn. Antivirus scans a blob on close instead of every entry. A btrfs subvolume keeps the
  cache out of the home's snapshots.
- A whole-blob reclaim writes sequentially, which suits SSDs and HDDs alike.

## Cons

- A storage engine of our own, whose every crash and race must read as a miss. Chromium's blockfile is the warning.
- Value is kept per blob, not per entry. A valuable entry leaves with its blob's cheap neighbours unless it is copied forward.
- On this machine's ext4 a cache file is one extent and costs 0.02 ms to write without fsync, so the gain is not visible here. It
  has to be measured on the owner's disk.

## What users say

> "Imported audio files are each conformed to a new .cfa file, and MPEG files are indexed to a new .mpgindex file."
> — Adobe, Media cache database help, read 2026-12-05, https://helpx.adobe.com/media-encoder/desktop/encoding-and-exporting/media-cache-database.html

The owner's own words are in `docs/ktprompts/kkt-26.12.05.txt` з3.

## How it fits Kinotrain

CAPABILITY: openspec/specs/media-index/

### What already exists

- **The folder and its tenants.** The project's cache folder `src/libs/kt-media/src/cache_folder.rs` holds Frames, Mix, Copy,
  Reel and Media, one file per entry, as tmp then rename with no fsync, under one order by value. Invariant 4 rests on it: the bars
  read the cache.
- **The media index.** `src/libs/kt-media/src/index.rs` stores one file per kind per medium.

### What is missing

- A region store.
- An index published at rest with a bounded tail.
- btrfs handling (subvolume, nocow, reflink).
- A bench that measures both layouts on the folder's disk.

### What hinders

- Frame segments are written by the FFmpeg muxer to a path, and read by its demuxer from a path. Putting them in a blob needs
  FFmpeg I/O on a span of the blob. That is stage 2, gated by the bench.

## Estimate

| What | Answer |
|---|---|
| Scope | M — 2 stages |
| Where the main work is | kt-media (`blobs.rs`), kt-engine (`mix_disk.rs`), kt-cli (`cache-bench`) |
| Project format | does not touch |
| Tests that will have to be written | store round trip, crash at every step, a reader racing a reclaim, two processes, migration, btrfs, the bench |
| Depends on | the folder's place (H8) and restore (H11) |
| Breaks compatibility | the cache folder is migrated (media imported, mix and frames rebuilt) |

## Verdict

Take it as the change `cache-blob-store`:
- **Stage 1**: the region store for the media index, reels and mix blocks, with the index and btrfs handling.
- **Stage 2**: frame segments in blobs, only when the bench on the owner's machine shows a gain.

## Sources

- https://www.chromium.org/developers/design-documents/network-stack/disk-cache/very-simple-backend/ (access date 2026-12-05)
- https://www.chromium.org/developers/design-documents/network-stack/disk-cache/ (access date 2026-12-05)
- https://www.usenix.org/system/files/osdi20-berg.pdf (access date 2026-12-05)
- https://sqlite.org/fasterthanfs.html (access date 2026-12-05)
- https://btrfs.readthedocs.io/en/latest/ch-file-attributes.html (access date 2026-12-05)
- https://btrfs.readthedocs.io/en/latest/Reflink.html (access date 2026-12-05)
- https://helpx.adobe.com/media-encoder/desktop/encoding-and-exporting/media-cache-database.html (access date 2026-12-05)
- https://docs.kdenlive.org/en/tips_and_tricks/useful_info/manage_cached_data.html (access date 2026-12-05)
