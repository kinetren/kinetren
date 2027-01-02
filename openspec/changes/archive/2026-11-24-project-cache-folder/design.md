# Design: project-cache-folder

## Context

- **The sidecar** (`src/libs/kt-media/src/index.rs`, `MediaIndexDb`):
  - one SQLite file in WAL mode, `<project>.with_extension("ktindex.db")`;
  - tables: `media` (path, size, mtime ns, xxh3-128 of the whole file, probe), `packet_index`,
    `audio_peaks`, `thumbnails`, `thumb_meta`, `thumb_pixels`, `poster`, `loudness`, `sync_offset`,
    and the reel tier's `reel_strip`, `reel_frame` and `reel_peaks`;
  - versions: `SCHEMA_VERSION = 2` (a bump wipes the file), `THUMB_PIXELS_VERSION = 1`,
    `STRIP_ROW_VERSION = 3` (`src/apps/kt-app/src/reel_preview.rs`);
  - rows are keyed by the path string as passed; it has no bound;
  - each lane opens its own connection: index (peaks, loudness), thumbs, the media lane (packet
    index through `FfmpegSource::open_indexed`) and reel-preview;
  - an untitled project has no sidecar (`index_db_path()` is `None`, `src/apps/kt-app/src/app.rs`).
- **The prerender** (`src/libs/kt-engine/src/render_cache.rs`):
  - the folder is `<data>/render-cache/v<FORMAT=2>-<xxh3(build)>/<xxh3(device)>/`, holding segments
    with `.idx` manifests;
  - the cap is 2 GiB (`KT_RENDER_CACHE_MB`), least recently used out;
  - other builds' folders are removed at open;
  - the `render-cache` thread writes it and the `render-cache-read` thread reads it;
  - a file leaf in its key is the project-stored path string, with the size and modification time.
- **Planned tenants:**
  - `durable-history-and-mix`: the kept mix runs (the Datamosh history is not stored, the owner's D6, kkt-26.11.22 line 9: "Only the final frames");
  - `cached-final-render`: the list of earlier renders;
  - `disk-copies`, being revised by spec-features into the **persistent cache** ("Постоянный кэш",
    kkt-26.11.20b B1): the results of heavy effects and copies of heavy sources, on disk.
- **Not caches:**
  - the recovery file and autosave (durability);
  - posters and the recent list (the user store);
  - the log, the trace, crash reports, locks;
  - `shader-cache/` (compiled pipelines and pass times). These are per machine and device, not per
    project.

## D1. The folder and its layout

`<project folder>/kinetren-cache/`, one per project folder (the owner's Q1 a, kkt-26.11.20b B2):

```
kinetren-cache/
  CACHEDIR.TAG                    the Cache Directory Tagging signature: backup tools skip the folder
  README.txt                      "Kinetren keeps recomputable data here. Delete it any time."
  lock                            flock for the cycle's drops and map compaction (never for an entry)
  media/paths.tsv                 path · size · mtime ns · content id   (append-only, compacted)
  media/<content id>/             peaks · packets · thumbs · thumb-pixels · poster · facts · loudness
  pairs/<id a>-<id b>             sync offsets, the pair ordered
  reels/<content hash>/           strip · frames · peaks          (STRIP_ROW_VERSION in the header)
  media/<content id>/copy-<q>.mkv a heavy source's copy at quality step q (persistent cache, D1b)
  results/v<FORMAT>/<device class>/   THE PERSISTENT CACHE OF RESULTS ("Постоянный кэш", D1b):
    frames/                       FINAL composites of moments, segments + manifests (the disk prerender)
  mix/v<FORMAT>/                  kept mix runs, raw f32          (durable-history-and-mix)
  renders.tsv                     earlier renders, verified       (cached-final-render)
  usage.tsv                       per tenant: bytes, last used    (for the cycle)
```

- **`content id`** is the xxh3-128 of the whole file in hex, the identity the sidecar already computes.
  A file copied under another name shares the entry. Two projects in the folder share it.
- **`paths.tsv`:**
  - a path inside the project folder is stored relative to it, so a moved folder hits and is not
    hashed again; any other path is stored absolute;
  - lines are appended, one write each, and a torn last line is ignored when read;
  - compaction happens under `lock` when the file is more than twice its live lines.
- **Each entry file** has a 32-byte header:
  - magic `KTC1`, the kind (4 bytes), the kind's version (u32) and the payload length (u64);
  - the xxh3-64 of the payload, and reserved space.
  - It is written to `.<name>.<pid>.tmp`, then renamed. A header that does not verify is a miss: the
    file is removed and the entry recomputed. A kind's version replaces the old `SCHEMA_VERSION` wipe:
    only that kind's entries miss.
- **Writers** are the lanes that write today, so invariant 5 is untouched:
  - the index lane writes peaks, loudness and pairs;
  - the thumbs lane writes thumbnails and posters;
  - the media lane writes packets;
  - the reel-preview lane writes reels;
  - the render-cache thread writes `results/…/frames/`;
  - the persistent cache's copy job writes the source copies (a background job, change `persistent-cache`);
  - the mix writer of `durable-history-and-mix` writes `mix/`.
  - The UI thread touches nothing. Two processes may write the same entry; the content is the same
    (keyed by content), and the last rename wins.

## D1b. The persistent cache is one store (the owner's B1; agreed with spec-features)

The owner: "I don't like why you think only about playback and decode - WHAT ABOUT THE EFFECTS??? OUR POINT IS FOR THE
MOST PART CACHING SO THAT HEAVY EFFECTS ARE NOT COMPUTED!" (kkt-26.11.20b line 2). So the program's
kept results live in ONE store, the persistent cache, designed by spec-features in change `persistent-cache`
(formerly `disk-copies`; branch `claude/spec-features-224d3d`, commit 1e31056c, design D1–D4, D8). This
change hosts it. Its kinds lie side by side in the cache folder:
- `results/v<FORMAT>/<device class>/frames/`: the FINAL composites of moments (the disk prerender of
  `render-cache-disk`), the only picture the store keeps;
- `media/<content id>/copy-<quality>.mkv`: heavy sources' copies.

**The keys.**
- Frames are keyed by `kt_engine::moment_key`, the one key of a moment in memory and on disk (change
  `durable-moment-key`, 2026-11-24, built before section 3: it replaces `durable_hash`, `Leaves` and `FileIds`, takes
  each source's identity from the cache and never asks the disk). A frame's key covers its whole plan.
- **No stage results** (the owner's D1, kkt-26.11.22 line 4: "make the cache exactly the final preview, not at
  some concrete stage of the fx chain"). The 2026-11-22 layout had a `layers/` kind (a layer's picture after
  a heavy node, a track stage's or a reel's output) keyed by the sub-plan; it is withdrawn. An edit anywhere
  in a moment's plan makes that moment a miss, and the preview recomputes it; `docs/cache-audit.md` lists what
  the program keeps per stage in memory today and what a final-frame store makes redundant.
- This is the layout `cached-final-render` names (the video-plan delta "The durable key's layout is a
  shared contract").

**What makes an entry stale, without the build** (agreed with spec-features). The owner updates often,
and a build salt would empty the store on every update, against B1.
- **The folder:** `results/v<FORMAT>/<device class>/`. The store's format and the device class (adapter and
  driver) are folders, so another device's entries are never even read. This is the orchestrator's final
  decision of 2026-11-22 (layout B), and `persistent-cache` cites this text instead of restating it. The
  reasons:
  - video is byte-equal only on one device (invariant 11), so a cache written on another device class
    must never be served as this one's;
  - a format bump must leave the old entries as plainly stale folders;
  - in the path, both are visible to eviction and to the cyclic rule (B2).
- **The entry key adds:**
  - the decoder's major (`avcodec_version()`);
  - the versions of the kernels that ran: each plugin's version and its WGSL text's hash;
  - `COMPOSITE_PATH_VERSION`, a constant of kt-engine/kt-gpu that the composite code OUTSIDE the kernels
    bumps (the fusion, `plan_chain`, the core passes, the conversions). A guard test fails when those files
    change and the constant does not, so it is narrower than the build and cannot be forgotten.
- A key that no longer matches is a miss, and the entry is removed when met. There is no sweep at open.

**The manifest forms:**
- frames: video segments of the machine's hardware encoder with a text manifest per
  segment (codec, encoder, size, rate, salt, one key per frame);
- copies: MKV with a manifest of the original's identity and timestamps.

**Eviction by value per byte** (agreed with spec-features). The Datamosh history is not a tenant (the owner's D6, kkt-26.11.22 line 9: "Only the final frames"):
a moment whose final frame is held needs none, any other recomputes it from the cut.
- Within `results/` and `mix/` there is one order: value per byte, the measured cost saved per read × the
  reads in this project ÷ the bytes, lowest first, with least recently used as the tie-break.
- The source copies go by the same value rule.
- When the folder cannot take more (D3, the owner's cyclic rule), that order is applied. Frames this
  process used in the last minute are never dropped.

**Who decides what:**
- this change: the folder, the places, the entry header, the salt's form, the folder's room, the cycle
  and the notice;
- `persistent-cache`: which sources are heavy enough to copy, the value measure, the frames' quality rule (a
  frame is written at the preview's quality and read only at its own, its D2), the copy job and the switch "as
  in the preview";
- `durable-history-and-mix`: the mix runs.

## D1c. What the tree has today (checked at orch `873934f7`)

- The sidecar type is `MediaIndexDb` (`kt-media/src/index.rs`, 956 lines). About 35 call sites change, not
  counting tests:
  - 5 openers in kt-app: the index lane (`util.rs:135`, `:148`), the thumbs lane (`thumbs.rs:329`, `:488`),
    the media lane through `util::open_source_indexed` (`util.rs:24–38`), the analysis lane (`app.rs:5761`),
    fx-thumbs (`fx_thumbs.rs:773`) and the reel-preview lane (`reel_preview.rs:523`);
  - 5 in kt-cli (`main.rs` `media_facts`, `pause_scan`, `preview_run`, `open_sources`, `run`);
  - `FfmpegSource::open_indexed` (`kt-media/src/ffmpeg.rs:82–100`) and `factory::open_indexed`.
- `index_db_path()` (`app.rs:3270`) has five inline duplicates that bypass it: `app.rs:1315`, `:5263`,
  `:6318`, `:7019` and `thumbs.rs:329`. All become `cache_folder()`.
- The render cache's root is set at `app.rs:913–924` (`journal::data_dir().join("render-cache")`). Its device
  folder hashes "name|backend" (`render_cache.rs:886–889`), with no driver. The device class of D1b adds the
  driver.
- "Used by this process" is today a per-process mark (`Index.session`, `render_cache.rs:146`). The cycle's
  "used in the last minute" is a new per-entry stamp: a long session must not protect everything it ever
  read.
- Preferences (`prefs_window.rs` `draw_prefs_window`) is one window of sections, not pages. The new section
  "Persistent cache" goes beside the FFmpeg section and is added to the section list of
  `welcome_prefs_tests.rs:290`.
- `Notice` (`app.rs:77`) has no action. The cycle's notice needs one (a button opening that section), so a
  field `action: Option<NoticeAction>` is added.
- `kt-cli trace cache` already exists (`trace_query.rs:107`, `cache()` `:130`); it is extended, not added.
- Tests that will see the folder and must be read before the change:
  - `user_store.rs` t985 (`:1252–1284`) asserts that only `edit.kt` and `edit.ktindex.db*` exist in the
    project folder;
  - `reach_tests.rs` t819 mentions fixtures;
  - `kt-cli/src/showcase.rs:40` filters `.ktindex.db`;
  - `kt-cli/tests/dist_guard.rs:86` names `index.rs`.
- The sidecar's other tests (t15 ×2, t70, t795b, t1171, t1741, t1742, t2894 in `index_db.rs`; t1460
  `sidecar_stall.rs`; t1831, t2519, t476, t504, t640, t411, t1740 in kt-app) are rewritten over files where
  they assert SQLite specifics, and kept as they are where they assert behaviour.

## D2. Reading and invalidation (the sidecar's rules, kept)

- A media file is opened as follows:
  1. look up `paths.tsv` by the path (relative form first);
  2. if the size and modification time are equal, use its content id;
  3. otherwise hash the file:
     - an equal content id is reused, and a new map line is appended;
     - a different one points at another directory, while the old entry stays for another path that
       still has it.
- Invalidation needs no `DELETE`: a changed file has another id. Pairs name both ids, so a replaced file
  on EITHER side misses (t402's rule holds by construction).
- Analysis numbers stay integers ×100 (t401). The packet index is read back byte for byte (t34).

## D3. Cyclic writing and the registry (the owner's B2)

- **The registry:** `<data>/cache-folders.tsv` lists every cache folder the program made or opened: path,
  project paths seen in it, last use, and its size at the last count. The Preferences section "Persistent cache" reads it.
- **A folder's room** = min(its cap, the disk's free space − a reserve).
  - The cap is per folder: "Persistent cache" in Preferences, default 20 GB.
  - The reserve is max(2 GB, 2 % of the disk), so a cache never fills the disk the person's work is on.
  - `KT_RENDER_CACHE_MB` caps the picture results alone, for tests and the live check.
- **The cycle.** A writer asks the folder for room before it writes an entry. When the entry does not fit,
  the folder drops entries until it does:
  - first `results/`, `mix/` and the source copies in one order, the lowest value per byte first (D1b, the
    measured cost saved per read × reads in this project ÷ bytes; least recently used breaks a tie);
  - then `reels/`, then `media/`, least recently used first, by `usage.tsv` (never the file system's access
    time, often off);
  - never a frame this process used in the last minute, so the cycle cannot eat the loop being played;
  - if nothing droppable remains, the write is skipped and counted. A cache never fails a gesture.

  The drop runs on the writer's own thread, under `lock`, and never on the UI thread.
- **A write that fails for lack of space** (`ENOSPC`, `EDQUOT`) is the same event: the folder recounts
  its room from the disk, drops, and retries once.
- **The notice** ("an alert in the notifications"): the first drop of a session in a folder posts one notice:
  - "The cache of «<folder>» is full (<size>): the oldest results are being replaced.";
  - a button opens Preferences → "Persistent cache" (`Notice` gains an action field: it has none today);
  - the same folder posts again only after a restart, or after the cap or the free space changed by more
    than 10 %.

  The trace records every drop with its tenant, its bytes and why (the cap, the disk, a quota).
- **At rest** nothing scans or trims: the cycle runs only when something writes, so the program at rest
  costs nothing.
- Nothing is swept at open: an entry whose salt no longer matches (D1b) is a miss and is removed when met.

## D4. A folder that cannot be written, a synced folder, the untitled project

- **The write test:** a test file is written and renamed in the project's folder at open. If that fails,
  or the mount is read-only, there is nothing to cycle. The cache goes to
  `<data>/project-caches/<xxh3(project folder path)>/`, under the same room rule (D3). The notice says
  "The project's folder takes no files: its cache is in your user folder", and the project's facts name
  the place.
- **A folder inside a known sync root** is marked as not synced where the tool reads a mark:
  - Dropbox reads the extended attribute `com.dropbox.ignored`;
  - where no mark exists (OneDrive), the facts say "inside a synced folder: the cache is uploaded".
- **An untitled project** caches under `<data>/project-caches/untitled-<session>/`. On the first save the
  folder is renamed into the new place on the same file system, merged entry by entry when the target
  exists. On another file system the media and reel tenants are copied in the background, and the rest
  is dropped. A session's untitled folder left by a crash is removed at the next start.

## D5. Migration

- **An old sidecar** (`<stem>.ktindex.db`, with `-wal` and `-shm`) found at open is imported by the
  index lane in the background:
  1. read each table;
  2. write the entries (the content ids are in its `media` table);
  3. delete the three files.
  - An unreadable or locked sidecar is left for the next open; after three failed imports it is deleted
    (it is a cache).
  - Until the import ends, a miss in the new folder is computed as usual. Nothing waits for the import.
- **The old `<data>/render-cache/`** is deleted at the first start of this change's build. It lies outside
  any project, and its folders are salted by the whole build. From then on no store is swept: a stale salt
  is dropped lazily on a miss (D1b).
- **The plans of `durable-history-and-mix` and `cached-final-render`** take their roots from the cache
  folder; neither is built yet.

## D6. A moved, renamed or copied project

| What the person did | What happens |
|---|---|
| moved or renamed the whole project folder | the cache moves with it; relative map lines hit; nothing is recomputed |
| moved only the `.kt` into another folder | that folder's cache starts empty and fills by content; the old folder shows in Preferences as "no project here" |
| Save As into another folder | the media and reel tenants are copied there in the background (small, costly to recompute); render and mix are not |
| copied the folder to another machine | the media and reel tenants hit; render and mix are another device class or salt, so they miss and are removed at open |
| deleted `kinetren-cache/` | everything is recomputed when needed; nothing is lost |

## D7. Class walk: every file the program writes, and where it belongs after this change

| Writer | Today | After | Why |
|---|---|---|---|
| media index (peaks, packets, thumbs, posters, loudness, sync) | `<stem>.ktindex.db` | `kinetren-cache/media/`, `pairs/` | the owner's decision |
| reel previews | `<stem>.ktindex.db` | `kinetren-cache/reels/` | same |
| prerender segments | `<data>/render-cache/` | `kinetren-cache/results/…/frames/` | "with the same preview cache" |
| heavy effects' results (persistent cache, B1) | none | the final frames in `kinetren-cache/results/…/frames/`; no per-stage kind | B1 "SO THAT HEAVY EFFECTS ARE NOT COMPUTED", narrowed by D1 to the final preview |
| heard mix (planned) | `<data>` | `kinetren-cache/mix/` | the same rule for a new kept result |
| Datamosh history | the process's memory | unchanged: not stored (the owner's D6, kkt-26.11.22 line 9: Only the final frames) | a moment held final needs none |
| earlier renders list (planned) | `<data>` | `kinetren-cache/renders.tsv` | per project |
| heavy sources' copies (persistent cache, B1; formerly `proxies`) | `<proxy folder>` | `kinetren-cache/media/<content id>/copy-*.mkv` | one place, keyed by the original's content |
| compiled pipelines, pass times | `<data>/shader-cache/` | unchanged | per machine and device, shared by every project |
| recovery, autosave | beside the project / `<data>` | unchanged | durability, not a cache |
| posters, recent list, templates | `<data>` user store | unchanged | between projects |
| trace, logs, crash reports, locks | `<data>` | unchanged | per run |
| downloaded FFmpeg, models, fonts | `<local>` | unchanged (`download-library`) | per installation |
| reel previews of an untitled project | memory only | `<data>/project-caches/untitled-*` | they now survive until the first save |
| the frames cache, present memo, kept mix in memory | memory | unchanged | per process |

## D8. Telemetry

- Every tenant reports to the trace:
  - its bytes at open and after each drop;
  - its hits and misses;
  - each drop with the tenant and the reason (the cap, the disk, a quota, a foreign build, a broken header).
- `kt-cli trace cache` prints them per tenant, beside the prerender's records, which keep their kinds.
- The project's facts name the folder, its place (project folder / user folder) and why.

## D9. Stages and tests

1. The folder, its registry, the entry header and the atomic write; the fallback (t3824–t3828).
2. The media and reel tenants; the sidecar's scenarios rewritten over files (t16, t34, t401, t401b, t639,
   t872 keep their numbers); the import of an old sidecar (t3829–t3832).
3. The prerender's root and cap from the folder; deletion of `<data>/render-cache` (t3833, t3834).
4. Cyclic writing, the order of the tenants and the notice (t3835–t3837).
5. The untitled project's move on save, Save As, a moved folder (t3838–t3840).
6. The trace and `kt-cli cache` (t3841); Preferences → "Persistent cache" (t3842); the live scenario
   (planned live scenario `cache_folder`) and the idle check: the program at rest after cyclic writing
   costs nothing (t3843).

## D10. What the implementation settled (2026-11-24)

- **`rusqlite` stays in kt-media, for the import alone** (`old_sidecar.rs`). D5's import reads the former
  SQLite file, so the dependency cannot leave while the import stands; nothing else of the program uses it.
  The task's line "`rusqlite` out" waits for the import's removal.
- **`COMPOSITE_PATH_VERSION` is computed, not moved by hand** (`kt-engine/build.rs` over
  `composite-path.txt`, comments and blank lines left out). A constant two branches both move from 5 to 6
  names two codes by one number after the merge; a hash cannot. t3808 holds the list.
- **A plugin's version is the hash of its crate's source** (`kt-plugins-builtin/build.rs`), for the same
  reason; the WGSL text is hashed beside it. The granularity is the family crate.
- **The salt lies beside the key** (`DiskKey`): the key names what the picture is of, the salt what makes
  it. So a stale entry can be MET (the key is there, the salt is another) and removed, with no sweep.
- **The durable hash takes the rows as the curves gave them**, so a change of the curves' arithmetic makes
  another picture another key.
- **Reel previews:** an entry is named by its whole key, and each project of the folder names its own
  version of each reel under `reels/refs/`. A reel's id is per project: keyed by the id alone, one project's
  prune took the other's previews.
- **A thumbnail strip is appended**, a record a thumb with its own check, not rewritten: a filmstrip of 2000
  thumbs rewrote its file 2000 times.
- **One read is counted ahead in the value** (`reads + 1`): a result just written would be worth nothing until
  its first lap, and the next write would take it.
- **The last-minute stamp protects every tenant**, not the frames alone.
- **A locked sidecar is left without counting a try**: deleting it under its holder is what t872's SIGBUS was
  made of. Garbage goes at once, another error after three tries.
- **The disk takes a segment's bytes before its commit**, so the prerender asks for room ahead of each frame.
- **Where a folder lies and why is said in its row of Preferences**, not in Diagnostics: that window stands at
  its height limit, and one more line made it grow by itself (t918).
- **The folder carries a `.gitignore` of `*`**: a `.kt` project is made for git, the old sidecar was three
  names a person had to ignore by hand.
- **A project file inside the user's data folder** (an unnamed recovery) caches as an untitled one.

## Risks

- **Many small files on a slow or network disk:** a thumbnail strip is one file per media, not per
  frame, and peaks are one file per media. The count grows with the media, not with the frames.
- **A person deletes the folder while the program runs:** writers recreate it; readers miss.
- **Antivirus scanning on Windows:** new files in a project folder are scanned. Entries are written once,
  and the trace's write timings show the cost.
