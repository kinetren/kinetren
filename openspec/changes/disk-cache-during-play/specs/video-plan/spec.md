## RENAMED Requirements

- FROM: `### Requirement: Slow moments are prerendered at rest as hardware-encoded video and played from it`
- TO: `### Requirement: Slow moments are kept on disk as video while playing and at rest, and played from it`

## MODIFIED Requirements

### Requirement: Slow moments are kept on disk as video while playing and at rest, and played from it
The preview SHALL keep complete composites of slow moments on disk under a DURABLE key: the plan key's
inputs (every field the executor's plan key hashes) with each frame's per-process content serial replaced
by what determines the frame across processes — the identity of its source (a file's name, size and modification
time as it was opened, a generator's values; capability `media-index`, change `durable-moment-key`), a stream stage's
own key, which mixes the identities of the sources it reads; a moment with a source whose identity does not outlive the process is neither written nor read — salted by the
store's format and the device class (the folder `results/v<FORMAT>/<device class>/`), and keyed further by
the decoder's major, the version of the decode's own conversion, the versions of the kernels that ran (each plugin's version — the hash of its
crate's source, made at build time — and its WGSL text's hash) and `COMPOSITE_PATH_VERSION` (the hash of the
composite code outside the kernels, the files of `kt-engine/composite-path.txt` without comments), not by the
whole build. A procedural source SHALL bring the generators' versions, a stream stage the stream kernels'. So the same plan gives the same key in
another process and in a release that did not change those kernels, while an edit, a replaced file, a
changed kernel or another device class gives another. The key SHALL NOT depend on the
codec, the encoder or the container: it names the picture, and a later reader (the cached final render,
F-EXP-003) can match it. The pictures SHALL be stored as video segments — runs of consecutive moments, every
frame a keyframe — written in-process by the machine's hardware video encoder (the export's encoder cascade
with its real open check; H.264 at a high quality) and, where none opens, by a processor encoder of the
system FFmpeg (H.264 all-intra at its fastest step where it has one, else its built-in MPEG-4 Part 2 at its finest quantiser, which every libavcodec has), and read back by our libav decoder; each segment's
manifest SHALL name the codec, the encoder, the frame size and rate and the durable key of every frame. The
host MAY force an encoder by name (`KT_RENDER_CACHE_ENCODER`: tests); the encoder that writes is named in the
manifest, the Diagnostics window and the trace. The store SHALL be the `frames/` kind of the persistent cache in the project's cache folder (`results/`; capability `media-index`, "The project's
caches live in a folder beside it"), written in that folder's cycle (capability `media-index`: the least recently used dropped first when the
folder cannot take more; `KT_RENDER_CACHE_MB` caps it alone for tests), a segment at a time, the lowest value per byte first; an entry
whose salt no longer matches SHALL be a miss and be removed when met, with no sweep when the store opens. A restored picture is the composite within the codec's tolerance.

Before composing a moment the display's executor does not hold — the render-ahead producer before it asks
whether the moment is decoded, the compose thread before it composes — the preview SHALL look the moment up
on disk and, found, hand it to the display's executor and show or note it, asking no decode and running no
stage or chain. The coverage bars SHALL draw the moments the store holds for the current state.

Every complete composite the display keeps — composed for the display while playing or by the render-ahead
producer — SHALL be offered to ONE disk writer, which SHALL write every one of them (what the bars draw bright survives
a restart; the store's cap bounds what is kept, not a moment's cost). The prerender's own composites at rest are written
by the prerender into its segment (drawn into the hardware encoder's surfaces where one opens, export-into-surface D8).
The writer SHALL run while playing, while
paused and while editing: a region loop SHALL be on disk after its first laps, before the person stops. It SHALL run
on a thread of its own at a lowered priority (a leaf, capability `transport`'s thread priorities), its read-back and
conversion at the device arbiter's class `background`, fed by offers (the composite's key and executor, no copy) from
the thread that composes; it SHALL hold at most two segments' worth of offers, the offering thread waits for room and
offers nothing meanwhile, and a composite gone before it is read SHALL be skipped, never waited for (the next lap keeps
and offers it again); the
display, the render thread and the device callback SHALL never wait on it. With nothing left to write it SHALL end
its work and wake for nothing.

The player SHALL also prerender by itself at rest the moments it never composed: when it is not playing, no
export runs, and no input came for 1.5 s, it SHALL compose the moments whose measured device time is at least
half a frame period and the unmeasured neighbours of such moments (inside the loop region first, then nearest
the playhead), its device work at class `background`, its decodes at the lowest priority of the player's own
workers, and offer them to the writer. Any input, Play, an export or the player's close SHALL stop this
composing before its next step and abandon the moment; it SHALL NOT stop the writer. With no store set, nothing is read or written and the preview is as before.
No export SHALL read or write the store.
Why: kkt-26.12.06 I2 — the owner: "encode the preview always. and what does rest have to do with it? … we are caching even NOT AT
REST! that is the whole point!!! otherwise it will never build the cache in a region loop at all until the user stops";
it overrides U4's "not a processor codec" where the machine has no hardware encoder (disk-cache-during-play D1, D2).
kkt-26.11.17 S5 — the owner chose a prerender of slow regions "On its own in the background" (review R3), his one
exception to "the program at rest costs nothing"; a heavy loop was composed again on every restart and
whenever the display's memo lost it. kkt-26.11.18b U4 — the storage: not raw, not a processor codec ("I hardly
believe ffv1 is hardware accelerated"), a normal video codec on the hardware ("make the video compression
proper"); lossy accepted, the export never reads it. U5 — the key is reused later by the cached final
render. kkt-26.11.20b B1 — it is the frames kind of the persistent cache, salted by the kernels that ran
rather than the build (agreed with change `persistent-cache`), so a release keeps what it did not change.
kkt-26.11.20 A14 — the store moves beside the project ("with the same preview cache"),
so one heavy project no longer evicts another's loop (project-cache-folder D3).

#### Scenario: The store keeps segments within its cap
- **WHEN** segments of two frames are written to a store with a small cap, two of them read, an entry of another salt is asked, a segment's video is truncated, and a codec opens no encoder
- **THEN** each frame reads back as written, the manifest names the codec, the encoder, the size, the rate and the keys and is its own text, the least recently used segment goes first, the entry of another salt is a miss and is removed while nothing else is touched, the truncated segment is a miss and removed, the prerender evicts nothing this process used, and the codec with no encoder refuses the segment
- **TEST** t2980 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A segment is written by the hardware encoder or refused
<!-- the name is kept for the archive; since disk-cache-during-play:  A segment is written by the hardware encoder, else by the processor -->
- **WHEN** a segment is opened with the default codec on a machine with FFmpeg, then six frames are written and read back out of order; separately forced to libx264 and to the built-in MPEG-4
- **THEN** the default always opens an encoder (the hardware one where it opens, else the processor's H.264, else MPEG-4) and names it; every frame of each reads back alone within its codec's tolerance
- **TEST** t2986, t4528 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: Every kept moment is written, composing is the rest's
- **WHEN** a light moment the play kept and a heavy one it did not are asked of the candidates at rest and while playing
- **THEN** at rest both are candidates; while playing only the kept one is; nothing about a kept moment's cost keeps it off the disk
- **TEST** t4530, t3647 (`src/libs/kt-engine/src/render_cache.rs`), t4526 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: An encoder is flushed only after frames and never after a failure
- **WHEN** a muxer took no frame, took three, had a send refused (the seam's), or is dropped
- **THEN** the empty one finishes with no flush, the one with frames is flushed once, the failed one refuses every later frame and its finish without calling the encoder, the dropped one is not flushed (found-defects 1152: the owner's SIGSEGV in the `render-cache` thread's flush)
- **TEST** t3644 (`src/libs/kt-ffmpeg/tests/encoder_end.rs`)

#### Scenario: An abandoned segment is not flushed
- **WHEN** a segment writer with no frame, or with three, is dropped unfinished
- **THEN** its file is gone and its encoder was freed with no flush (found-defects 1152)
- **TEST** t3645 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: An empty segment is never finished
- **WHEN** the store commits a segment with no frame (the prerender's encoder probe among them), and a segment whose finish fails
- **THEN** the empty one commits to nothing with its writer never finished and no file left; the failed one leaves no file and no frame (found-defects 1152)
- **TEST** t3646 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: A segment reads back its own frames at every rate
- **WHEN** two hundred flat pictures, each far from its neighbours, are written as a segment at 24, 25, 30, 48, 50 and 60 frames a second, and the first, the hundredth and the last of them are read out of order
- **THEN** each read is the picture of that number, and the file names its own rate to any other reader
- **TEST** t3615 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A segment is read by the hardware decoder, the processor only without one
- **WHEN** a segment is read on this machine (no render node here), and in a child process on the fake VA driver of `fixtures/fake_va` (its encoder writes I_PCM macroblocks, its VLD entry point reads them back) a segment its encoder wrote is read out of order and twice
- **THEN** on this machine the reader names the processor and why (no VAAPI device) and reads every frame as the processor's decoder does; on the fake device every decoder of the file decodes on it (`vaapi <node>`, also the ones a later read adds), each frame is within the RGB → 4:2:0 → RGB round trip of the frame written (mean ≤ 3) and within swscale's rounding of NV12 against yuv420p of the processor's decode (mean ≤ 2), and the driver counts at least the pictures read; the disk tier's reader records which decoder reads (`render_cache` aux `READER`). Windows asks D3D11VA the same way (found-defects 775)
- **TEST** t3129 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: The durable key survives a process and follows what the picture is made of
- **WHEN** a moment's durable key is computed by two renderers over two frames caches (different serials), with its frames decoded and not; then after an edit of an effect parameter, a file's modification time, a generator's value, the quality, a kernel's version or WGSL text, the decoder's major, `COMPOSITE_PATH_VERSION` and the device class; and after a change of the program build that touches none of them
- **THEN** the first keys are equal; each named change gives another key, and the build change alone keeps it
- **TEST** t2981 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: A prerendered moment plays from disk after a restart
- **PATH** play a slow part with VHS Tape and stop → after a second and a half with the mouse still the bars over the part turn bright → close and open the project, play the part → it plays from the first lap
- **WHEN** a player measures a heavy moment, rests until the prerender wrote it, and a new player over the same store and project plays that moment
- **THEN** the second player's display shows the moment from disk on its first ask while playing, its workers received no decode request for it, and with a lossless test codec the restored composite equals the bytes the producer's engine composes for the plan
- **TEST** t2982 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: The prerender picks what was measured slow
- **WHEN** the cost map holds heavy moments (at least half a frame period), light ones and unmeasured ones next to the heavy, and a loop region
- **THEN** the candidates are the heavy moments not on disk and their unmeasured neighbours, the loop region's first, then nearest the playhead; a light moment and the moments past it are not candidates
- **TEST** t2983 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A heavy run is one segment from its start
- **WHEN** a run of six moments is measured heavy, the playhead stands in its middle, and the tier prerenders it
- **THEN** the candidates come in runs of consecutive moments (the loop region's first, then by distance to the head), each from its start, and the whole run lies in one segment that starts before its first moment; taken by distance to the head with the sides alternating, the part behind the head went into a segment per moment (found-defects 776)
- **TEST** t3601 (`src/libs/kt-engine/tests/render_cache.rs`), t2983

#### Scenario: A run known by one moment is one segment
- **WHEN** one moment in the middle of a heavy run is measured (its costs arrive one at a time, as when the playhead steps) and the tier prerenders
- **THEN** the candidates take the unmeasured moments up to `RUN_REACH` (8) on each side of a heavy moment, stopping at a moment the preview measured, one the prerender measured light, or a pictureless one, and passing over a stored one, and the whole run lies in one segment that starts before its first moment (found-defects 826)
- **TEST** t3600 (`src/libs/kt-engine/tests/render_cache.rs`), t2983

#### Scenario: The prerender's reach comes from what the person saw
- **WHEN** one moment the preview measured is heavy, and every moment the prerender composes is measured heavy too (a heavy project), pass after pass until none is left
- **THEN** the prerender composes that moment and at most `RUN_REACH` on each side, then rests: its own heavy measurements are costs for the bars, never seeds of its reach; a neighbour it measured light still ends the reach, so after an edit no light neighbour is composed again. Recorded as seeds, they walked the whole timeline: after an edit on the heavy showcase the rest composed 440 moments for five minutes (found-defects 1019)
- **TEST** t3662 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: The prerender yields to the person
<!-- the name is kept for the archive; since disk-cache-during-play:  The prerender yields to the person, the writer does not wait for rest -->
- **WHEN** heavy moments are measured and the player stands paused while input keeps coming; then the input stops; then Play is pressed while it composes; then an export vote is up; separately the player plays a loop over heavy moments from just before them with input coming the whole time, on a machine busy enough that the writer reads some kept composites only after the display dropped them
- **THEN** nothing is composed by the prerender while input came within 1.5 s; after the quiet it composes; Play abandons the moment it composes; nothing is composed under the export vote; the moments the play kept ahead of its playhead are on disk while it still plays, read back from where they are kept with no prerender job (one dropped before it was read is kept and written on a later lap), and the trace counts them as written while playing; whenever the tier says it is writing it names the encoder
- **TEST** t4526 (`src/libs/kt-engine/tests/render_cache.rs`)
- **TEST** t2984 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: The bars draw what the disk holds for this state
- **WHEN** the store holds a prerendered loop and a new player opens the project with the loop region set; then an effect of the event is edited
- **THEN** after the scan at rest the bars draw the loop as playing without work, with no device work and no decode; after the edit they do not
- **TEST** t2985 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: A late read does not dim the moment
- **PATH** play a prepared range on a disk that stands → on the pause change the opacity of an event elsewhere → the bars over the range are bright again → the disk answers → they stay bright
- **WHEN** the disk answers a displayed frame after an edit elsewhere, the new state's moments looked up in between
- **THEN** the moments stay bright: the answer is kept under its key and writes nothing over the newer state
- **TEST** t3614 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: The editor prerenders a slow loop by itself and plays it from disk after a restart
<!-- the name is kept for the archive; since disk-cache-during-play:  The editor keeps a slow loop on disk while it plays and plays it from disk after a restart -->
- **PATH** open the heavy project with a one-second loop → Play: the loop plays slowly → the toolbar's gauge: the Diagnostics frames row ends with "· writing (libx264)" while it plays → Esc; after a few laps the bars over it turn the disk's band while it still plays → close the program while it plays → open the project again, Play → the loop plays from the disk from its first lap
- **WHEN** the editor plays a loop under Slowed, VHS Tape and Camera ISP on a software rasterizer for a few laps and is closed while playing, then started again on the same project (the virtual screen has no hardware encoder: the processor's encoder writes)
- **THEN** Diagnostics say the cache is being written and name the encoder while it plays; segments appear in the render cache while it plays; the first run's trace records the moments written while playing and the processor encoder; the restart's trace counts moments restored from disk in its first lap; after the last write the program rests
- **TEST** t2988 (`src/scripts/live/render_cache.py`)

#### Scenario: A moment is read from disk once at a time
- **WHEN** the displayed frame and the render-ahead producer ask the same moment of the disk at once, as on the first lap after a restart
- **THEN** one of them reads it and the other waits for that read and takes what it kept; another moment is read alongside; a later ask reads it again
- **TEST** t3653 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: A composite the display let go is no longer kept
- **WHEN** the writer reads back a kept moment whose composite the display no longer holds (an edit moved it out)
- **THEN** it is reported gone with the key it was kept under, the prerender takes it out of the kept set, and it is offered again only once the display keeps it again; it is never handed back as lost, which offered it at once and spun the writer at ~930 reads a second (found-defects 1175)
- **TEST** t3667 (`src/libs/kt-engine/src/render_cache.rs`), t3674 (`src/libs/kt-engine/src/player.rs`: the let-go under the kept key and under a key stored later); the live `edit_drag`

#### Scenario: One moment under two keys is read from disk once
- **WHEN** after a restart a moment the store holds is restored under its present key, then the same moment is asked under another present key of the same size (the opening's frame planned before its sources decoded, then while playing), then at another size
- **THEN** the store is read once: the second key gets a copy of the picture in the display's memo; at another size no copy is given. One disk key is one picture, so the copy is never less right than the read it replaces (found-defects 1162)
- **TEST** t3663 (`src/libs/kt-engine/tests/render_cache_bytes.rs`), t3661 (`src/libs/kt-engine/src/render_cache.rs`)

#### Scenario: The writer never holds the device
- **WHEN** the lowered writer reads a kept composite back, and while the device still compiles pipelines
- **THEN** the read runs on a worker of normal priority at the device class `background` and its answer comes back to the writer; while the device warms the writer holds nothing and the offer waits at the queue's head
- **TEST** t3656, t3659 (`src/libs/kt-engine/src/render_cache.rs`: t3659 drives `run_writer` with a device warming for four looks)

#### Scenario: A paused prefetch passes again when a store dropped content
- **WHEN** the player stands paused and parked, then is notified with nothing moved, then the kept mix forgets what it held and the player is notified
- **THEN** the empty notify runs no pass; after the forget one pass runs (it asks the restore again) and the prefetch parks again. Every store that drops content at rest moves the prefetch's pass state: the kept mix's forget count and the decoded-frame cache's drops of a source; a capacity eviction does not
- **TEST** t3658 (`src/libs/kt-engine/tests/player_dynamic.rs`)

#### Scenario: The store lives in the project's folder
- **WHEN** two projects in two folders prerender a loop each, the second folder's cap smaller than its loop, and the first start of the build finds a former `<data>/render-cache`
- **THEN** each project's segments lie in its own `kinetren-cache/`, the second folder's oldest segments are replaced as its loop is written (a segment holds at most an eighth of the room; one that finds none is taken again in shorter ones) while the first folder is untouched and the bars draw no dropped moment, and the former folder is gone
- **TEST** t3833, t3834 (`src/libs/kt-engine/tests/render_cache.rs`)

#### Scenario: The composite path's version follows its code
- **WHEN** the guard hashes the composite code outside the kernels (the fusion, `plan_chain`, the core passes and shaders, the conversions, the titles and the core's generators) as `composite-path.txt` names it
- **THEN** the hash equals `COMPOSITE_PATH_VERSION`, every named file is there, every shader of the core crates is among them, and the executor, the planner and the conversions are
- **TEST** t3808 (`src/libs/kt-engine/tests/render_cache.rs`)
