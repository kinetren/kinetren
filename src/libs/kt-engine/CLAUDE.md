# kt-engine

> The crate's contracts and mandatory tests — `openspec/specs/{transport,audio-render,video-plan,transitions,compositions,export}/spec.md`; the reasons for the decisions — `design.md` next to it.

Render graph, decode scheduler, transport, prefetch, export. The core builds without FFmpeg/audio hardware (real sources come from kt-media through a trait).

## Invariants
- Exactly one MediaWorker thread owns the decoder; clients go only through a priority queue (Playback > NearPrefetch > FarPrefetch > Thumbnail) with generation cancellation; at equal priority, requests go ahead of the decoder's cursor (anti ping-pong seek, defect h). Behind the cursor the pick is the START of the run of queued keys (`video_run_start`), read forward in one span — the nearest key took one key per span, a seek per frame (decode-request-storm, t2040). A key queued or in the span being decoded (`in_flight`) is not queued again and not counted in `decode_requests` (t2041).
- Playback is not blocked on decoding: a miss by the deadline → silence / the last frame + an underrun flag (defect l).
- FxStateStore — only on the audio-render thread; a diff of chains by clip id on model edits (invariants No. 2–3, defects b, f). The final-mix store (`mix.rs`) is that thread's too.
- Transport: the playhead is advanced by the audio-render thread by exactly the frames consumed by the callback; wall-clock in render paths is forbidden (determinism, invariant No. 10).
- **A seek or reset at the current playhead folds the callback's count first** (found-defects 946, t4610, t4611): the render thread folds `consumed_frames` once per pass under `AudioShared::fold`, so the playhead stands behind what the device handed out until then; a "render again from where the play stands" goes through `seek_where_it_stands`, and a reset on the render thread calls `fold_consumed` before it reads the playhead. `seek(playhead())` stood the play back by those quanta.
- The composition code is ONE (rev. R.44): `VideoRenderer` builds a `FramePlan` (video_plan.rs) for the preview AND for export; there is ONE executor, the GPU (`dyn VideoGpuExec` from kt-gpu, injected through `Player::set_video_gpu`/`ExportBackends` — kt-engine does NOT depend on kt-gpu; tests compose through `kt_gpu::testkit`). No device: the preview has no picture (`VideoBackendStatus::Missing`), an export fails with `ExportError::NoDevice` (t1575). DeviceLost "poisons" the GPU until it is REPLACED (a new executor clears the poison and moves the epoch — the restart door, video-device-recovery D2; no clock, no retry on the same engine); the poison's reason is the error's `Display` in words a person can read — the device lost, a refused readback with its site, a broken rule — never `{:?}` (t5000); `Player::note_device_lost(role, message)` writes the poison under the video lock from kt-gpu's loss queue for a loss of the display's or the preview's device — at rest too (t5002/t5003) — and takes the slow and the ahead executors OFF a lost headless device (task 4.7: kt-app sets the rebuilt bases' new ones); `TooLarge` on a preview plan is no picture for that plan; in export a GPU error = an export error. Geometry series of a chain are merged into one pass (items 307–309); with R.45 the WHOLE chain plan (segmentation, tap ops of point-wise effects, K× barriers) is built by `kt_fx::plan::plan_chain` — a strength stop is a `PlanOp::Snapshot` and its slot a `PlanOp::Mix` in that one plan, and kt-gpu's executor runs the slices between them (`FxOp::Snapshot`/`Mix`); the plan of a slice coincides with the piece of the plan of the whole (t306), and the strength stops zero the K accumulators (mixing is always at 1×). **The plan key includes the resolved camera**: the camera is animated and selected by the active-camera rule PER FRAME — the static fx_hash does not see it, and without the camera in the key an edit/move of the camera gives stale output. Parameter automation (R.30): curves are resolved ONCE when the plan is built (layer_src, Cow chain) — the executor sees ready values, and the curves enter fx_chain_hash (t191). Export encodes and muxes in this process through libavcodec/libavformat, zero temp files (invariant No. 9, defect o).
- **Transition kernels (R.33, item 224; plugins since plugin-api-stage1, D12): `transitions.rs` — the dispatch AND the packing of parameters for the GPU.** The kind from the model is turned into a `TransMix` (mode + 8 numbers) EXACTLY once; the kind's WGSL `trans_<id>` in its `src/plugins/transitions-*` crate reads those numbers, the test — kt-gpu t224 (its pixels), t1019 (the numbers and panels). The crossfade does NOT go into the kernels: it remains the integer dissolve of the composite (GOLDEN_VIDEO). A solo fade at the edge is computed by the same kernel with an EMPTY second side (`Img::Clear` / the clear bit of the uniform) — a wipe "from nothing" works without a second frame.
- **The end of a transition is found by `kt_model::same_clip` + a check of the boundary** (R.35): the morpher layer cuts the target, the original's id stays on piece No. 0, and the joint goes to that piece on whose boundary it stands. The comparison `c.id == id` returned the wrong piece, and the transition SILENTLY disappeared (t237). This is the only edit of the engine for the sake of cutting: `t.joint(project)` is computed over the RAW clips and remains correct. `PieceEdges` collapses pieces to the original (`slice_origin`).
- **Stretching of VIDEO time (R.37 item 2)**: `Slowed+Reverb` on a video clip changes not the pixels but the CHOICE of the source frame — `clip_material_pos` goes by the integral of the speed (`kt_fx::warp_material_ticks`, a TICK input to the map: a 48 kHz grid misses the frame boundary). The point of editing is one, and from it `layers_at`, `wanted_frames`, the player's prefetch, the preview warm-up and export follow by themselves — this is the video analogue of the kt-fx invariant "a single source of truth for prefetch and render": if they diverge — an eternal cache miss and a black frame (t247d). With R.46 (item 318) the request also carries the DECODE QUALITY: `layers_at(t, quality)`/`wanted_frames(range, quality)` return `(media, pts, Quality)`, where Quality is a property of the CLIP (`clip_decode_quality` = Quality × step). The step (item 320) = min(`ss_taps(head_zoom)` of the clip, the native's margin over Quality rounded UP, `MAX_INTER_DIM / max(Quality)`); if the native is unknown — step 1. Natives come from the OPENED sources: `VideoRenderer::new` does not know them (step ≡ 1), the player and export call `new_with_natives`. A change of the composition of sources (`add_media`/`replace_media`) rebuilds the player's renderer — otherwise a file that came back would not change the step until a model edit (t316). The budget of the export chunk is counted by `max_decode_quality`: at Quality it is underestimated by S² times (item 15). The look-ahead window is counted by the bytes of the keys it asks for (video-prefetch-thrash, below).
  **With R.58 (item 459) "step" is TWO different numbers, and they must not be confused.** `clip_decode_scale` of a reel is the step of the SUB-PLAN: it is ONE for the reel (the maximum over instances, `nest_scales`), because the request and the keys of the inner leaves MUST be one (t450, t312/t317). `clip_chain_scale` is the INPUT OF THE CHAIN of this instance = `min(the reel's step, ss_taps(head_zoom of the instance))`: an empty chain, a single layer strength, a leading stop (the morpher layer) and barriers without a step resample do NOT consume it, and nobody would return the S×-frame to Quality for them. If they diverge — the sub-composite is FITTED before the chain: one decision (`NestSrc::fit_to`), the GPU puts `Resample` over the whole frame. If equal — there is no step, the bytes are as before (t631b). The step of the reel enters `postfx_key_hash` and the GPU `plan_key` (t631c).
  **A layer of a foreign size is not skipped silently**: `complete = false`, and the reel additionally has a `debug_assert` — its size is our arithmetic, not a message of the decoder (t633, t182). The `head_zoom` of an attachment is computed by the cameras of THAT reel where the instance stands — as in `nest_scales`.
  - A clip without a warp — `warp: None`, the path is the former BYTE-FOR-BYTE; the export's stored reference (t11) stands on this.
  - **Reverse + stretch — "WARP, then MIRROR"**, the anchor is the actually consumed `used`. A mirror BEFORE the warp would drive the speed curve backwards and desynchronise A/V (the audio mirrors the already consumed forward stream). The phase of repeats may then differ from the mirror of the output axis by half a frame; at rate = 1 there is no discrepancy (t24 and GOLDEN are intact).
  - **A procedural source under a warp follows the CONTINUOUS tick** (R.56, item 448): the generator and the title have no frame grid of their own, and the floor gave the slowed title steps of two frames — at the root just as in a reel.
  - `u` (the progress of the event) and `burst_index` (the noise seed) remain by the OUTPUT time: otherwise the Ken Burns motion would be squeezed into the first third of the slowed clip, and the grain would freeze on repeated frames.
  - `fx_chain_hash` already hashes `fx` and `auto`, therefore a change of speed by itself changes the plan key.
- **A STREAM stage (datamosh-codec-path) runs in `layer_src`, like frame blending** (`video_stream.rs`): the clip's
  pre-FX frame is what the stage's kernel decodes from the event's stream (the event before on the lane, the event on
  the lane above/below as a second input), fitted to the decode size and opaque; the slot stays in the chain, which
  passes it through (`is_stream`). The order (`layers_at`) asks ONLY what `needs` names at the codec size — the frame
  at N in steady state, the history after a seek — never the ordinary decode quality; `video_decode_qualities` says
  the same to the coverage bars. The layer's `content` and `fx_hash` carry the decoded key. The preview shares
  `stream_memo()`; an export sets its own (`set_stream_memo`) and pre-rolls before each frame (`stream_preroll` in
  export.rs: decode the earliest missing frames in budget-bounded batches, `stream_advance`, until nothing is missing).
  Tests t1241/t1242/t1248.
  **The slots IN FRONT of the stage feed it** (stream-input-order, row 484): `StreamStage::front` (picture slots
  before the stream slot, not the leading Geometry node) run on every main-stream frame in `ClipStream::with_frame`
  through the executor the host injects (`install_stream_front`; kt-gpu `stream_front_engine`), and `layer_src`
  replaces them by the identity geometry after the stage (`after_chain`) — never run twice, indices kept. `ident`
  names the front (`front_key`, the position when curved): an edit in front re-walks the history, one after does
  not. No front executor → the frame is missing, never the decoded picture. A new path that builds a stream input
  goes through `ClipStream` or names the front itself. t2470–t2472.
  **The front feeds the codec on the compute device** (stream-front-on-device, row 543): the front's
  executor is an engine on the compute host's device, and `ClipStream::on_device` hands the kernel a
  held buffer (`VideoGpuExec::execute_held`, `HeldOut`) — no readback, no upload; `with_frame` keeps the
  bytes form for the reference walk and the no-device paths. The front memo keys by (address, form). A
  new reader of a stream frame that runs on the device asks `on_device` first. `KT_FRONT_HELD=off` /
  `with_front_bytes` run the bytes form (t2620).
  **The live preview PACES the stage** (decode-request-storm, `StreamPacing`, set by the player on its renderers
  only): the order is the earliest history positions that fit a quarter of the cache (a whole history ordered at
  once ran the decoder through it while the stage read only at composites, and LRU dropped its front — the frame
  never came); the prefetch thread advances the stages (`stream_advance_ahead`: the frame on screen and, playing,
  the frames ahead to the next pass) and keeps passing on a pause while one is pending; a composite runs a stage
  only two positions short — further short it reports the frame incomplete, playing or paused, and
  `stream_short` says how many positions the history lacks (the preview writes it under Loading). No
  picture of another position stands in: the stages after the stream (the event's VHS Tape, the track's
  and the reel's stages) ran over the held frame at the moment asked (catch-up-shows-loading, t2410,
  t2411). The UI thread never computes a history. The reel strip and the poster call `stream_preroll`. Tests t2042–t2045.
  **The prefetch advances a run of frames as one walk** (stream-history-on-device): `stream_advance_run`
  walks each stage to the frame on screen first, then to the run's last moment that is not kept;
  `set_stream_view` tells the memo the loop's start (playhead inside it) or the frame on screen, and the
  memo's want adds the walk's checkpoints (`size_stream_memo_walk`). t2355, t2360.
  **The history is computed ahead** (gpu-throughput D3): once the near part (twice the display's reach)
  has nothing pending, a FAR part walks at class background — inside a loop region to its end and round,
  as many frames as the memo holds (`stream_far_frames`), playing or paused; outside one, playing, a
  quarter of the memo. A far part left pending runs again only while it walks
  (`stream::positions_walked`) or the cache gained a decoded video frame since the pass before
  (`BurstCache::video_inserted`, `player::far_walk_again`, render-ahead D6; the eight-pass `FAR_STALLS`
  is gone), so a source that never comes cannot keep a paused prefetch thread passing. t2432, t2924.
- **Frame blending (R.37 C5, "Frames: blending")** is done in the COMMON code of the plan (`layer_src` → `blend_frames`), not in the executor, which receives an already blended pre-FX frame (invariant No. 7). The kernel is `dissolve_into`, integer and scalar. A blended frame carries its base frame's serial, so kt-gpu's upload key takes the pair and the weight (t250).
  - A PAIR is decided by ONE function `clip_frame_keys`; `layers_at` MUST return BOTH pts, otherwise prefetch warms one frame while the plan asks for two — an eternal miss. With R.56 it also has a second entry — `blend_footage`, inherited from the attachment above (item 448): the reel itself has no pairs, its leaves blend.
  - Weight `k == 0` (a position on the grid, integer speeds, rate = 1) gives no pair: the path is the former byte-for-byte, and GOLDEN_VIDEO stands on this.
  - `LayerBlend` remains in the layer as METADATA (the neighbour + the weight) — they are needed by the `ReadbackCache` key in kt-gpu: the same two frames with a different weight give a different picture.
  - `max_concurrent_layers` counts a blending layer as TWO frames: otherwise the export chunk evicts the neighbour before the composition, the starvation branch fires, and the EXPORT BYTES depend on the timing of the cache.
  - Starvation of either side — the layer has NO picture and the frame is incomplete (catch-up-shows-loading
    D5, t2418): the other side at full weight was a stand-in the chain ran over, reported complete.
- **The axis of the mirror of a reversed event = the actually consumed `used` (R.43, item 292).** `chain_source_window_ext(..).end` is the BOUNDARY "beyond — silence", and it includes `WARP_SOURCE_MARGIN_FRAMES` = 8192 frames of resampler margin; it cannot be the axis: mirroring from it, a slowed mirrored event reads material 170.7 ms beyond its own end, while the video anchors to `ClipWarp::used` without a margin, and A/V diverge. Both quantities live separately in `SrcWindow`; the axis is computed by `kt_fx::chain_source_used`, and the SAME axis MUST stand in the mirror branch of `wanted_audio_bursts` — otherwise an eternal cache miss (rule item 13). Test 282.
- **`FxStateStore` carries the GEOMETRY, not only the parameters (R.43, item 293).** `chain_fingerprint` knows only the KINDS of slots, therefore a trim/cut/punch-out/re-anchoring of a morph piece changes `source_in` with the same id and the same chain structure — and the processor went on reading from the old anchor ("sound from another event"). `set_src_in` moves the anchor with a SEAM, not a seek: the output stays continuous, the reverb rings out (invariant No. 3). Test 283.
- **Underruns are counted in FRAMES on both paths (R.43, item 289).** Before this the path without FX counted frames, and the path with FX counted burst misses: the same starvation gave numbers differing by a factor of 1024. The new counter is in frames, they are comparable with the length of an event and with the output latency. Test 280.
- **The raw (reverse-transport) path has its OWN `wanted_audio_bursts_raw`
  (R.43, item 295).** `render_frames_raw` plays all events through `render_plain_clip` — linearly and without a warp; the prefetch, which counted the window by the warp, warmed the wrong bursts, and the miss was eternal. Test 285.
- **A covered range keeps its final mix** (cached-range-plays, the owner's "variant A"; it reverses R.43 item 302 "the output of audio FX is not cached and cannot be"). `MixPlay::render` is the player's forward render: a chunk `MixStore` holds whole at the current `AudioRenderer::scene_hash` is handed out (`mix_replays`), anything else renders live and is kept when clean. The rules that make it right:
  - the scene is the fingerprints (`AudioClip.fp`) of every event ACTIVE in the burst — body, handles, tail — widened by the track stages' reach; a new thing that changes an event's sound must reach `fp` (it hashes the model event's Debug plus what the renderer derives), or the store replays a stale mix;
  - linear play and loop laps are separate contexts (`MixCtx`): a lap after the first carries the previous lap's ringing; the first recording of a frame stays;
  - after a replayed chunk the FX state is stale; before the next live chunk it is BROUGHT BACK (kept-mix-settle): through the replayed frames themselves when they are within `settle_frames` (the continuous play, byte for byte, t2370), else a reset and a discarded play of the settle length through `render_chunk` — the loop's wrap included, so a lap rings the lap before it, not the timeline before the region (t2372, t1932). A reset alone recorded a lap with the wrong past and replayed it every lap (found-defects 390). `settle_frames` is asked of the TIMELINE frames (`pieces` folds the head): the unfolded head finds nothing past the first lap;
  - what cannot be warmed keeps nothing for the settle length (`keep_from`): a starved chunk or warm-up (t2371). After a seek every chain pre-rolls, track stages included, so `fx_reset(head)` keeps from the head (t3365);
  - the store is cleared when a source comes, goes or is REPLACED — by `SourceFacts::epoch`, never a count
    (a replacement keeps every count, and the former file's mix replayed, t2540); offline paths never see it.
  - the store is bounded by its base plus the ledger's `Mix` grant for the loop region (loop-keeps-its-lap):
    `MixBudget` lives in `MixCoverage`, the prefetch thread asks it (`mix_want`) when the region changes —
    the render thread never runs a ledger sizing — and the store reads the bound at each new burst; a
    shrink wakes the render thread, which calls `MixStore::fit` at the top of its loop. A loop longer than
    the bound keeps a PREFIX of its lap (`retain_laps` tells the store the loop; it is told again at the
    thread's start): other contexts go first, a lap burst past the kept prefix is not admitted (`passed`).
  `kt-cli probe … --time` still measures the LIVE cost of a place (it never uses the store); `kt-cli preview --loop` shows what the player does on the second lap.
  - **The kept mix outlives the process** (durable-history-and-mix, `mix_disk.rs`): a whole burst is an `Arc` the
    store never writes to again, handed at its publish to the disk tier; the `render-cache` thread writes the
    pending bursts at rest (its quiet, before any device or encoder) in blocks of `mix/v<FORMAT>/` under a DURABLE
    scene — `scene_hash` mixed with `AudioRenderer::sound_salt` (the media's `sound_identity`, a copy's being its
    original's; the audio plugins' kernel versions) and the build's salt (the decoder's major,
    `AUDIO_PATH_VERSION` of `audio-path.txt`: **a new file that can change a sample of the mix goes into that
    list**, t4145). The prefetch thread plans the reads ahead of the playhead and over the loop (`mix-restore`,
    class near); the render thread drains the ring at the top of a pass into the store as first recordings and
    opens no file. A medium with no durable identity keeps nothing on disk; the export never reads it (t3352).
- **The audio render thread never builds a renderer** (the player's `engine-build` thread does, edit-without-rebuild): `AudioRenderer::new` took 412 ms on the owner's 1974-event project against a 341 ms ring, and 5–7 s in a loaded test run. During playback the old renderer plays until the new one is published; a build asked on a pause holds the next start (`build_holds_start`, time stands before the first frame). The opening's build is the first model. **The swap costs what the edit changed** (t1940): `sync_fx_since` skips every event whose `AudioClip.fp` is unchanged, a reel's pre-roll is computed once per build (`preroll_bursts`), and the old renderer is dropped on another thread; `LoopStats::max_swap_us` reports the longest swap (0.6 ms at load 48, was 244–425 ms).
- **The cost of a place depends on the LENGTH OF THE REGION** (R.43, item 303): the wrap-around is a seam, and a seam resets the ready resampler buffer (`Warp::seek_source`), and it is primed again, ≈0.3 ms per chain. A short region wraps more often and pays more often: 300 ms over the reverb tails costs 10.2 ms/s against 4.7 for a region of 1700 ms (7 chains, release). The worst is a region with NO BODIES of events — only tails. This must be measured in REPEAT mode (`kt-cli probe … --time` prints both the linear run and the loop): a linear measurement does not see the dependence on length at all.
- **Nothing in the hot path may be O(the whole edit)** (R.43, item 305).
  `overlap_weight` went through ALL the clips FOR EACH FRAME, and the cost of a PLACE grew linearly with the size of the PROJECT: 7 events — 3.6 ms/s, the same 7 plus 2000 distant ones — 92 ms/s. The set of covering events changes only at boundaries, therefore it is computed once by a sweep (`LaneCover`), and per frame a binary search remains; the maps lie in an array BY TRACK NUMBER (a hash per frame cost 40 % on small projects). The order of indices in the set is ascending: `overlap_weight` takes "the first two" in exactly that order, and GOLDEN_AUDIO stands on this. Tests 292/293 guard it.
  The search itself gave 11.5× on the user's project (889 → 77 ms); on top stands the flag `overlaps` — for an event that overlaps nobody, the weight is identically 1.0, and the path is closed by one `bool`. It is free and helps where many events are active at once; on a real edit it is about 1 %. **Do not compare the share of total time between benches** — it has a different denominator (item 305).
- **The mixdown weighs a constant run once** (kernel-specialization): `weight_run` splits an event's frames
  at every regime boundary of `fade_weight · overlap_at · gain` (fade and overlaid windows, the lane
  cover's bounds, the FX tail edge) and says whether the regime is a constant; a constant run takes the
  weight once by the same expression and multiplies inside `fast!`, a ramp keeps the per-frame formula. A
  new term in the weight is a new boundary in `weight_run`, or the run hands out a stale weight (t2173
  holds the bytes on the specialized, general and baseline paths; a `debug_assert` compares the run's
  last frame).
- **A warm render allocates nothing** (per-sample-costs, t2684): an event's chain output, the laps'
  buffers, a stage's sum and key signals and the active-event lists come from `FxStateStore::pool()`
  and go back to it in the same call; the reel maps are a `OnceLock` of the build; a sub-mix burst the
  ring let go is refilled (`NestStream::burst`). A new buffer on the render path takes it from the pool;
  t2684 counts every allocation of four warm seconds, linear and looped.
- **In the tail of FX the warp is not computed** (R.43, item 304): beyond `gate_end` the dry signal is zeroed by the gate anyway, so a chunk lying entirely beyond it is skipped — byte-identical by construction, but without the resampler and without reading the source. Tests 294/295.
- Seek: reset FX + pre-roll max(tail, 100 ms) into garbage (test 7). **A track stage pre-rolls too** (track-stage-preroll): `FxStateStore::stages_warm` is false in a fresh store and after `reset_all`, and `render_stages` then runs each stage whose lane (or key lane) rings in `[start − P, start)` through `render_stage` — the play's one code — into a discarded scratch, `P` = its chain's static tail + look-ahead, a keyed stage's key chain's + its look-ahead; its misses are `warmup_misses`, its frames `RenderStats::stage_prerolls`, its record `play::STAGE_PREROLL`. Whoever already warmed the stages sets the flag: a reel's move (`NestStream::rewind`), the kept mix's settle window, the pause meter. The start's hold waits for that window's sound (`stage_preroll_before`, t4103). t3361–t3366. `reset_all` reaches EVERY stream through a chain: events, their laps, track stages, reels' sub-mix streams and the sidechain key branches (t2375: a key branch left out rang the old place into the detector). A reel's pre-roll counts its own track stages (t2376). A new state the render thread keeps joins `reset_all` and, when it rings, a pre-roll.
- `Player::wake()` is public: kt-app's `audio-output` thread parks on it and opens the sound device on Play (kept-mix-settle D5). Every input that should open or close the device notifies it already (play, pause, seek).
- **A seek's flush is stored BEFORE its generation, and a start waits for its drain** (play-start-and-prefetch D3, t2641): a consumer that drains flushes itself sets `AudioShared::drains_flush`, and a start then writes nothing while `flush` is pending — the drain would drop the pass. A test that pops the ring by hand leaves the flag unset. A new way to set `flush` sets `starting` with it. **And a pass reads the generation around each of its pushes** (found-defects 857, t4813): the fill loop took it once at the pass's head, so a seek that landed inside the pass was not seen while the pass pushed the old place's bursts behind the consumer's reset — and a pass the device kept up with never ended, so the new place never came (on the unfixed code, 15 of 16 runs of t4813 never heard the place sought). Now the burst is not pushed, the pass ends, and the flush is asked for once more (the consumer's first reset may have passed before that push); `seek_all` stores the flush behind the generation too, for a push that lands between its two stores; the start's pass is not committed of a place a seek has left. A change of sign or a loop flip flushes from the NEXT pass's head, behind the straddling pass — nothing of them stays in the ring; the press waits for the pass's end. **A running pass ends by its time too** (found-defects 1260, t4815): it ended only when the ring had no room for a burst, and one the device kept up with never ended, so the fold of the consumed frames (the playhead's step), the meter's publish behind the fill, a sign change and a loop set while it plays waited for it — once per pass, and a pass could be a whole play. A pass is cut behind a burst once it has rendered `PASS_SPAN` (the sleep's own 8 ms) and is not followed by the sleep: the head runs between the bursts, once a burst at least (on the bench's wall-clocked device: 59 passes a second at 19 ms a burst, 12 before; 47.5 at 21, 1 before). The no-sleep half is the ring's: with the 8 ms behind every cut pass a burst of 19 ms came 27 apart, the ring drained in under two seconds and the device was short on every callback (t4816 holds it on the bench's device; t4815, on the stand without a clock, holds the span). SLOW is judged over the render time of the last four bursts of running passes, across passes — a pass is one burst when the render is slow, and a window of one pass would never hold four. **The play is read again at each burst, and behind a raise** (found-defects 1263, t4534): the pass's head read it once, and a burst that stood through a pause raised the pressure behind the pause's release — the vote stood a `PRESS_HOLD` after the pause, the background held at rest. Now a burst's checks run only of a play that still runs, and a sign that landed behind a pause is taken back at once. The start's whole pass still hands over nothing to the head while it renders the ring (found-defects 158). The flush is asked for where the cut is seen, not after the publish; what stays by construction is one fill of the old place between the pass's last push and that store (microseconds). A test lands a seek inside a pass on any machine by holding the thread at `RenderHold::{Push, Pushing, Commit, Committing}` (`hold_render_thread_for_tests`) and the seeker between its two stores (`hold_a_seek_for_tests`): t4813 reaches the two checks before a push and before a commit, t4814 the two behind them, the store of the cut and the second store of `seek_all` — each removed alone reddens its own scene. The stand of `tests/program_player.rs` takes the place of what it hears from the transport again at each drop of the ring and each jump: by what was heard alone, a seek back asked the decode of the place the decoder had left, for ever.
- **Play's first sound is measured by the render thread** (D4): `play_at_ns` → the first frames consumed after it → `first_sound_us` and `play` aux `first_sound`. `preview_bench`'s `device_open` models the device's open on Play (t2645).
- **A thread that parks on another's news either sees the change under its lock or takes the notify count before it looks** (`Wake`); a notify outside the lock of a flag-and-condvar is a lost stop (the compose thread's, t2640). The list of hand-offs checked: play-start-and-prefetch design D2.
- **A split of a pitched event is ONE stream** (pitch-event-edges D3): `run_predecessors` marks for an
  event the one it continues (same track, abutting, the next material frame, both chains read across
  edges with the same structure and look-ahead, no reverse/overlap/transition at the join, no tail
  on the predecessor, no warp: under a warp `source_in + len` is not where the material goes on).
  `render_fx_clip` asks `FxStateStore::hand_on` at the event's frame 0: when the
  predecessor has just played to its end, the two processors are SWAPPED and both re-synced. It
  relies on clips being rendered in ascending order in every burst (A before B) — that is what makes
  it slicing-independent; do not reorder the clip loop. An event that reads across edges and starts
  inside a loop region gets no loop span (D5): it is not what sounds after the wrap (t1105–t1112).
- **A loop lap of a context chain with a tail is a seek plus the earlier laps** (loop-pitch-tail-dip):
  `render_fx_clip` asks `FxStateStore::start_lap` before the read; on a lap entry the processor that
  stands in its tail moves to the event's ringing laps and the event gets the spare (or a new one),
  cold. The ringing laps are read for the SAME output frames, each continuing its own clip-local
  stream, and summed at the tail zone's weight (1.0 × gain) until the tail-zone end; `MAX_LAPS` = 4,
  `reset_all` drops them (a seek), `retain_clips` drops a removed event's. Without a loop no lap entry
  happens — the path is byte for byte the former one (t1440, t1441).
- Prefetch is idempotent: wanted − coverage() → submit; keys strictly on the playback grid (defect i); the head of a loop region — a pin in the cache (test 14).
- **The video look-ahead fits the cache until it is read** (video-prefetch-thrash). `video_prefetch_wants` walks the window frame by frame, nearest first, and cuts it at a WHOLE frame within half the video budget, counting every layer at its own decode size; dividing the budget by one frame of the largest quality ignored the stack of layers, and the showcase's pass wanted 604 MB of 512. `video_prefetch_pass` then `refresh`es the window far → near (LRU ranks a prefetched frame by its INSERTION, so the nearest went first), and the prefetch loop withdraws the NearPrefetch video requests its window no longer asks for — the loop is their only producer; the window starts at the frame ON SCREEN (`video_display_frame`), or that withdrawal would drop the frames the latency still has to show. A Playback video request is THE FRAME ON SCREEN: `compose_preview_measured` withdraws the Playback requests that are not a layer of its frame (Playback outranks the look-ahead, and a lagging decoder spent itself on frames already left, t1418b). `kt-cli probe` and t1416 drive the same pass through `simulate_video_playback`.

- **A span is every decode size of its moments** (preview-throughput D1). `worker_loop` builds one span across sizes and reads it through `read_video_span_qualities`: a picture is decoded once and converted to each size. Two spans, one per size, sent the second behind the cursor, which rebuilds the decoder (9 pictures per frame asked on the showcase). A chunk (`span_chunks`) is whole moments; the budget counts each key at its own size (`key_bytes`); a key past it STAYS queued. A native-size key (`quality: None`) keeps a span of its own. Tests t1520–t1522, t1524.
- **The preview composes on its own thread** (`compose_queue`, ui-never-waits): the UI asks (`ask_preview`) and takes (`take_composed`); the newest ask replaces a waiting one; a frame of a state the model has left is dropped; a chain whose executor time passes `SLOW_CHAIN` goes to the offline device. Playing with the render-ahead producer it only presents kept composites (above). The renderer is an `Arc` behind a mutex: clone the pointer, never hold the lock through a plan. The kept moments' recheck runs there too (`recheck_shown`).
- **A guard taken inside an expression lives to the end of the statement.** `X::new(&lock.lock().unwrap().clone())` holds the lock through the build, and `if let Some(w) = map.write().unwrap().remove(k) { w.shutdown() }` joins under the guard. Clone, or take out, in a statement of its own (ui-never-waits: the UI's edits waited 412 ms for the audio render thread's build).
- **The preview presents** (preview-throughput D2). `Player::present_preview` ends in the executor's display target with no readback.
- **An incomplete frame is never shown and costs no drawing** (no-partial-picture, kkt-26.11.14 M1): no
  `PresentOptions` draws one; an executor asks `FramePlan::starved` before its first upload and stops after
  the resolve for any other incompleteness; `execute_into` leaves no bytes for one, only `execute_once`
  (the export's last resort) keeps them. A new reader of a picture or a level (the meter's
  `sample_levels_at` → `None` on a cache miss) gives nothing rather than the part it has. t2530–t2532.
- **A stream history stops when nobody wants it** (gpu-arbiter): `video_stream::stop_when(who, check,
  body)` sets this thread's stop check, which the host's `ClipStream::stop` answers to the kernel; the
  compose thread checks a newer ask for another moment, an edit and its end, the prefetch thread the
  transport's generation and the project version, a reel/poster job its cancel flag. A stopped run is
  `StreamStop` in the trace and reads as incomplete, never kept; `stream_preroll` gives up between
  batches. An export sets none. t2258, t2259.
- **A player's drop is bounded** (close-while-busy, kkt-26.11.18 T1, t2952): its build, render and
  prefetch threads and every media worker are joined through `kt_time::shutdown` (2 s, left behind past
  it); a worker stops its span between chunks once closed; the render-ahead producer composes under its
  lane's `cancel_check` (`stop::CLOSED`). A new thread of the player joins the same way, and a new long
  loop in one checks the stop between its steps.
- **Every thread that submits GPU or compute work runs as a class** (`kt_time::sched::with_class`,
  gpu-arbiter): the compose thread now (its kept-moment recheck near), the prefetch thread and the
  render-ahead producer near, a media
  worker by the span's priority (a generator's compute frame), the export and every pipeline thread
  offline. kt-gpu's rings admit by it. The player sets `sched::set_frame_period_ns` from its project:
  the rings' bound is one period of it (render-ahead D5; half until then).
- **A kept moment is reached without the work that made it** (structured-telemetry, kkt-26.11.09 I8;
  t2145, t2150, t2151). `compose_via` asks `show_kept` FIRST: a probe plan (`VideoRenderer::probe_plan`)
  keys every stream stage by `StreamKernel::key` without running it, and a key the display's executor
  holds is shown by `present_kept` — no decode asked, no stage, no chain. The kept-moment recheck uses the
  probe plan; the slow route keeps its bytes on the display's executor (`VideoGpuExec::keep`) and a
  replay does not re-time the route; the prefetch thread skips kept moments (`video_prefetch_pass_except`,
  `stream_advance_ahead`). A new input of a stream layer's picture must reach its kernel's `key`, or a
  kept composite of another picture is shown; a kernel without `key` keeps the old path (the stage runs).
- **Playing, the display presents and one producer renders ahead** (render-ahead, `render_ahead.rs`,
  review R2; the loop fill's lanes, width, claims, narrow mode and display gate are DELETED). While the
  transport plays and the producer has an executor, the compose thread answers an ask with the moment's
  kept composite (`PreviewParts::present_ahead` → `show_kept`) or no picture (Loading), running no plan;
  it composes on demand only a moment with no layer, one not decoded yet, or one the producer skipped
  this lap (paused, scrubbing and seeking stay on demand too). The producer is one `near` lane, kicked
  by `play`, a display miss and every playing prefetch pass: from the frame on screen plus its measured
  lead, round the loop region or forward to the first moment not decoded / with no layer, it composes
  what the display does not hold through `VideoGpuExec::ahead` (asks no decode, withdraws no request)
  and keeps it on the display's executor. Where: the display's `sibling_exec` on a card and on a
  software rasterizer alike (the same device: kt-gpu hands the composite to the display's memo on the
  device, a done flag, no wait); the side engine `ahead_gpu_setter` gives (bytes) only for a display with
  no sibling or `KT_RENDER_AHEAD_DEVICE=side`. Depth: `render_ahead::depth` —
  a moment's wall over the producer's own time a moment, capped by `kt_time::mem::room()`; never a
  constant. A moment refused by the memo is skipped for the lap; an incomplete one WAITS for what it
  lacked (`render_ahead::Waits`: a history short by `k` until `k − compose_steps` positions were walked,
  else a walk or a decode), cleared each lap; the display composes a skipped or waiting moment on demand
  (ahead-kept D1, t2931). A new walk of a stream history calls `kt_plugin_api::stream::walked`, or a
  moment waiting on it is tried again only next lap. `KT_RENDER_AHEAD=off`
  for an A/B. t2334–t2336, t2920, t2921, t2925.
- **The displayed frame never stands on the disk tier** (gpu-waits-named, found-defects 835, t3252):
  `restore_in_time` reads on a lane and waits a bound (`RenderCache::read_wait`), then the moment is
  composed; `restore_from_disk` is for threads that may stand (the producer). A new use of the store on the
  compose thread goes through `read_within`.
- **Slow moments are prerendered to disk at rest and played from it** (render-cache-disk,
  `render_cache.rs`; the owner's "By itself in the background", kkt-26.11.17 S5). Its key is the moment's ONE
  key (`moment_key`, durable-moment-key), the memory's too: it names each frame by its LEAF — the identity
  of what the source decodes, asked of the CACHE together with the frame, and the decode size; a stream
  stage's kernel key — never by whether it is decoded now. **A field that makes another picture is hashed in
  `moment_key.rs` and nowhere else.** Never take an identity from the renderer: while a retune waits on the
  worker the cache still answers the old frames, and their old name is what keeps the picture honest
  (t4109). A plan with a frame whose name dies with the process has no disk key (`FramePlan::durable`). Its
  SALT is what makes the pixels, not the build (project-cache-folder D1b, `Made`): the decoder's major,
  the plugins that run in the plan (their crates' source hashes, `kt-plugins-builtin/build.rs`, and WGSL),
  `COMPOSITE_PATH_VERSION` (the hash of `composite-path.txt`'s files — **a new file that can change a
  composite's pixel goes into that list**, t3808). The device and its driver are the folder. The pictures are
  SEGMENTS in the project's cache folder (`results/`, written in that folder's cycle; a frame of another
  salt is a miss and its segment goes when met) of hardware-encoded video (render-cache-codec, the owner's kkt-26.11.18b U4): the host's
  `Config::codec` (`kt_media::segment`), hardware encoders only, every frame a keyframe, a manifest of
  codec, encoder and keys; no hardware encoder → the store writes nothing and `status()` says why; one
  `render-cache-read` thread owns the readers (invariant 5). A segment that goes takes its open reader with
  it: `DiskStore::forget` makes the thread drop the reader of a path before `drop_segment` or `make_room`
  removes the files (Windows removes no file a handle holds); a reader whose frame failed is dropped, not
  kept; a segment the cache folder drops itself (its cycle, Delete) is forgotten by `sync` and handed to the
  thread with its two paths — the thread lets the reader go and removes the files at its turn. A lookup
  waits for no reader and touches no file: it runs on the displayed frame's thread (found-defects 1194;
  t3687, t3688, t3689, t4901). Tests use `RawSegments`. Reads before composing:
  the producer (before its decoded check), `show_kept`, the bytes path (`disk_bytes`); a restored moment
  is kept under its present key. Writes only by the player's `render-cache` thread at
  rest: moments the cost map measured at least half a frame period and their unmeasured neighbours,
  after `QUIET` with no `note_input`, never while playing or under an export's vote; its decodes at
  `Thumbnail`, its device work at class `background`. No export reads it. With no `Config` (tests,
  the CLI without `--render-cache`) nothing changes. t2980–t2985, t2988. A thread stopped by the PROCESS's end
  (`shutdown::ending`) leaves its open segment (and an unfinished source copy) with no call to the disk; a player
  dropped in a running program commits it (t3611). What changes the state it looks up notifies its wake: a
  composite's cost, Play, pause, a published build, a quality (found-defects 974); a look-up the person broke off is
  made again at their rest, and `set_notify` tells the interface when the bars may be brighter.
- **A frame has two keys, and a new field a kernel is given goes into BOTH** (cached-final-render D2, t3335): the
  moment key (`moment_key`, the preview's and the disk tier's) holds the PLACE; the picture key (`picture_key`, a cached
  render's) holds only what the kernels get — the leaf's name and the source's own time, the resolved chain, masks,
  camera, lead, a reel's sub-plan — the tick per LAYER only under a chain whose plugin reads time, and per mix under a
  transition whose plugin does (`chain_reads`, `put_mix_time`); the progress only under `CamMotion` (no plugin kernel
  is given it). A place field (the tick, start, `source_in`, `fx_hash`, a reel's revision) never enters the picture key.
- **An offline job adopts its sources' names** (`export::adopt_sources`, found-defects 1068, t4138, guard t3613):
  every `BurstCache` of its own, before the first decode, with the renderer told of them. A memo of the process (the
  stream fronts) is keyed by what a cache says of its sources; one that says nothing is keyed by a media id.
- **The preview's source copies** (`copies.rs`, persistent-cache D3, t3443, t3444, t3446, t3449): the player's
  `source-copies` thread alone picks each file's copy for the preview's decode size, swaps it in and makes a missing
  one at rest (class background, a short-lived source: invariant 5). A swap is `MediaParts::swap_picture`, never
  `replace_media`: the sound, its effects' state and the kept mix go on. It parks with no clock; what moves a decision
  (mode, quality, build, a raise, play and pause) wakes it. A copy's composite has its own key by the source's
  identity, so memory and disk keep copy and original apart.
- **The memory ledger sizes the preview's memos** (memory-ledger): the prefetch thread tells the
  display's executor the loop region's moments (`tell_loop` → `VideoGpuExec::keep_loop`; never from
  the UI thread, the executor's lock may stand behind a composite), and `size_stream_memo` asks the
  stream history's want after the kept composites' — by `VideoRenderer::stream_want`, every stream
  stage over the loop at its own size, reels included, once per build/loop/quality, and tells the memo
  the loop (`stream_keep_loop`) and each lap (`stream_lap`, the shown moment going back while playing; the
  front memo, a `StreamMemo` of its own in the ledger, is told with the preview's, and the frames cache too —
  `BurstCache::keep_loop`/`lap`, loop-keeps-its-lap):
  a loop History cannot hold keeps a part (stream-memo-budget, t2490–t2492). An offline frame job (strip,
  poster) builds its renderer with a memo of its own, never the preview's (t2493). Both export bodies hold `kt_time::mem::claim()`
  while they run, and the render window takes one before it counts devices and `tight` (on its job
  thread). t2294, t2296, t2297, t2299.
- **The frames cache is sized by the look-ahead and the loop** (frames-cache-growth, t2393, t2394): the
  prefetch pass returns its WHOLE window's bytes (`video_prefetch_pass_sized`), and `size_frames_cache`
  on the prefetch thread asks twice the window, or the loop region's frames + an eighth + the window,
  rounded to 64 MiB, only when that moves (a new quality, region or build recounts the loop). The stream
  pacing reads the cap through `VideoRenderer::set_stream_cap` (a shared build outlives the cap it was
  made with); a new reader of the cache's budget calls `max_video_bytes()` at use.
- **The preview frame's life is in the trace** (capability `telemetry`): the compose thread sets the
  frame's id as its cause, so its decode requests, stream runs and compute jobs carry it; a new thing a
  composite waits for records a `FrameWait`, a new keeper records its store and eviction.
- **Past its bytes the look-ahead asks the first frame of each cut** (`jumps_to`, `CUT_LEAD_KEYS`, D3): reaching it takes a decoder the same time however near it is asked. t1528.
- **A start's first pass reaches the ring whole** (test-hygiene, t2216): the callback primes on the
  first frames in the ring and runs the clock from then on, so the pass after a start is collected in
  `start_pass` and committed with one `write_chunk_uninit`. Pushed burst by burst, a render thread put
  off between two bursts let the device eat them (t1935's underruns at load 192, the bench's device on
  time). `preview_bench` prints how late its device thread woke (`device_late_max_ms`): a red tells the
  bench from the render.
- **A start waits for its sound** (cold-start-audio). The fill loop renders a whole ring in one pass, so at a start (`starting`: opening, a seek, a change of direction, a loop flip) `audio_render` holds it until the bursts of the ring plus the look-ahead margin are cached, at most `START_AUDIO_GRACE`. Time stands before the first frame, so this costs no sync (invariant 6); the limit keeps a dead source from stopping playback (t1537, t1538). A new way to move the render head sets `starting` too.
- Audio of a span's own priority is read between its chunks (t1529): audio has its own demuxer, so the video cursor does not move.
- `preview_bench::play_range` is the real player against a wall-clock output device and a display loop with `draw_preview`'s counts: `kt-cli preview` on footage, t1524 on a model decoder. Measure the preview with it, and with the footage in /dev/shm: on a busy disk two runs differ by hundreds of incomplete composites.
  **A test that plays through it and judges underruns or real time takes the machine** (`threads-required = 'num-cpus'` in `.config/nextest.toml`, render-starve, found-defects 933): the audio render thread is an ordinary thread, and under a full parallel run its 8 ms sleep came back 100–800 ms late (`schedstat`: runnable, waiting for a processor up to 158 ms of every 250), past the 341 ms ring. A new such test joins that filter.

## A build costs what the project holds, not its square (builder-cost-guard)

- **The builds are guarded by counts** (`tests/build_cost.rs`, t2062–t2067): six generated axes
  ×1/×4/×16 (events with transitions, a long signed shaped speed curve, placements of a growing
  reel, a reel of placements, a cutting layer, linked curves) through validation, `effective_clips`,
  both builds, `gen_sources` and the file round trip; walked elements (`kt_time::cost`) and bytes
  allocated may grow at most 2× the scene's factor. `effective_clips` flattens placements, so its
  bound is its output's size. A new build pass joins `passes()`.
- **A reel's revision is computed once per build**: `revisions_scope` (opened by both builds and
  `gen_sources`) memoizes `content_hash` per reel; a nested reel enters its parent's hash by its own
  revision. A new place that asks revisions per placement opens the scope.
- **A transition's engine events are found by `PieceEdges`** (original id, edge), the ends by
  `kt_model::Indexed` — never `clips.iter_mut().find` per transition.
- **The rebuild-outlasts-the-ring case is a test seam** (`hold_builds_for_tests`, t1935): the
  builder thread holds each build; zero in the product.

## Law P: the media path is a property of the SOURCE, not of the plan (R.53, item 412)

The renderers know about media exactly `MediaId`; WHAT lies at that address —
a file, synthetics, or a generator with parameters in the path — is irrelevant to them.
Hence the law: **`Command::SetMediaPath` has no right to clone
the project, rebuild the renderers, or touch other people's sources.** Its
only addressee is the worker of THIS media.

- `Command::touches_render_plan()` — an exhaustive match in kt-model:
  a new command will not compile until it is stated whether it moves the plan
  or not. `SetMediaPath` is the only one that answers "no".
- `Player::retune_media` puts the new path into `Queue.retune` — a SEPARATE
  field, not a `RequestKind`: a seek in the middle of a parameter drag would silently
  cancel the request by generation cancellation. The worker handles it FIRST, before
  `pick_next`, and there it also clears the source's cache — the race "the old frame
  is appended after the clearing" is removed by construction.
- `content_version` is separated from `project_version`: prefetch wakes up,
  the renderers are not rebuilt. The rebuild condition in `prefetch_loop`
  looks ONLY at `project_version`.
- A source that does not know `retune` (a file — always) is honestly recreated
  through `replace_media`; the predicate `kt_media::factory::
  can_retune` decides this, and it MUST match `MediaSource::retune` exactly (guard t499).

A precedent of the same kind — `on_region_changed` (R.43 item 296, guard t286):
`set_project` is a clone of the whole project plus a stop of the audio-render thread,
and one may not pay for an edit that the plan does not touch with them.

### A generator on the EVENT (R.59, stage 2)

The values of the generator moved from the media to the event, and law P has only
strengthened because of this: the source's address is computed from the EVENT (`clip_source_addr` =
`GEN_TAG | id` for a generator, `c.media` for all others), and the VALUES live
in the source's state and arrive through the retune lane.

- **The address — from the event, not from the values.** It enters the plan, and a hash of
  the values in it would mean rebuilding the plan on every keystroke. The
  form of the request `(address, tick, quality)` has not changed, so "the request ==
  the read", the coverage bars, prefetch, export chunks and the coverage of reels
  work without edits.
- **The list of sources is computed by ONE code — `gen_sources(project)`** (the root
  plus every reel through `effective_reel`). By it they are raised by
  `Player::sync_generators`, `render_raw_*` and kt-cli. There must be no second enumeration:
  if they diverged, export would render something other than what the preview showed.
- **Foreign memos are cleared by THE SAME thread that applies the reconfiguration.**
  `Retune::Gen` carries a list of the addresses of the ancestor reels
  (`reel_chain_of_clip` → `nest_source_id`), and the worker invalidates them
  right where it clears its own cache. If the caller invalidated them — between "cleared" and
  "applied" a composite on the OLD frame would manage to pass and write the stale value again. Guard — t663.
- **The plan key is recursive over the sub-tree.** A starved frame is a function not of the reel's
  revision but of what the worker managed to put in; written under the revision's key alone, it gave
  a BLACK reel forever: the key did not move from the warm-up, and outside the composite was declared
  complete. The live player fell into this on every cold start.

## The export is a pipeline inside one file (export-throughput)

- **The chunks hold their frames** (export-pipeline-determinism): every frame a chunk not yet written
  names is held in the cache, and the look-ahead is the bytes held. Never let the pipeline's
  correctness rest on LRU or on the budget being large enough: a composite's read refreshes frames
  never needed again. The same check of a pressure test has to be RED on the broken code (t1601):
  a size and budget chosen by reasoning passed on it.
- **The serial pre-roll also heals**: what it re-reads, the pipeline asks again in `decode_requests`.
  A new thing the serial loop does per frame needs its pipeline twin, or the two differ.
- **Compare speed with two binaries started together, each on its own copy of the project**, and
  run a same-binary pair as the control: alternating runs drown in other builds, and two runs on one
  project file can split by 50 s with identical binaries (cause not found).

- `export_pipeline::run` is the product's export; `ExportOptions.serial` (= the former one-thread
  export, `render_raw_video_range_with` + `render_raw_audio_range`) is its REFERENCE: t1451 holds
  the pipelined frames and samples equal to it. A change to what a frame is goes into the shared
  code (`build_plan`, `chunk_requests`/`decode_requests`), never into one of the two paths.
- **Nothing the writer emits may depend on timing**: the audio is interleaved by the fixed rule
  (after frame `i`, the audio up to its end), and the progress counts are the WRITER's (frames and
  audio frames written) — t955 compares two exports' event streams element by element.
- **The ring's frames in flight follow the device** (export-readback D1, t2961): after each `submit`
  the compose thread collects every frame at the ring's front that `VideoGpuExec::done` reports
  finished, and blocks in `collect` only when `readback_depth(w, h)` frames are in flight. Never
  collect "when N are in flight": a device's latency, not its work, then sets the export's rate. The
  profile and the trace carry the ring (`export_stage::RING`) and each frame's time back
  (`LATENCY`); the clock there only measures.
- **A pipelined chunk is counted by what its frames ask** (`pipe_chunks`, render-speed-no-card D5): the
  serial measure, the project's largest size times its most layers, is one frame on a project with a
  4K moment, and nothing then runs in parallel within a source.
- **The look-ahead is bytes, not chunks** (`lookahead_bytes` under `pipe_cache_bytes`): a chunk
  being composed must never be evicted (R.15 item 1), and at 4K decode sizes a chunk is one frame.
  Its bytes are real memory: moving them moves the render's peak, and a 3 GB render has no margin. A
  change of chunks or of the look-ahead is checked under `MemoryMax=3G` more than once: one such run
  passed and the next was killed.
- **A stream stage takes the pipeline** (stream-round-trips D6, row 490): the decode thread pre-rolls the
  range's history before its first chunk, and the compose thread builds the plan of a frame with a stream
  stage in frame order and hands it to a worker (`Job::Planned`) — a worker never re-walks a history the
  memo dropped. t2707.
- **A look-ahead walk is bounded by what a stage on screen reaches** (stream-round-trips D8, row 660,
  t2710): no stage on screen walks nothing far, every walk is at most `STREAM_WALK_SECS` of frames. A
  divisor taken from a stage's frame size is 0 where no stage is: never divide by `max(1)` of it. The walk
  of the frame ON SCREEN runs at the display's class (D10, t2711).
- **An incomplete frame is composed again before it is written** (gpu-leftovers D5, found-defects 522):
  `decode_requests` asks a key its span dropped alone up to `export::RETRIES` times in both exports, and
  every compose site (serial loop, pipeline workers, the ring's `collect`, `depth == 0`) composes an
  incomplete frame again up to `RETRIES` times (the serial one decoding what it lacks first). A new compose
  site in an export does the same. Exports compose through `execute_once` (no memo, the settled run form).
- The clock is read only into `ExportProfile` (`kt-cli export --time`), never to steer — with ONE
  exception (render-honest D1, row 710): `DeviceRule` chooses how many of several devices compose
  from the frames dispatched per second of wall. It steers only WHICH device composes a frame; the
  compose thread names each frame's worker to the writer on the order channel (frames go out in
  order, every worker is FIFO), so a count that changes writes the frames of one device (t1573,
  t2901). A new reader of the clock in an export steers nothing a frame IS.

## Tests
1–3 (concatenation/crossfade/gain), 7 (seek determinism), 9 (scheduler), 11 (golden export), 13 (viewport black), 14 (loop).
- Tests 166–168: `tests/loop_fx.rs` (the seam of the wrap-around, a short region, a complex edit without underruns).
- Reverse transport (J4 v1.4): rate<0 — the render thread renders blocks BACKWARDS (render_frames_raw/render_looped_raw, WITHOUT FX — dry, as in Vegas) and unrolls frame by frame before the ring; the callback does not know the direction (|rate|), the sign is applied in advance_frames_wrapped (wrap in both directions). A change of sign = a mini-seek without bumping the generation (reset FX + flush of the ring). Tests 41–45.
- **Overlaps (R.28, item 162)**: with `project.overlap_layers` the overlapping of clips is legitimate and sounds by itself — `overlap_weight` (v1: equal-power for two, 1/N for 3+) is multiplied by the transition's weight in `overlap_at`. On clips butted together it is identically 1.0, therefore GOLDEN does not move. Video (item 177): on top is the one that STARTED LATER — the Vegas rule; the composition key `(Reverse(lane), start)`. The timeline lane in kt-app draws in the same order, the hit test in the reverse.
- Transitions (R.24, items 135–138): crossfade/dissolve — an explicit TransitionEvent. Audio: the fade windows are precomputed in AudioRenderer::new (the boundaries are floored to frames by the same conversion as the clip boundaries — the conversion of old overlaps is byte-exact, GOLDEN was not regenerated); the "handles" read the source beyond the edges of the piece, beyond the edges of the material — silence / a clamped frame WITHOUT underrun; for reversed-FX clips the handles are disabled (the mirror anchor window_end). Video: the window pair is blended linearly (k/4096) into one layer before alpha_over, and the missing half — full weight + complete=false. **The fade (R.25)** — a transition with one live end: the window is marked solo, the layer is multiplied by the alpha k/4096 and goes through the ordinary alpha_over (the lower track shows through beneath it, if there is none — black), `complete` is NOT reset: there is no pair by the MODEL, there is nothing to wait for. The audio weights of the fade are the same equal-power. The render length — `project_range` = max(material, `project.timeline_end`): a trailing Gap of a foreign file is rendered black/silence (item 158). FX tail beyond the material is not weighted.
- Loop "armedness" (items 132–134): the wrap of audio/prefetch is consistent with the TRANSPORT (wrap only from inside the region; the edge `p == e` is inclusive, for reverse — `p == s`). `loop_armed` is recomputed ONLY on jumps (a change of generation / sign of rate / region values) from the wrapped playhead through `loop_arm_after_jump`; the current `render_head` is UNSUITABLE for this — with an armed loop it grows linearly and is folded on every burst. Both fill branches, the Playback prefetch and `advance_frames_wrapped` go through the single `effective_region` (None on disarm — the linear play of what is under the cursor). A flip Some↔None on the fly (Loop switched on during play, the boundary dragged past the playhead) = a mini-seek without a generation bump, like a change of sign. `video_display_frame` is a two-sided condition on the wrapped playhead, it needs no flag (inside the region ⟹ armed by construction). The reverse fill is gated symmetrically (`render_head <= re`): the guard `> rs` switched the loop off when render_head went below the start of the region. Tests 132–134.
- The video DISPLAY clock (item 56): the playhead moves in quanta of the audio callback (PipeWire up to 2048 samples = 42.7 ms) — the consumers of the position for display go through video_playhead() (display_extrapolation: the wall-clock interpolates BETWEEN steps of the master clock, clamped to the size of the last quantum; the raw output_latency jitters — latency_smooth, an EMA, is read). Audio remains the master (No. 6), offline paths do not see the wall-clock (No. 11). Test 56.
- **The wrap of the loop is a SEAM (R.28, items 166–167)**: a break of the clip-local position during CONTINUOUS output (the wrap of the region, a mouse shift of the clip during play) does not reset FX — `ClipProcessor::seam` moves the source, the reverb rings out through the circle. `hard_seek` with pre-roll stays exactly for a real seek: its sign is `reset()` (done by the player itself on generation / a sign change of rate / a flip of loop). Pre-roll misses — `RenderStats.warmup_misses`, NOT `underruns` (they are not heard). The background prefetch folds the look-ahead window into the loop region (`lookahead_windows`) — beyond the end of the region there is nothing to warm, and the evicted head costs misses on every lap.
- **The level of the event (R.28, item 174)**: `VideoClip.opacity_k` (0..4096) is multiplied by the layer's alpha right where the fades live — an ordinary layer through `scale_alpha_into`, a solo fade is multiplied, in a dissolve pair the levels are blended by the same weight as the picture. 1.0 is an identity, GOLDEN is intact.
- **"Black box" (R.28, item 175)**: `flight::FlightRecorder` — a ring of 512 records, written ONLY by the render thread (it does not enter the callback, invariant No. 6). Deduplication of consecutive ones, a snapshot of deltas once a second and only if they are non-zero, a separate event `STALL` (playing, but the playhead stands still). The dump — `Player::flight.dump()`.
- The prefetch thread skips passes when idle (a pause + the state has not changed); the audio render sleeps 8 ms during play (the ring's margin is fourfold) — 2 ms gave 500 wake-ups per second (item 53).
- **A pause parks both with no clock** (one-scheduler, t2240): after the pause's two tail passes the render thread, and after one skipped pass the prefetch thread, wait for `Wake`'s notify count to move (`seen` before looking at the state, `wait_since` after), so a notify between the look and the wait is never lost. **A new input either thread acts on notifies `wake`** (play, pause, seek, rate, preview quality, loop region, a published build, a retune or a replaced source, the drop), or a paused player never sees it. The player's `bg_pause` vote pauses the scheduler's visible and background classes while it plays. `Player::sources()` hands a job the add/replace/remove bodies: their decoder join never runs on the UI thread.
- **Transitions of R.51 (items 396–401)**: the inversion (`TransitionEvent.invert`) is executed by the PLAN — `apply_invert` in video.rs (swap of the sides + k→4096−k before the kernel); the kernels/WGSL/cache keys are untouched, and any assembly of a `Dissolve` pair MUST go through the helper. An overlaid transition: the window = the overlap zone (`TransitionEvent::window`), attached in audio `build_reel` and in video by `reel.transitions()` (NOT by the root — a transition inside a nested reel would otherwise silently disappear, the defect of R.50 closed in item 399); the overlap window mutes the built-in equal-power through `fade_*_excl` + `overlap_at` → 1.0. Volumetric kinds: `trans_ext` (the f64 homographies → f32) — the single source of ext; it is not in the cache keys (a function of the already hashed mode/p/k). The directional kernels are guarded by the closed-form t459 on ramps: t224 holds the kernels to stored frames and is blind to a defect those frames already hold.

## The sub-mix of a nested reel — a producer with pre-roll (R.50 item 387, R.55 item 440)

An embedding in audio is **a virtual medium under the fetcher**, not a branch in the
mixer: therefore `render_plain_clip`, `render_fx_clip`, the weights,
`chain_source_window_ext`, `fill_source` and the ORDER OF SUMMATION of f32 know nothing
about reels, not a line, and GOLDEN_AUDIO does not move.

**Law C4: the sub-mix is rendered ONLY FORWARD and only in ascending
reel time.** The reverse and the stretch of the instance act on the SAMPLES of the
finished mix — just as on the samples of a file. The internal reverb must
sound forward INSIDE the reel, and a mirror from the outside gives a reversed reverb; playing the reel backwards means computing a third result that belongs to no one.

**The producer (`NestFetcher`) — three branches and not one more:**

1. a burst in the ring — hand it over, do not touch the state;
2. ahead of the cursor by no more than a block — CATCH UP forward;
3. otherwise — **the canonical move**: reset, start from the BLOCK BOUNDARY minus the pre-roll, forward to the required point.

The canonicity of the grid makes the value of a burst a pure function of the index.
The two-valuedness "reached continuously / moved" remains exactly one — the same
pair `seam`/`hard_seek` as for an ordinary clip. **The fourth branch is a new
sort of non-determinism**, which does not occur in audio (invariant 11).

**Pre-roll and block are functions of the PROJECT, not of the memory budget.** This is the only
way to break invariant 11 here: the size of the ring would depend on the budget —
the bytes of the output would depend on it too. Pre-roll = the tail of the most tail-heavy
chain of the reel (recursively), block = 4× the pre-roll. A reel without tail-heavy
effects has a ZERO pre-roll, and reverse costs the same as direct playback.

**The state key is the INSTANCE (`ClipId`), not the reel.** The reel in five places is
five different streams through its chains. **A stream exists only where its instance sounds** (cached-range-plays, t1937):
it is born at the instance's first read (`NestStream::synced`), `sync_fx` carries over only the
ones that exist, and one a second away from the rendered range is released. Building every
placement's inner chains in `sync_fx` grew the player by 1.3 GB/s for a reel placed 400 times. The reader is delivered by `AudioFetcher::
begin_clip` (an empty default, one call per clip per burst).

**The sub-mix is NOT put into the `BurstCache`**: its production is a run of the reel's
FX state, and only the audio-render thread touches the state (invariant 2).

**The request and the read — ONE function `nest_read_window`.** The producer reads the reel
wider than the consumption window (the move begins at the block boundary), and if you do not widen
the request — an eternal miss on every move (item 13, t17). The gate is by REVERSE, not by the warp: the warp is monotonic, and on the direct path the request does not move by a single burst.

**The address of the reel in the plan — `nest_source_id(seq)` (`NEST_TAG | id`).** Without the tag
it numerically coincides with the address of a FILE with the same id, and `validate` forbids
this precisely so that they do not share the cache.

## The internal time of a reel is CONTINUOUS (R.56, item 448)

**The grid floor is set by the LEAF, and only a FILE leaf.** A file has no frame "between
frames" (the decoder gives the nearest one, and two keys for one
frame are a double cost of the cache), therefore `clip_source_pts` for it did not
change. For a PROCEDURAL source (a generator, a title, a placeholder — the sign `MediaInfo.fps == None` with `has_video`) a frame is a pure function of the tick:
the floor there only splits the motion into steps. A REEL has no floor at all —
`clip_inner_tick == clip_material_pos`, its inner time is the time of the editing. Before R.56, at rate 0.5 two adjacent output frames received one
`inner_t`, the memo returned the same record, and titles/automation/cameras inside
a composition went in steps of two frames.

**The facts of the sources arrive through the same channel as the natives** — `SourceFacts`
(`natives` + `procedural`), `VideoRenderer::new_with_facts`. The plan remains indifferent
to the media path (law P): "what lies at the address" is a property of the
SOURCE, and the renderer learns it from whoever opened the source. If the
player, export and kt-cli diverged on this question, the request and the read would compute different
keys (invariant 4).

**The blending of frames on an attachment is done by the LEAVES.** The mode is inherited downwards
(`PlanCtx.blend_footage`, `nest_blend(clip, inherited)`), the sub-composite per frame
remains ONE, and the GPU receives an already blended pre-FX frame by the ordinary
`LayerInput::Frame`. Two sub-composites would be twice as expensive AND would return steps to the procedural one (both would be assembled on the grid). The flag MUST travel in FOUR places, otherwise they will diverge:
`clip_frame_keys` (request == read), `max_concurrent_layers_in` (the chunk
budget), `reel_coverage` (a run of the file child shorter by a frame) and
the GPU `plan_key` (`n.blend` next to the reel's `content_hash`): there is no sub-composite memo of
its own, the sub-composite is held under the plan key.

**A test trap:** a fresh `BurstCache` starts the numbering of content
anew, while `UploadCache` in kt-gpu is keyed ONLY by a serial number — two
caches for one engine give it identical keys for different frames. The cache in the
test MUST be one for all moments, as in the program.

## A reel's revision = a PAIR (reel, instance overrides) (R.59, stage 3)

The engine knows nothing about publication at all: `Project::resolve_reel` hands it
ready clips. Exactly one thing changes — "the revision" has stopped being a function of
a single reel.

- `instance_content(project, seq, overrides)` EQUALS `content_hash` when the set
  is empty. Otherwise all the keys of the memo, the sidecar previews and
  the GPU plans would move for projects that do not use publication.
- `VideoRenderer::nests` and `AudioRenderer::nests` are keyed by `NestKey =
  (MediaId, u64)`; `VideoClip.nest`/`AudioClip.nest` carry the pair. Two
  instances WITHOUT overrides share ONE sub-renderer — that was the gain of t442/t443, guard `nest_count()` (t676).
- `NestStream.seq` is also a pair: when the overrides change, the sub-mix stream
  starts anew, as when re-hung onto another reel.
- `nest_scales` was rewritten from a flat enumeration of reels into a WALK OF THE TREE
  of instances with their sets. The step is still ONE per reel (t450),
  the maximum became honest (t679).
- No new cache addresses are introduced for the REEL: the instance's `content` itself
  gets into `fx_chain_hash`, the GPU `plan_key` and the sidecar.

**THE ADDRESS OF A GENERATOR'S SOURCE IS SALTED, and this is not "one more key".** Since R.53
the address is `GEN_TAG | id of the EVENT`, and it unambiguously determined the VALUES:
one event — one set of values. An override removes the premise: the same
event INSIDE a reel plays in two releases with a different title. Leave the
address shared — the request and the read would meet on it (invariant 4 formally
holds), and the frame would come back a FOREIGN one. Therefore:

- `gen_salt(published, overrides)` — the salt; it is EXACTLY ZERO when and only when
  no handle of the set is able to reach the source
  (`kt_model::overrides_touch_sources`). The root, a reel without publications and
  an instance without overrides get the former addresses byte for byte.
- `gen_source_addr_in(id, salt)` — with a zero salt it is the former
  `GEN_TAG | id`, otherwise a 62-bit hash of the pair. There are no free bits in the address
  (clip < piece < generator < reel), and the hash is legitimate here for the same
  reason as `content_hash`: a pure function, one code for all.
- **The salt is computed by TWO parties, and they MUST agree**: `build_reel` (the plan) and
  `gen_sources` (who raises the sources). If they diverged — an eternal miss by
  address. `gen_sources` therefore walks the TREE of instances and in addition
  enumerates every reel with template content (a reel placed nowhere is also shown in the bin and counted by the preview service).

**A side effect that is seen once.** The `Debug` of `ClipEvent` changed (a new field `overrides`), and `content_hash` is computed
from the Debug representation: all the hashes of the revisions moved ONCE, and the
sidecar previews of reels in old projects will be recomputed once on
opening. This is not a regression — the key is a function of the model, not of the file.

## Shape masks in the plan (shape-masks)

- `ClipMaskPlan::of` maps the event's masks onto the MATERIALIZED chain (the same active-slot
  counting as `materialize_lead`): the picture → an alpha point right after the leading Geometry
  node, a slot → a mix point (dry snapshot at the slot, mix after it). `LayerSrc.masks` carries them
  evaluated at the frame's material tick; kt-gpu's executor cuts the chain at their stops (`FxOp::MaskSnapshot`/`MaskMix`). A
  masked slot at index 0 is a leading stop: no decode step. Masks join `fx_hash` only when present;
  a track with masks is a track stage. Tests t1270–t1273.
- **A following wand seed takes its position from the path store** (wand-follow D3, D4; `wand_paths.rs`, the pass in
  `wand_follow.rs`): `layer_src` reads it through `PlanCtx.wand_paths` only while the store is active (an opener is
  set), and a frame whose path is not known gives the layer no picture. The plan and the pass key the same spans:
  both ask `wand_paths::material_range` and `path_key`, never a range of their own. **An offline path that builds a
  renderer calls `export::follow_wands`** after it adopts its sources (both export bodies do), or its seeds stand at
  their keys while the preview shows them following. The pass lays under its `lane`: a new caller of the laying goes
  through `WandFollow::lay_for`. The interface asks what the pass published (`mask_state`: laid, the first lost frame;
  `seed_paths` over the sources the pass opened), never a source of its own; `WandPaths::generation` moves with
  every path kept, for a reader that keeps a result made before a path was known (the effect cells). A path passes
  through its key exactly (the key's sub-pixel offset rides on every sample, found-defects 1029). **What the pass does not
  follow is decided in one place** (`look` in `wand_follow.rs`: a composition with a file inside it cannot open, a composition
  without an executor for its picture) and published with its reason (`MaskState::unfollowed`): the row greys its switch by
  it, never by a test of its own (D8.4). **A wand with a span the pass gave up** (a frame the source does not give,
  found-defects 1252) is published `MaskState::given_up`: not laid, asked no more until the build moves — the row shows no
  percentage for it and rests (found-defects 1255, t4626b). t4622–t4624b, t4629, t4626. **The pass counts its work** (design D9.10):
  a file's frame followed is one `wand_file_frames`, an instance's one `wand_reel_frames`, both with their time (`work::timed`), and
  each renderer the pass builds one `wand_builds`; the player's `engine_builds` does not count the pass's. t4812. **One tick names a
  span** (found-defects 1266, D9.11): a key is mapped by the tick the owner's plan shows at its tick of the ruler — an event's frame
  (`video::frame_tick`), a composition's instance the continuous moment of the reel (`video::inner_tick`, `clip_inner_tick`'s rule; on the
  reel's own grid when it has one). `path_key` carries the span's reference: with the key floored as an event's is, a key off the frame grid
  made two keys, the plan found no path, and the frame stayed incomplete for good — "Loading…" at rest. t4825.
- **A composition is a source** (wand-follow 2.4, D9; `design.md` D9.1–D9.3 and D9.9 "As built"): every event with a following
  wand is laid — the root's, and the clips of the compositions the root's instances show (`owners`, recursively; a composition
  placed nowhere is not walked). An event under a time-stretch effect follows its SOURCE's frames: the reader asks the path with
  the frame's own tick (`src_pts`, what `clip_frame_keys` picks), its window is the warp's span as the plan's position has it
  (`wand_paths::warped_range`: never below the file's first frame, a reversed event a frame lower, "blend" the frame after a
  position between frames — asked by the pass and the plan alike), and its path is the file's.
  An instance follows its COMPOSED picture, on the composition's own time: the pass builds the nest's sub-plan through
  `VideoRenderer::nest_plan_at` (the SAME construction as `layer_src`'s — `nest_plan` is one function; a change to the nest goes
  through it or the pass lays a path on another picture than the one the person sees), reads what it wants into a cache of its
  own (`nest_layers`, `Compose`), and takes the picture through ONE door, `VideoGpuExec::wand_picture` — kt-gpu answers with
  `resolve_plan` and the live plan's own `wand_read`. **What names a composition is published by the pass and asked of the store**
  (`WandPaths::instance(content)`: `Followed { ident, analysis }` or `Unfollowed`): only the pass opens the composition's sources,
  so no reader computes the key itself; a content not in the map was not looked at, and a frame is incomplete there while one
  of its seeds follows. The key is `composition_ident` — `instance_content` plus the identities of the media the composition
  reads — and nothing of the instance's timing or effects. **The keys stay on the animation ruler** (R.33): the pass (`refs_of`)
  and the reader (`own_tick`) take each key's frame as the frame the plan shows at the ruler's tick, by `clip_timeline_at`
  and `frame_tick`/`clip_frame_keys`; no host changes where it keys. **A span ends one of three ways** (`Laid`): a frame the
  source does not give marks the span's key for the build (`gave_up`), and the pass parks instead of asking again
  (found-defects 1252); a new build clears the set. **The count that says done comes last, in the pass's laying** (`run`): a span's last frame is counted after its
  path is in the store, and the count that completes a laying is said after a fresh look published the rows' states (found-defects
  1254) — a test that waits for the pass's `progress()` may read the store and `mask_state` at once. An export's `lay_for` keeps
  its own order: it publishes before it lays and says its count after each put, with no look after — its rows say laid from the
  pass's next look, which it wakes; a reader of the export's count waits for that look before it reads `mask_state` (the review of
  2.4, `docs/reviews/wand-follow-s3b.md`, A1). Two events of one file hold one span of each per key: the look keeps the
  longer. The executor is a giver (`Config::executor`, kt-gpu's `wand_engine`), asked by a look that has a composition's span
  to lay and by nothing else. t4627 (composes: needs a device), t4628, t4635, t4636, t4629, t4807, t4808 (`wand_paths.rs`).

## One build per project version, shared (edit-without-rebuild)

- **Nobody builds a renderer but the player's `engine-build` thread** (`builds.rs`). `set_project`
  stores an `Arc<Project>` and wakes it; it builds the NEWEST want once (generator sources first, then
  the audio and the video renderer, in one revisions scope) and publishes a `Built`. The render
  thread swaps to it (`sync_fx_since`), prefetch and the probe read it, the composer composes with
  `Builds::wait_current` — the compose thread waits for the build of its state, the UI thread never
  does. A new consumer reads `Builds::latest()`; it does not build. `incremental::RENDERER_BUILDS`
  (t2000) counts every renderer built in the process.
- **The UI thread builds nothing** (t2001): a meter reading, a region change, the grid and coverage
  questions read the last published build. A UI reader of the renderer that caches by revision also
  keys by `Player::built_seq` — the build lands after its edit. `Player::new` builds the opening on
  the caller's thread (offline callers: kt-cli, tests); `Player::new_deferred` (the editor) publishes an
  empty project of the same settings and hands the project to `engine-build` as version 1 — the render
  thread reads that want at its start (`wanted` from `want_seq`, t2331). **A version asked on a pause
  holds the next start however late the render thread notices it** (`asked_on_pause`, t2339): deciding
  it by `is_playing()` at the notice played the stand-in or the former version under load.
- **A loop region change is not an edit** (t2002): the head is pinned with the published renderer,
  and again by the builder when a version lands.
- **`AudioRenderer` is shared across threads**: no render-time `Cell` in it. A value computed at the
  first render goes in a `OnceLock`; a state of one render call goes in a thread-local keyed by the
  renderer (`LOOP_REGION`), never in the renderer.
- **The per-event memo is keyed by everything an event is derived from** (`incremental.rs`, t2003,
  t2004): the model event's Debug text plus every context value the builder passes in (the source
  address, the track level, the instance; for a layer the source facts, `LeadCtx`, the cameras, the
  raster, the frame rate). A builder that starts reading a new input for an event puts it into the
  key, or an incremental build differs from a fresh one — t2004 compares their whole state text.
- **An event's own part of that key is `cell.fp()`** (shared-events D3): the builders walk `effective.cells()`; a
  reel's own part of its revision is memoized while its vectors are the same cells (`incremental::reel_part`, t3371).
  A builder that hashes `&ClipEvent` again hashes the whole project per edit. `kt-cli edit-cost` prints the copies
  and fingerprints of each edit (t3374).
- **A reel instance is resolved once per build**: builders call `incremental::resolve`, never
  `Project::resolve_reel` (t2005, `Cost::ReelResolve`).
- Generator sources are raised by the builder under `MediaParts::gen_lock` from the newest project; a
  value edit (`update_gen`) replaces the stored project under the same lock.
- `set_project` bumps `Work::ProjectSwap`; a build bumps `Work::EngineBuild` by two (an audio and a video
  renderer). `kt-cli edit-cost` measures an edit, a 60 Hz drag and region changes.

## What a project reaches is warmed (pipeline-prewarm)

`prewarm::effect_ids` walks clips, tracks, morpher patches and compositions (tags are `&'static str`: no
allocation per element). The player hands the set to `VideoGpuExec::prewarm` and `prewarm::compute` when
it changes (`set_project`), when an executor arrives (`set_video_gpu`, the slow-chain setter); an edit that
keeps the set asks nothing (t2127). The export prewarms its devices and waits (`settle_prewarm`).

## A frame costs its events, an edit its index (frame-work-by-edit)

- **A per-frame question asks the renderer's `LayerIndex`** (`VideoRenderer::active(t)`, `index.over`):
  the events active at a tick, ascending — the list's (composite) order, so iterating it is the old
  `clips.iter().filter(active_at)`. A new per-frame walk of `self.clips` is the defect this closed
  (t2660, t2661, t2662). A track stage carries its own range, index, revision and masks; a reel's
  sub-plan its renderer's index.
- **A layer's chain in a plan is a `LayerChain`**: `Borrowed` without live curves, `Shared` from the
  layer's `ChainMemo` (last four material ticks) with them, `Owned` once a plan changed it. Change it
  with `to_mut` (it counts `ChainClone`). t2666.
- **Carriers' curves are compiled** (`RowCurves` in `TransAnim`, the renderer's `cam_rows`; masks in
  `ClipMaskPlan`'s `MasksPlan`): a frame sets no parameter by name (t2667).
- **`update_gen` touches its own address only**: the other addresses go to the builder thread through
  `Builds::want_gen_resync` (with the reel sources to stale); nothing resolves a reel on the calling
  thread (t2669).
- **Builders run under `kt_model::with_sequence_index`**: a new entry that builds (a renderer, the
  generator list) wraps itself the same way, or every `project.sequence(id)` scans the reels.

## Effect graphs (fx-graph-dag)

- `VideoClip.fx_in` is the ACTIVE chain's wiring with the lead materialized (`materialize_lead` →
  `fx_graph::insert_lead`); `LayerSrc.fx_in` hands it to the executor; `fx_hash` mixes it in only
  when present (a line's keys stay).
- **A layer reads by its TRUNK**: the warp (`clip_warp_of`), the stream stage and the decode step
  (`clip_head_zoom`'s `trunk`) are those of the slots before the first branch. A time kind in an arm
  is a read of its own (design D2) — until that stage lands it is transparent in the arm.
- Tests t3201, t3202, t3204, t3208 (`tests/fx_graph_render.rs`).
- **The sound runs the graph too** (v2c): `AudioClip.fx` is the MAIN chain of `kt_fx::sound_split`
  (placeholders where a read or nothing runs), `graph` its wiring, `reads` the sound reads — each a
  line with its own curves, address map and source window. `FxStateStore` keeps a processor per
  read (`sync_reads`, reset and retained with the event); `render_fx_clip` feeds them through
  `EventFeed`, and `wanted_audio_bursts_for` asks every read's window by the SAME window function
  (`AudioClip::chains`) — a read the prefetch does not ask is an endless miss (item 13). A reel
  instance opens no read; an event with reads is never a run predecessor (several streams).
  `tail_frames`/`lookahead_frames` of a clip cover its reads. A track stage carries its graph.
  Tests t3212, t3216, t3217, t3229 (`tests/audio_graph.rs`).

- **What walks, sizes or counts stream stages goes over `streams_of(clip)`** (fx-graph-dag D2, t3228): a
  layer's own stage and its reads'. A read is linked (`link_stages`) and masked (`ClipMaskPlan::of_line`)
  as the event whose chain is its line; the layer's own program drops the masks of the slots its reads run.- **The program stage stands at the OUTPUT, after the kept mix** (loudness-norms D3, `program.rs`): its
  gain never enters `scene_hash`, a change of it drops no kept burst (t4202). It is fed the mix
  `LOOKAHEAD` frames ahead (`PlayStage::lead`), primed after every reset of the render head; a new reset
  of `render_head` in `audio_render_loop` resets it too. `render_raw_audio_range` takes it as an argument:
  only an export gives the document's. A reel has none (`reel_document`, `reel_as_root` clear it).
  `program::sound` is what is heard, not a revision; the builder counts it only where a stage exists.
- **The live loudness meter is the render thread's** (program-loudness-levels D1, `program::LiveMeters`): fed by a
  forward play only, the mix before the stage and the output after it, up to the project's end (a loop region: all
  of it); it allocates nothing warm (`kt_fx::audio::loudness::LiveMeter` drains the pass meter's blocks into fixed
  histograms) and publishes to `Player::live` under `try_lock` once a step's worth was measured — at rest nothing
  feeds it and nothing is published (t4500). Every reset of the render head restarts it (`restart`), a seek while
  playing marks the play's record `sought`; a new reset point does the same. `Player::reset_live` is the panel's Reset.
- **A device encoder's frames go by its own surfaces** (export-into-surface, `surface.rs`): `surface::open` opens the
  writer and asks the conditions (one Vulkan card that is the encoder's, the trial in a throwaway process, the proof read
  back by the driver); `Run` carries the way through an export, `Way::target` imports a surface once. The export's counting
  stays one line of `write_all`; a surface takes no frame of the worker's pool; what is composed again goes into the SAME
  surface by `draw_again`, never through the ring. With no surface to have and every frame written, the frame goes by
  upload (the encoder keeps them all until it gets one more): never wait there. The compose thread collects what is in
  flight on every exit, and the imports drop before the encoder. The prerender opens its segment before a moment composes
  (the surface is the segment's), with the process's verdict (`Ask::Once`); an export asks again. t4127–t4133.
