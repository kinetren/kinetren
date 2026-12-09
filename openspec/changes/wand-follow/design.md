# Design: wand-follow

> DESIGN ONLY, revision 1 (2026-12-05), base orch `bca9f4ce`. The owner's H23; note F-MSK-010.

## Context

- **The wand** (`magic-wand-mask`):
  - `MaskShape::Wand { seeds, tol, range, space, fill }` and `Seed { id, x, y, sub }`, normalized to the owner's
    reference frame (`src/libs/kt-model/src/mask.rs`). Seeds are rows `s<id>.x/.y` with keys, formulas and links.
  - Contours per frame: `kt_fx::wand::contours`, at the analysis size ≤ 960 px wide, through the byte-bounded memo.
  - The picture: an event's decoded frame (`layer_src`), or a track's or composition's sub-composite read back on a
    memo miss (`wand_read`).
- **The matcher** of `point-tracker` D3 (not built): ZNCC of a feature template over a search box on a 3-level integer
  luma pyramid, sub-pixel by a parabola, confidence = peak × 100, template adaptation above 90.
- **The persistent cache**: content-keyed entries with a disk tier, at-rest work, bounded by bytes.
- **The scheduler**: `Background` jobs, cancelled by generation. Background work waits while playing (the stage-25
  rule), and since kkt-26.12.05 that wait must be said.

## D1. What follows: the seed, carried by its region's box

For a seed s with its position p0 at a reference frame f0 (where it was put, or one of its keys):

1. **The template is the seed's region box.** It is the bounding box of the region this seed alone gives at f0 (the
   wand's own fill), grown by 8 analysis px so that the outline against the surroundings is inside it. It is clamped
   to 24..256 px a side, centred on p0 when the region is larger. A flat region has no texture of its own; its edge
   does (F-MSK-010, trick 3).
   **S1, measured (2026-12-08):** the template counts only the region dilated by 2 analysis px (`RING`), not the whole
   grown box: a moving object's surroundings do not move with it. On t4620's textured wall a red disc's confidence
   stood at 66–75 with the whole box counted and 71–81 with the ring; positions were right in both. A flat region's
   score comes from its outline, which meets another patch of the background every frame, so a followed region does
   not reach the matcher's 90 on textured ground: 90 stays the bar of template ADAPTATION, and the scenario's measure is
   "never lost" (each step ≥ 50) plus the region on the object within one analysis pixel. The matcher keeps its
   unmasked form for point-tracker (`Template::new`); the wand builds `Template::masked`.
2. **One step f → f±1**: the search box is the template box moved by the last displacement (constant velocity) and
   grown by `max(16, 0.5 × box side)` px. ZNCC goes coarse to fine on a pyramid (D3 of `point-tracker`, shared
   code). The seed moves by the box's displacement.
   **The plane is the closeness to the reference colour, not luma (S3, 2026-12-08):** `255 − dist(pixel, reference)`
   in the wand's own space and distance. The wand takes its region by that colour, so the object is the bright side of
   this plane for as long as the wand holds it. On luma, a red disc on a grey wall of its own brightness (luma 87 on
   80–143) left the template the wall's texture, and t4622's backward span was lost at frame 15. The mean of the two
   planes was tried and dropped: on a disc that darkens as it moves its luma contrast grows while its closeness falls,
   and the sum crossed zero (t4620b lost at frame 27).
   **The seed rides its region (S3):** at each re-cut (below) the seed goes back to its place in the region's bounding
   box, kept as fractions of the box's sides from f0, when that pixel is of the reference colour. Summing the integer
   matches lagged a sub-pixel motion a little each frame (3.00 px a frame against a disc's 3.39), and the seed walked
   off the disc within 46 frames (t4622).
   **Adaptation (spec-engine's F1 on S1, 2026-12-08):** not point-tracker's absolute 90 and its 7/8 blend. When the
   seed was found by colour (3) and the step's confidence is at least `max(60, first step's − 10)`, the template is CUT
   AGAIN from the region the reference colour takes at the found seed: its box and its ring at the object's size and
   light now. The region comes from the colour, not from the old template, so the re-cut does not drift with the match.
   Measured on t4620b (a disc that moves, grows 30 % and darkens 20 % over 60 frames, on luma): the absolute 90 never
   adapted and lost it at frame 23; the relative bar with the 7/8 blend stopped adapting once confidence slid 10 below
   the first step and lost it at frame 44 (a blend keeps the reference's size); the re-cut held it at 74–88 to the end.
   On the colour plane (S3) the 30 % disc is held by either bar, so t4620b grows it by 80 %: the absolute bar loses it
   at frame 13, the relative re-cut holds it at 85–90.
3. **Found again by colour.** Inside the moved box, the seed snaps to the nearest pixel (a spiral from the carried
   point, radius 8 analysis px) whose distance to the REFERENCE colour is within `tol`. The reference colour is the
   3×3 mean at p0 on f0, in the wand's colour space. With no such pixel, the carried point stands.
4. **Lost**: confidence < 50, or no pixel within `tol` for 3 frames running. The seed holds its last good position
   from there to the span's end, and the span is marked lost at that frame (D5).

The region drawn at each frame is still `contours(picture at f, seeds at f)`. Only the seed positions come from the
path; the colour that grows the region is read at the seed on that frame, as today. So a change of light moves with
it, as the wand promised.

## D2. Reference frames and spans

- A seed's keys on `s<id>.x/.y` are its reference frames. With no key, the reference frame is the frame where it was
  put: the event's material tick, stored as one key at creation (the creation gesture writes it, rule 25).
- The path of a seed is laid per SPAN between neighbouring keys:
  - forward from each key to the midpoint of the gap to the next key;
  - backward from each key to the midpoint of the gap to the previous one;
  - before the first key backward to the event's material start, after the last key forward to its end.
  At a midpoint, the two sides meet with no blend.
- A key changed re-lays only its two half-spans. A seed added re-lays only itself.
- A formula or a link on a seed row: that seed does not follow (its value is the person's rule), and the row shows
  "follows its formula".

## D3. The path is a cache

- **Key**: the media identity at the analysis decode size (the leaf the wand reads), or the sub-plan key for a track
  or composition (`plan_key`), plus the seed's reference key (tick, x, y), the tolerance, the space, the half-span's
  direction and `FOLLOW_REV` — NOT its end tick (S3, 2026-12-08): a follow from one reference is the same samples however
  far it goes, so the store keeps the longest path of a key and a span is known when that path reaches its length. With
  the end in the key, a key added at frame 50 cut frame 30's forward span shorter, changed its key and read frames 30–40
  again, against "frames 0–39 come from the cache". It holds nothing that does not determine the result (the owner's cache
  rule).
- **Value**: per material frame, (x, y, conf) as three f64 and the lost flag, 25 bytes: the disk entry holds the very
  numbers the memory holds, so a restored path is the laid one to the bit (t4622b). A 10-minute event at 30 fps is
  450 KB per seed and span.
- **Tiers**: the in-memory memo, bounded by bytes on the ledger (`Tenant::Contours`'s neighbour, a tenant `WandPaths`),
  and a disk tier in the persistent cache: the folder's `Paths` tenant (appended to the tenants, so the trace's numbers
  stay), one entry `paths/<key>.wp` per half-span, written whole after the span is laid and read before one is laid
  (S3). The path survives a restart; that is the point of the cache, and the owner
  asked why a cache was empty after a restart (`kkt-26.12.05` line 12).
- **Determinism** (invariant 11, relaxed levels): the same frames and inputs give the same path on one machine and
  within 0.01 analysis px across machines. The path cache is invisible to that: with or without it, the same numbers.

## D4. The pass

- **The job**: `Background` class, its own offline source of the event's media at the analysis decode size (invariant
  5: not shared, no tempo promised, finite and cancellable).
  The engine core opens no file (no FFmpeg there): the host hands the player an OPENER with the cache folder
  (`wand_follow::Config { open, root }`, as `copies::Config` hands its maker), and a test hands a synthetic one. The
  path's key takes the opened source's `identity()`; a source with no durable identity follows only in memory (its
  paths are never written to disk, as its frames are not). It reads forward spans forward and backward spans in
  GOP-sized blocks read backward (`point-tracker` D3's rule).
  - For a track or composition, each frame's sub-composite is composed and read back once by the offline executor; that
    costs a readback per frame of the pass, once per edit.
- **When it runs**: after a seed is put, moved, keyed or its tolerance edited — every published build wakes it. It is
  never started by a scrub or a frame request. A newer build stops a span between frames only when that build no
  longer wants the span's key (spec-engine's F2 on S3): an edit elsewhere in the project lets a long span go on, so a
  ten-minute event is not restarted at every edit.
- **While playing it runs** (spec-engine's F1 on S3, reversing S3's first form, which waited for the pause): a path is
  a cache, and with the plan starving an unknown path a seed put while a region loop plays would have held the loop
  under Loading for the whole play — the owner's rule of 2026-12-06, "иначе оно в регион-лупе вообще никогда не
  построит кеш пока пользователь не остановится". The thread lowers itself (`prio::Want::Background`; the decoders it
  opens are its own and inherit it), and the spans the loop region shows go first, then the ones nearest the playhead,
  so the loop's frames are laid in the play's first seconds. It yields to the play by its priority; the pressure vote
  of `background-during-play` (PRESSED) is its yield once that change lands, and the row says "paused" only then
  (that change's D3, as for the analysis bar). The row and the status line say its progress ("Following… N %"): the
  H29 class, a wait is said (`kkt-26.12.05` line 30).
- **Order and coverage** (invariant 4): a frame whose seed path is not known is not complete: the plan gives the masked
  layer no picture (`LayerInput::Frame(None)`), so the preview holds its last picture under Loading
  (no-partial-picture: a region drawn from the nearest known position would be a picture of another moment, shown as
  complete). The coverage bars show it cold. With no opener (`Config` unset: the CLI, most tests) the store is not
  active and the seeds stand at their keys, never a starve. The
  export lays what its range lacks before its first frame (S3): the host hands the player's follow in
  `ExportBackends::wand`, and both export bodies (serial and pipelined) call `export::follow_wands` right after their
  renderer adopts its sources — the pass's own body (`WandFollow::lay_for`) on the export's thread, then the store
  handed to the renderer. The product export reports it as `ExportPhase::Follow` with its counts, and the window writes
  "Magic wand: tracking its region: N %" (the tool's own name first: spec-features' A2; S4's switch uses the same
  word), the remaining time counted from the video phase's start (A1). The pass's `lane` keeps the player's thread and an export from laying one span twice: the
  thread only tries it and parks, and the export wakes it when done. With no follow (the CLI, tests) nothing is laid
  and nothing read: the seeds stand at their keys, as in a preview with no opener.
- **At rest**: a known path costs a binary search per seed per frame; nothing runs (invariant 12).
- **Every offline path that builds a renderer, walked (spec-engine's N1 on S3).** A path that neither lays nor reads the
  store puts the seeds at their keys and its picture differs from the preview's. Until S4 hands kt-app's opener, no
  store is active and every path below shows the keys; from S4:
  - **Export and render, and "Save frame as image"** (`export_mp4_with_backends`; Save frame renders its one frame
    through the render dialog's export): the host hands `ExportBackends::wand`, and the export lays first (above).
  - **The poster at a save or close** (kt-app `reel_preview::render_poster`, an offline renderer): reads the player's
    store (`set_wand_paths`) and lays nothing. An unknown path is an incomplete frame, and an incomplete poster is not
    kept (catch-up-shows-loading D6): the previous poster stays, as when the device warms.
  - **The kept-picture reader** (`poster_picture_reader`, the display memo's kept composites): builds no renderer; a kept
    composite was composed with the followed seeds, or was never kept.
  - **The effect picker's cells** (kt-app `fx_thumbs.rs`'s cell renderer over the event's frame): reads the player's
    store, lays nothing; an unknown path gives the cell the built-in sample, as a frame it cannot have.
  - **The reel strip and a composition's offline previews** (`reel_preview`'s strip jobs): S3b (2.4) — a reel's seeds
    stand at their keys until a sub-plan reads the store.
  - **kt-cli**: `export`/`render` and `preview`/`pause-scan` hand the CLI's opener (`kt_media::factory`), as the app
    does, so the file a CLI writes equals the app's (invariant 7); the cost tools (`probe`, `framecost`, `gpushare`,
    `editcost`, `streamcost`) measure builds and plans, and their seeds stand at their keys by design — so their numbers
    leave out the cost of following, and a measure of a project with following wands is not the whole cost
    (spec-engine's note on 6ca17aee).
  - Tests and offline tools with no follow: the keys, as a preview with no opener.

## D5. The interface

- **Nothing new to do by default**: a seed follows (rule 4, rule 27). The mask row gets one switch, "Track its
  region" (spec-features' A2: the render window's phase says "Magic wand: tracking its region", one word for one
  thing), on, beside "every matching pixel". Off writes `follow: false` on every seed of that wand (one step); the
  seeds then stand as keyed. On again keys a seed with no key at the cursor (the switch is the person's gesture, rule
  25). A track's wand row has no switch: D8 decides that a track's wand stays static, and its hover says why.
- **Where the row reads it** (S4 3.1): the pass publishes a state per wand (`WandFollow::mask_state`, keyed by the
  event, the list — the picture's or a slot's — and the mask): `laid` when every span of its seeds is known,
  `lost_at` the earliest timeline frame where a span is lost, each span walked from its key (the onset, not the
  first frame of a lost run: a backward span lost at frame 15 is lost from 15 down to 0, and the row says 15). It is
  computed on the pass's thread after each look and each pass, from the sources the pass opened; the interface opens
  nothing. The percentage is the pass's `Progress`, shown only while the wand is not laid, and the row is drawn again
  four times a second only then (root rule 12).
- **The overlay puts a following seed on its path** at the frame on screen: its handle, its region's outline (the
  contour memo is keyed by the seed positions the plan used) and a drag's start. A drag writes a key for the moved
  seed only: before `write_gesture` every other seed still on its path goes back to its keyed value, or each seed's
  followed position would differ from its curve and be keyed too. The paths come from `WandFollow::seed_paths`, asked
  once per model revision and store generation (`KtApp::wand_paths_of`), never per frame.
- **A path passes through its key exactly** (found in t4625): the follow stands on analysis pixels, and its first
  sample is the centre of the pixel the key falls in, up to half an analysis pixel off (7 screen px at the harness's
  preview). The pass adds the key's offset from that sample to every sample of the span, so the handle stays where
  the person put it; `FOLLOW_REV` 2 lays every stored path again.
- **The effect cells** (spec-engine's note on 3.0): a scene cell whose frame waits for a path is incomplete and is not
  asked again under its key. The key takes the path store's generation (`WandPaths::generation`, moved by every path
  kept), so a cell is asked again once a path lands. The generation moves only where wands follow; a per-cell bit of
  "its seeds' paths are known at its frame" would need the cell's path keys (the sources' identities) on the
  interface thread, and the generation is exact enough: a pass keeps a path per span, not per frame.
- **The paused preview** draws each seed's path ±1 s as a thin line. Lost frames are red, and the reference frames are
  dots; this is one mesh per revision (rule 12 of the root: no allocation in draw paths).
- **Correcting** is the existing seed drag: at a frame it writes a key there (a reference frame), and the pass
  re-lays the neighbouring half-spans. Backspace on a seed key removes that key.
- **Progress and loss** stand in the row: "Following… 40 %" ("paused" only under the play's pressure vote, D4), "lost at 00:12:05" in the error
  style (rule 16). A click on the time goes there.
- **Hints** go to the status line (rule 10).

## D8. Where a wand follows: every event, never a track (2026-12-09, the orchestrator's 3.2 question)

The question: S4 3.1 gave a track's wand no switch because a track's masks are static. Task 2.4 (S3b) still said "a
track's and a composition's wand follow". One of them is wrong.

The owner's rules that decide it:
- H23 (kkt-26.12.05 line 27): "нормальный magic wand который работает в реальном времени… ты пользователю предлагаешь
  каждый кадр выделять?" — a region that moves is followed, not re-picked per frame.
- No option keyed to one event kind (2026-11-29).
- Design for the simplest use.
- A problem is a class (2026-11-07).

**The decision.**

1. **A wand follows wherever its masks have time: on every event, of every kind.** That covers a file's event, a
   generator's or title's event, a composition instance, an effect slot's list, and an event under a time-warping
   effect. The follow reads the picture the wand masks:
   - **One file's frames, in material order** (a file, a generator, a title: a source the opener opens): that source
     at the analysis size, as built (D4).
   - **A composed picture** (a composition instance; an event whose effect chain warps time): the event's own output
     at the timeline frames. D4's sub-composite of that event alone is composed by the offline executor and read back
     once per frame of the pass, and the path is kept per timeline frame. The key takes `plan_key` in place of the
     media identity (D3).

   This is task 2.4. It replaces "a track's" with "an event under a time-warping effect", because `for_spans` skips
   both of those owners today.
2. **A track's wand stays static, like every track mask.** The reason is not the wand:
   - A track has no time domain for masks: a track mask can hold no key, whatever its shape (`automation` design:
     "Track masks stay static (the track has no time domain yet)", validated by `project-format`'s "a curve on a track
     mask" refusal).
   - A follow needs a reference frame, which is a key.
   - Making one shape of a track's masks keyed would be the narrowing the owner forbids, from the other side.
   - The day track masks gain a time domain, every shape gains keys at once, and the wand follows there by this same
     design, with no second mechanism.
3. **The simplest use of a track's wand** is one colour picked across every event of the track: a backdrop, a sky, a
   screen. That use is better static, since a followed seed would be lost at the first cut where the track's picture
   changes shots.

   A moving region over several layers is made by putting them in a composition and the wand on its instance. That is
   AE's precompose and Resolve's compound clip, and by point 1 the instance follows through the composed picture.
4. **It says why, before anyone looks for the switch** (rules 33, 34).
   - The track's wand row carries no switch. The hover of its kind names it: "A track's masks stand still: this colour
     is picked on every event of the track. To track a moving object, make the wand on the event, or put the track in
     a composition and make it on the instance."
   - The hover goes to the status line (rule 10). No new line is added (rule 13).
   - This is one catalog key ×5, and t4625's track case reads it.
5. **No switch says "on" where nothing follows** (rule 33; spec-features' B1 on 3a94fdaa).
   - Until 2.4 lands, a composition instance's wand and a time-warped event's wand show "Track its region" ticked,
     while the pass skips them (`for_spans`: no `Source::File`, or `warps_time`).
   - The pass publishes such a wand's state as `unfollowed` with its reason.
   - The row then shows the switch greyed, with the reason in its hover ("follows once composed pictures are tracked")
     until 2.4. After 2.4 nothing is left unfollowed, and the state is kept for a future owner that cannot follow.
   - This is part of 3.1 and must land before 3.1 merges.

**Class walk** — "a mask that should move with the picture but has no time of its own":

| Place | Today | Decision |
|---|---|---|
| an event's picture and slot wands | follow (file, generator, title) | unchanged |
| a composition instance's wand | the switch is on, nothing follows | 2.4: the composed picture; until then greyed with its reason (5) |
| an event under a time-warping effect | the switch is on, nothing follows | 2.4: the event's output at timeline frames; until then greyed (5) |
| a track's wand | static, no switch, nothing said | static with the hover (4); follows when track masks gain time, every shape at once |
| a track's rectangle, ellipse or path mask | static | unchanged; the same future change |
| a reel's track inside a composition | a track: static | as a track; the instance on the parent timeline follows (1) |
| the point tracker (designed) | writes samples to a property, an event's | an event's, as here; a track has no property with time either |

**Rejected.**
- **A track's wand following through the track's composite, writing keys as on an event** (the orchestrator's first
  option). The keys would be a track mask's keys, which the model refuses for every shape. Admitting them for the wand
  alone is a kind-keyed exception. The composite of a track crosses cuts, so a seed is lost at the first one. And the
  "one colour across the track" use loses its stability.
- **A track's wand following within each event's span of the track.** That is the event's wand put on the wrong owner:
  it has two owners for one region and no place to key per event.

## D6. Format

`Seed.follow: bool`, `#[serde(default = true)]`, written only when false; the file version by content (the next free
one at the merge): 19 on this branch (`PROJECT_FILE_VERSION_WAND_FOLLOW`, after save-frame's 18), moved up if another
change takes 19 first. The creation key is `Mask::key_new_seed`, called by the gesture that puts the seed. OTIO: in the mask's `metadata["kt"]` with the wand; the "What OTIO export loses" row of the wand
gains "and whether its seeds follow".

## D7. Class walk — "a per-frame result that depends on the frames before it"

| Place | Today | Here |
|---|---|---|
| a stream stage (Datamosh) | history walked by the prefetch, the frame incomplete until walked, export pre-rolls | the same pattern for the path |
| `point-tracker` (designed) | samples in the MODEL, one undo step per run, manual samples are the person's | different on purpose: here the person's data are the seed keys, and the path is derived from them, so it is a cache |
| picture-check frozen detection | sequential, inside the render | unchanged |
| loudness analysis | a background job | the "progress said" class applies to it too, and H29 is its own row |
| the wand's contour memo | per frame, no history | unchanged; it keys by the seed positions the path gives |

## Rejected

- **Tracking the seed's own patch**: a seed in a flat area has no texture, and ZNCC finds nothing (F-MSK-010 trick 3).
- **Propagating the previous frame's REGION as the next frame's mask**: it drifts and accumulates error, and the
  per-frame region from the frame itself is what the wand promised to keep exact.
- **Samples in the model** (as `point-tracker`): an automatic pass would write undo steps nobody made; the path is
  derived.
- **A neural object mask**: not now, by the owner's A20 ("позже сеть").
- **Following only on a button**: the owner asked for the automatic mode; following is the default.
