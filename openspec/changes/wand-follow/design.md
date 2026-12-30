# Design: wand-follow

> DESIGN ONLY, revision 1 (2026-12-05), base orch `bca9f4ce`. The owner's H23; note F-MSK-010.
> Revision 2 (2026-12-17): D3, D4 and D8 corrected and D9 added for S3b (2.4), after the reviewer's three answers
> (`docs/reviews/wand-follow-s4-3.2-design.md` on `claude/spec-review-r62`, d0caf95c).
> Revision 3 (2026-12-22): D10 added — what the person sees of a wand's state, where it stands and for how long (the
> owner's C33, kkt-26.12.20 line 33); D5, D8.4, D8.5, D9.4 and D9.9 revised by it. Documents only: nothing of D10 is built.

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

- **Key**: the media identity at the analysis decode size (the leaf the wand reads); for a composition instance, the
  composition's identity stands in its place — `instance_content` plus the identities of the media the composition
  reads, and nothing of the instance's timing (D9.2; not kt-gpu's `plan_key`: corrected 2026-12-17) — plus the seed's
  reference key (tick, x, y), the tolerance, the space, the half-span's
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
  (`wand_follow::Config { open, root, compose }`, as `copies::Config` hands its maker — the third is the executor that
  composes a composition's picture, D9.1), and a test hands a synthetic one. The
  path's key takes the opened source's `identity()`; a source with no durable identity follows only in memory (its
  paths are never written to disk, as its frames are not). It reads forward spans forward and backward spans in
  GOP-sized blocks read backward (`point-tracker` D3's rule).
  - For a composition instance, the instance's picture is composed and read back once per frame of the pass by the
    pass's own engine, through the live plan's own door (D9.1); that costs a composite and a readback per frame, once
    per edit. A track's wand never follows (D8.2); an event under a time-stretch effect reads its file's frames at the
    time the effect maps each frame to (D9.3).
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
  complete). The coverage bars show it cold. With no opener (`Config` unset: a test that hands none) the store is not
  active and the seeds stand at their keys, never a starve. The
  export lays what its range lacks before its first frame (S3): the host hands the player's follow in
  `ExportBackends::wand`, and both export bodies (serial and pipelined) call `export::follow_wands` right after their
  renderer adopts its sources — the pass's own body (`WandFollow::lay_for`) on the export's thread, then the store
  handed to the renderer. The product export reports it as `ExportPhase::Follow` with its counts, and the window writes
  "Magic wand: tracking its region: N %" (the tool's own name first: spec-features' A2; S4's switch uses the same
  word), the remaining time counted from the video phase's start (A1). The pass's `lane` keeps the player's thread and an export from laying one span twice: the
  thread only tries it and parks, and the export wakes it when done. With no follow (a test that hands none) nothing
  is laid and nothing read: the seeds stand at their keys, as in a preview with no opener.
- **At rest**: a known path costs a binary search per seed per frame; nothing runs (invariant 12).
- **Every offline path that builds a renderer, walked (spec-engine's N1 on S3).** A path that neither lays nor reads the
  store puts the seeds at their keys and its picture differs from the preview's. Until S4 hands kt-app's opener, no
  store is active and every path below shows the keys; from S4:
  - **Export and render, and "Save frame as image"** (`export_mp4_with_backends`; Save frame renders its one frame
    through the render dialog's export): the host hands `ExportBackends::wand`, and the export lays first (above).
  - **The poster at a save or close** (kt-app `reel_preview::render_poster`, an offline renderer): reads the player's
    store (`set_wand_paths`) and lays nothing. An unknown path is an incomplete frame, and an incomplete poster is not
    kept (catch-up-shows-loading D6): the previous poster stays, as when the device warms.
  - **The welcome screen's posters** (kt-app `welcome.rs:1076`): a poster, as above.
  - **The kept-picture reader** (`poster_picture_reader`, the display memo's kept composites): builds no renderer; a kept
    composite was composed with the followed seeds, or was never kept.
  - **The effect picker's cells** (kt-app `fx_thumbs.rs`'s cell renderer over the event's frame): reads the player's
    store, lays nothing; an unknown path gives the cell the built-in sample, as a frame it cannot have.
  - **The effect editor's preview** (`fx_editor.rs:451`), **the key analysis window** (`key_analyze.rs:210`), **the
    morpher editor's preview** (`morpher_editor.rs:335`) and **the transition editor's preview**
    (`transition_editor.rs:137`): each fills a `fx_thumbs::Scene` with the player's store and lays nothing — four
    readers added after this walk of S3 and named by the review of 2026-12-17 (D9.5). An unknown path is an incomplete
    frame.
  - **The mask overlay's paused path** (`maskctl.rs:409–426`, `wand_paths_of`): reads paths (`seed_paths`), never per
    frame; lays nothing.
  - **The reel strip and a composition's offline previews** (`reel_preview`'s strip jobs): S3b (2.4) — a reel's seeds
    stand at their keys until a sub-plan reads the store (D9.1: with 2.4 the sub-plan reads it, and the pass walks the
    composition's own clips).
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
  **Revision 3 (D10):** the switch is on a track's row too, greyed, and the row's reserved place carries a standing line, "Stands still".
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
  interface thread, and the generation is exact enough: a pass keeps a path per span, not a frame. As built (3.2): the
  generation is in a cell's key only when the project holds a following wand (`Project::follows_a_wand`) — a cell's frame
  is a composite of its track's stack, so which wands it reads is the plan's walk and the scope is the project, not the
  event (spec-features' A3 on 3.1; the rest of it is found-defects 1257); in a project with no following wand no cell is
  asked again for a path. The last answer is kept WITH the project it was asked of and compared by identity, never by an
  address (found-defects 1258).
- **The paused preview** draws each seed's path ±1 s as a thin line. Lost frames are red, and the reference frames are
  dots; this is one mesh per revision (rule 12 of the root: no allocation in draw paths). The paths' shapes are built
  once per model revision, store generation, frame and view (`wand_path_drawn`, 3.2) — before, on every repaint of the
  overlay (spec-features' A1 on 3.1); a memo per wand, a few kept. At each draw egui takes the shapes by value, so they are
  cloned then: "no allocation in the draw paths" holds for the building alone (found-defects 1259; the row also lays out its two
  longest strings each time it is drawn — none of it at rest, t4626).
- **Correcting** is the existing seed drag: at a frame it writes a key there (a reference frame), and the pass
  re-lays the neighbouring half-spans. Backspace on a seed key removes that key.
- **Progress and loss** stand in the row: "Following… 40 %" ("paused" only under the play's pressure vote, D4), "lost at 00:12:05" in the error
  style (rule 16). A click on the time goes there.
  **Revision 3 (D10; reason: the owner's C33):** the row is one of the places, not the only one. What to do about a loss, why a
  wand is not followed and where a span stopped STAND on the picture's corner line — the row's reserved place names the state — and
  are no longer the hover's alone; a frame that waits for a path says what it waits for where Loading is written. D10 has the places,
  the states and how long each stands.
- **Hints** go to the status line (rule 10). Since revision 3 a hover repeats words that already stand and is never the only place
  of a cause (D10).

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
   - **A composed picture** (a composition instance): the instance's own output at each frame of the instance's OWN
     time — the animation axis, the tick the reader already asks with. The sub-plan of the composition is composed and
     read back once per frame of the pass by the pass's own engine, through the live plan's own door; the key takes the
     composition's identity in the place of the media identity (D3, D9.1, D9.2).
   - **An event under a time-stretch effect**: its SOURCE's frames, at the time the effect maps each frame to — the
     file's path, nothing new in the key (D9.3).

   This is task 2.4. The first form of this decision (2026-12-09) promised the composed output to both owners, a path
   per timeline frame and kt-gpu's `plan_key` for the key; the reviewer's three answers of 2026-12-17 corrected each
   (D9). One idea carries them: a composition is a source — its identity is its content, its frames are composed
   instead of decoded, and everything else stays as for a file.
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
   **Revision 3 (D10; reason: the owner's C33 — a state is shown where the person looks, for as long as it stands).** The switch
   IS on the row, greyed, and the row's reserved place carries a standing line — "Stands still" — so the state stands in the row, not
   in a hover alone; the whole sentence and the way out stay the hover's (D10 says why: nothing is wrong with the picture). The place
   is the one 3.2 reserved (rule 13: an already occupied spot). One new catalog key ×5.
5. **No switch says "on" where nothing follows** (rule 33; spec-features' B1 on 3a94fdaa).
   - Until 2.4 lands, a composition instance's wand and a time-warped event's wand show "Track its region" ticked,
     while the pass skips them (`for_spans`: no `Source::File`, or `warps_time`).
   - The pass publishes such a wand's state as `unfollowed` with its reason.
   - The row then shows the switch greyed, with the reason in its hover ("follows once composed pictures are tracked")
     until 2.4. After 2.4 two reasons remain, and the state stays for them (D9.1): a pass with no executor to compose a
     composition's picture (a test that hands none), and a source inside a composition that the pass cannot open.
     `Unfollowed::TimeWarp` goes with D9.3; the catalogue keys of the interim reasons go or change with the code.
   - This is part of 3.1 and must land before 3.1 merges.
   **Revision 3 (D10):** the reason stands, not in the hover alone: on the picture's corner line (the whole sentence, in the error
   style), and the row's reserved place says "Not followed" in the error style; the hover keeps the sentence; the bell says it once,
   with a button that goes to the event. One new catalog key ×5; the sentences are 3.1b's.

**Class walk** — "a mask that should move with the picture but has no time of its own":

| Place | Today | Decision |
|---|---|---|
| an event's picture and slot wands | follow (file, generator, title) | unchanged |
| a composition instance's wand | the switch is on, nothing follows | 2.4: its composed picture, per frame of its own time (D9.1, D9.2); until then greyed with its reason (5) |
| an event under a time-stretch effect (Slowed, Slowed+Reverb) | the switch is on, nothing follows | 2.4: its source's frames at the mapped time — the file's path (D9.3); until then greyed (5) |
| a wand on an event INSIDE a composition, seen through its instance | stands at its keys: the sub-plan gets no paths and the pass walks the root's clips only | 2.4: the sub-plan reads the store and the pass walks the composition's clips (D9.1) |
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

## D9. S3b (2.4): a composition is a source (2026-12-17, after the reviewer's three answers)

`docs/reviews/wand-follow-s4-3.2-design.md` (`claude/spec-review-r62`, d0caf95c) answered the plan's three questions.
One idea carries them: **a composition is a source.** Its identity is its content; its frames are composed instead of
decoded; everything else — the spans, the key's shape, the reader, the warp's map — stays as for a file. D8.1's first
form differs from it in three places (a path per timeline frame; `plan_key`; the composed output for a time-warped
event); each is corrected here.

### D9.1 Which executor composes for the pass, and through which doors

- **The executor: a sibling of the offline engine of its own** — a fourth state on the offline device, beside
  `OFFLINE`, `SIDE` and `FRONT` (`src/libs/kt-gpu/src/lib.rs:198–241`): `kt_gpu::wand_engine()`, the offline engine's
  `sibling()` (`engine.rs:1649`: this one's device and queue, its compiled pipelines, its own frame state and lock;
  nothing is compiled). Not the display engine (its queue is the person's); not `SIDE` itself — the pass's many small
  frames, each ending in a readback, would churn the memo the cells' scenes are kept in, and a cell would wait a pass
  frame while a poster made the pass wait its whole composite; not a device of its own — on a software adapter every
  engine that is not an export's compiles a shadow (`engine.rs:1628`, found-defects 1199), and a fourth device would
  double the LLVM work of a machine without a card for nothing.
- **One door for the picture.** The live plan reads a sub-composite through `wand_read` (`engine.rs:3521–3602`: the
  sub-plan's jobs composed in a submission of their own, reduced to the analysis size by area means, read back into a
  buffer kept per analysis size and waited for; private today, called from `resolve_chain`, `:3981–4003`). The pass
  reads through the same function: `VideoGpuExec` (`video_plan.rs:455`) gains `wand_picture(&self, plan)`, which
  kt-gpu answers with `resolve_plan` and that `wand_read`. So the picture the path is laid on is the picture the
  region is found in.
- **How the sub-plan is built — without the preview's renderer and cache.** (Not read by the review; read here.)
  - Today the nest's sub-plan is built in ONE place, inside the root plan's walk: `layer_src` (`video.rs:2782–2820`)
    takes the sub-renderer of the reel in use (`build_reel`, `:1732–1747`: one `VideoRenderer` per reel and
    `instance_content`), and calls `build_plan` on the reel's clips at the instance's INNER time (`clip_inner_tick`),
    assembled at S×Quality (R.50, B5). Its leaves are frames of the SAME `BurstCache` the root plan reads — nobody
    decodes in the walk; its `PlanCtx` hands it no paths (`wand_paths: None`, `:2798`: "a reel's seeds stand at their
    keys until wand-follow S3b"). There is no public entry that builds a plan for one composition alone; the nearest
    door, `Project::reel_as_root` (`project.rs:7883`), builds a ROOT plan of the reel and takes no overrides — the
    reel strip's door, not the nest's.
  - Here the construction of the nest is lifted out of `layer_src` into one crate function that `layer_src` and the
    pass call — the same clips, inner time and overrides. The pass holds a `VideoRenderer` of the project per build, for
    its sub-renderers — a SECOND renderer per published build beside the preview's, under the Background class,
    built when a build is published and the project has a following wand on an instance or inside a composition,
    and not otherwise (a project without one builds nothing new; the review's A3, measured in D9.4) — and asks
    that function for the instance's nest layer at the analysis size. What fills its
    leaves is the pass's own (invariant 5): a `BurstCache` of its own, filled by its own sources through the opener
    as the reel strip's offline frame fills its (`compose_offline_frame`, kt-app `reel_preview.rs:739–789`: the plan's
    wanted frames, `read_video_span` into the cache, then compose); generators and titles built (`gen_sources`); a
    nested composition by its plan (`resolve_plan`'s recursion). A source inside the composition that the pass cannot
    open is `unfollowed` with a reason (the row's greyed switch, rule 33), never a silent key.
  - **The composition's own events are events.** The pass's walk reads the root's clips only (`for_spans`,
    `wand_follow.rs:364–391`), and the sub-plan gets no paths: a wand on an event INSIDE a composition stands at its
    keys when the composition is seen through an instance (the "until S3b" of `:2798` and of `set_wand_paths`,
    `:1823`). With the sub-plan reading the store, the pass also walks the clips of the compositions in use,
    recursively, keyed as on the root (the media identity, the composition's own time): an inner event's path is laid
    once and read wherever the event shows — on the root, in the instance, in the reel strip. The line was put to
    the review of 2026-12-17 (a4fc66ec): it is right and stays in 2.4 — "on every event, of every kind" — held by
    the fifth scenario and t4636.
  - **An inner span's place in the pass** (the review's A2). An inner event's grid is its composition's (`s.fps`,
    R.62) — the grid the sub-plan's reader asks with (`sub.grid.frame_step()`) — while the pass's `step`, the order's
    `Job.tl` (`wand_follow.rs:463–470`: the loop region first, then nearest the playhead) and `lay_for`'s range are
    the root's time. So an inner span is keyed and laid in its composition's own time, on the composition's grid
    (its key's `step` is that grid's, as its reader asks); for the order it takes root ticks THROUGH THE INSTANCE'S
    MAP — each job carries the ticks of one instance of its composition, the one whose mapped span lies nearest the
    playhead when the pass orders (a composition used by two instances: the nearest). The map is the instance's own
    (`clip_inner_tick` inverted: `start`, `source_in`, `reversed`; a slowed instance's warp, or at the first form
    the linear map — an order is not correctness). A composition that no instance on the root shows is not walked:
    nothing displays its events, and their paths are laid when an instance shows them. An export's
    `lay_for(project, range)` touches an inner event when the range touches an instance of its composition, and
    then lays that composition's missing spans whole — nothing more than the preview would lay for it.
- **The size, and why it agrees.** Positions are carried in the owner's normalized space; the pass's picture may
  differ from the live one by resampling only, never by geometry (the same `build_plan`, asked at another quality —
  as a file's pass reads its frames at the analysis size). t4627's "within one analysis pixel" is the check that the
  two agree.
- **What yields.** The thread as today (`Class::Background`, `Want::Background`, `wand_follow.rs:555–559`), the vote of
  `background-during-play` when it lands (D4), and on the device: one composite and one readback, then a look at the
  stop and the build — per frame. `lay` asks `keep_going` per block today (`:502–505`): one frame forward, 32
  backward; a composed picture is asked one frame at a time in both directions.
- **The exit.** `park_offline_engine` (`lib.rs:254–263`) parks `SIDE`, `FRONT` and `OFFLINE` — a frame on the device
  at exit kills the process under llvmpipe. The pass's engine joins that list; `offline_warming` needs nothing (one
  `Compiled`).
- **Who hands it.** kt-app and kt-cli through ONE function in kt-gpu, as they hand the opener today
  (`copies_ui.rs:125`, `kt-cli/src/main.rs:1126`, `:1250`): `wand_follow::Config` gains the executor. "No executor"
  is not left for the CLI — its file equals the app's (invariant 7), and it hands the same engine. The reason stays
  for a test that hands none. It is lazy (the review's A5): kt-app asks `wand_engine()` when a following wand on a
  composition is first to be laid — an instance's or an inner event's — not at every start; where the offline
  engine is not open yet, that ask opens it (its core's compile, and a shadow on a software adapter: found-defects
  1187), and kt-cli's export of a project without such a wand opens nothing new.

### D9.2 The key of a composition's path

Not kt-gpu's `plan_key` (`engine.rs:4945–4947`: the memo key of ONE moment — `moment_key` and the run forms'
revision). Taken as the path key it fails three ways: per frame it is another key, so no span has one; taken at the
reference frame it sees the composition at that moment only — a layer moved at the composition's second second leaves
the key, and the path stays stale over the rest of the span, silently; and the run forms' revision re-lays the whole
span with no change of picture.

What it is — the composition's identity, where a file's identity stands in `path_key` (`wand_paths.rs:139–158`):

- `instance_content(project, seq, &overrides)` (`video.rs:512–523`) over `content_hash` (`:525–538`, `hash_reel`
  `:581–621`): a hash of the reel's clips, tracks, transitions, morphers, cameras, published handles, raster and fps, a
  nested reel by its own revision; memoized inside a build. It is what the nest's leaf keys and the GPU plans already
  stand on, it is durable (a function of the model's content, equal in the next process — t4627's "survives a
  restart"), and it over-keys a little, as those do (an audio clip moved inside the composition re-lays the path): the
  precedent is accepted.
- plus the identities of the media the composition reads, recursively. `hash_reel` hashes clips, not the media table:
  a file relinked inside the composition keeps the hash while the picture changes. The pass opens those sources
  (`idents`), so their identities are at hand.
- plus nothing of the instance's timing. The path is a function of the owner's own time: one sample per frame step of
  the instance's linear time (the animation axis, `clip_material_at` — the tick the reader already asks with,
  `video.rs:2657`, `:2959`), the reference at the seed's key on that axis. Two instances with the same overrides share
  one path, as two events of one file do; an instance moved or retimed reads it through its time map. So D8.1's "the
  path is kept per timeline frame" is "per frame of the owner's own time", and the step is the project grid's, as
  today.
- **An instance under a time-stretch effect** (the review's A1) has the composition for its source, so D9.3's map
  applies to the composed picture: its path is sampled on the grid of its own time — the reel's own grid
  (`nest_fps`, R.62; `clip_inner_tick` quantizes to it) — as any instance's is, and the effect changes only which
  of its ticks a root frame reads. Nothing of the effect is in the key: a slowed instance reads the path an
  unslowed one laid. One case in t4627.
- not in the key, as today: the seed, the tolerance, the space, the step, `FOLLOW_REV` (they are `path_key`'s
  already), the moment, the run forms' revision.

### D9.3 An event under a time-stretch effect: its source's frames

What warps time today: two plugins of the Time stretch category, "Slowed" and "Slowed+Reverb"
(`src/plugins/fx-audio-modulation/src/lib.rs:1482–1487`, `:1524–1526`; the frame row's choices are `["nearest",
"blend"]`, `:1427`), by a declaration (`TimeWarp { rate_row, frames_row }`,
`src/libs/kt-plugin-api/src/lib.rs:1049–1057`): the HOST's warp machinery reads the rate row and picks or blends the
video frame; the plugin alters no pixel. So the output frame is the source's frame at the mapped time — exact with the
frame row on "nearest", and with it on "blend" a mix of two adjacent source frames: the seed on the pair's first frame
is within one source frame's motion of the second.

It is the better tracker too: the path per source frame is a step of one source frame — smaller motion a step at
speed above one, no repeated frames below — and it is the FILE's path: the same key as an unwarped event of that
file, nothing new in the key.

What it takes (four lines, all in the engine):

1. **One mapping for three asks.** The seed's key at the click, the pass's spans and the reader's sample all use the
   frame's own material tick — by `clip_frame_keys` (`video.rs:796`), the function that picks the picture ("the ONLY
   place where the pair is decided", `:783–786`). Today the reader asks with the linear position (`:2649–2662` names
   the two questions itself: "which frame to show — the warp map; where we are on the animation axis — the ruler";
   `:2959` asks `seed_at` with the ruler's), which is the frame's tick only without a warp.
2. The material window of a warped event is the warp's span (`ClipWarp::span()`, min and max from `source_in`,
   `warp.rs:879–882`), not `material_range` (`wand_paths.rs:85–91`, linear).
3. A frame's tick is floored to the grid, as `material_range` floors its ends.
4. The rule the choice stands on, said here and in the `TimeWarp` declaration's doc: a plugin that declares a time
   warp hands its video to the host's map and alters no pixel. The day one warps time AND pixels, it goes by the
   composed picture, as a composition does.

So `Unfollowed::TimeWarp` goes; t4628 composes nothing and reads nothing back; its path is under the file's key,
shared with an unwarped event of the file, alive after a restart; one case with the frame row on "blend". An
instance under a time-stretch effect is not this case: its source is a composition, and it goes by the composed
picture with this same map (D9.2).

### D9.4 What the person meets — H23's bar and the first pass

H23 (kkt-26.12.05 line 27: "нормальный magic wand который работает в реальном времени…") asks for automatic, and
following as the picture plays. The path is a cache laid behind the play, so the person meets the first pass: for a
moment whose path is not laid the plan gives the masked layer no picture (invariant 4, no partial picture), the
preview holds its last picture under Loading, and the row says how far the pass is ("Tracking its region: N %"). For a
composition that pass is slower than for a file — a composite and a readback a frame.

- **The number owed:** the pass's time a frame for an instance's wand on the heavy showcase, beside a file's, the
  composites it adds — and the builds the second renderer adds (D9.1): its time per published build on the pass's
  thread, beside the preview's, and whether the builder-cost guard (the review's row 364) counts it — task 2.4's
  measurement, written here when it is measured and not before.
- **Measured (2026-12-20), on what this host has — and on what it has not.** llvmpipe, no card; the tests' disc, not the heavy
  showcase; the `test` profile (optimized); a composition of one layer, one seed, 61 frames (`src/target/fs-w24-buildB.log`; the
  timing line that printed them was temporary and is out of the tree). A composed picture with its readback costs **1.0–1.5 ms a
  frame at a 320×180 raster** (61 frames in 60–90 ms) and **6.3 ms at 1920×1080** (382 ms); the follow's own step beside it — 1.1–1.3
  ms and 9.4 ms a frame, so at the larger raster the tracking, not the composite, is the larger half; a file's frame from the tests'
  source (a generator, not a decoder) 0.3–0.4 ms, with the same step. The second renderer builds in **55–140 µs**, once per laying that
  has a composition's span. An instance's whole first pass — 61 frames, each composed and followed — stands laid 0.13–0.14 s after
  the player's start at 320×180 and 0.96 s at 1920×1080 (the first player of a process: 1.1 s, the device's start included). So at
  30 fps a one-layer 1080p composition is followed at about twice real time on llvmpipe. **Not measured:** the heavy showcase (a
  composition of many layers over real files), a card, and whether the builder-cost guard (the review's row 364) counts the second
  renderer's build — 55–140 µs is a reading of the time, not the guard's count. (The showcase and the guard: the next bullet, 2026-12-22.)
- **Measured on the heavy showcase (2026-12-22 — the live `idle_wands`; llvmpipe, no card; the `debug` profile's live build).** The
  mid-edit instance of the reel (a composition of a text generator and a short file, a heavy chain on the instance), one seed keyed at the
  instance's middle: the pass followed **56–57 frames of it in 873–1105 ms — 15.6–19.4 ms a frame** (a composite, a readback and the
  step; six runs), beside **102 frames of a file's event — a decoder's — in 70–109 ms, 0.7–1.1 ms a frame**. The second renderer built
  **once a run, 3.1–8.8 ms a build**; beside it the player's `engine_builds` 14–24 a run at 1–2 ms a build on its own thread (a coarse
  reading — thread ticks of ten ms). The pass's composites are its own (invariant 5): the preview's `composites` stand at 5–13 when the
  pass ends. **The builder-cost guard (tests 2062–2068) does not count the pass's renderer — by reading:** it measures the player's build,
  and the pass builds in `Compose::new` on its own thread, counted by `wand_builds` alone (D9.10); the guard's own count was not run against
  it. A reading apart, once: the first run's pass stood on the INTRO instance at the program's opening — 57 frames in 6005 ms, 105 ms a
  frame; not understood, not measured again. **Not measured:** a card; a composition of many layers over 4K files. **Explained (2026-12-23, found-defects 1269):**
  the pass counts 56–57 frames for an instance 63.6 frames long because the instance carries a time-stretch effect — the pass lays over the
  warp's span, the frames the effect shows (D9.3): 56.00 frames by the code's window and 56 laid; without `slowed_reverb` the linear window is
  65.00 frames and 65 are laid (the four variants' numbers: the row). The 15.6–19.4 ms a frame stand on that count and are right.
- **What the person sees when the playhead outruns the pass** (D4's order: the spans the loop region shows go first,
  then the ones nearest the playhead): the outline stands still under Loading for the frames between the playhead and
  the laid span, then follows again; a loop's second lap is complete. The interface says it in the row — the
  percentage — and nowhere else (rule 13).
  **Revision 3 (D10; reason: the owner's C33 and his K2 of kkt-26.11.10b, line 3):** "nowhere else" was the person's eternal
  Loading whenever the mask row is closed. Where Loading is written, the line now says what the frame waits for — "Loading… — tracking
  the wand's region: N %" — in the device words' own place (rule 13 holds: no place is taken from anything).
- **The idle check (3.2) takes the instance's wand:** it alone can ask work at rest (a composite) where a file's asks
  none. In the harness t4626 holds the three wands laid — a following one on an event, one on a composition's instance,
  a static one on a track — with the instance's mask row open and the pointer over the paused picture: the pass reads no
  frame, no picture is composed, the row shows no percentage and the program asks for no frame; t4626b the same for a wand
  whose span the pass gave up. The live `idle` on the heavy showcase with the three wands is the scenario `idle_wands` (2026-12-22; its
  numbers stand above under "Measured on the heavy showcase"). **What a rest can hide:** the first two green runs rested under "Loading…" —
  the frame under the playhead was incomplete for good, and a rest check cannot see it (D9.11, found-defects 1266). Since then the scenario
  holds the picture before it rests.

### D9.5 The readers — eleven, and the plan named seven

By grep at the tip, every place the store is handed to (`set_wand_paths` or `wand: Some(paths)`):

| Reader | Where | In D4's list before |
|---|---|---|
| the preview's renderer | `kt-engine/src/player.rs:4342` | yes (the live plan) |
| the export's renderer, after `follow_wands` | `kt-engine/src/export.rs:493` | yes |
| effect cells | `kt-app/src/fx_thumbs.rs:832` | yes |
| the reel strip and a poster | `kt-app/src/reel_preview.rs:846` | yes |
| the welcome screen's posters | `kt-app/src/welcome.rs:1076` | yes (a poster) |
| the effect editor's preview | `kt-app/src/fx_editor.rs:451` | no — added |
| the key analysis window | `kt-app/src/key_analyze.rs:210` | no — added |
| the morpher editor's preview | `kt-app/src/morpher_editor.rs:335` | no — added |
| the transition editor's preview | `kt-app/src/transition_editor.rs:137` | no — added |
| the mask overlay's paused path | `kt-app/src/maskctl.rs:409–426` | no — added (a reader of paths) |
| Save frame and a frame hold: through the export body | `kt-app/src/save_frame.rs:744–760`, `frame_hold.rs:145` | yes, under export |
| kt-cli | `kt-cli/src/main.rs:1126`, `:1250` | yes |

All read the player's store and lay nothing; each is "reads the store, lays nothing; an unknown path is an incomplete
frame". Each gets a composition's path as it gets a file's, with no change of its own. The composed picture itself has
one door: every executor that resolves a nest with a wand goes through `resolve_chain` → `wand_read`
(`engine.rs:3981–4003`), whatever engine it is.

### D9.6 The tests, and their numbers

| Test | Where | Holds | A device |
|---|---|---|---|
| t4627 | `kt-engine/tests/wand_follow.rs` | the instance: frames 0, 30 and 59 within one analysis pixel; one readback a pass frame (a counter beside `wand_reads()`); the path under the composition's key; one case: the instance under Slowed reads that same path | composes: skips with its reason, red under `KT_REQUIRE_GPU=1` |
| t4628 | the same | the time-stretched event: the same three frames; no composite and no readback; under the file's key, shared with an unwarped event; alive after a restart; the blend case | runs wherever a decoder does |
| t4636 | the same | an event's wand inside a composition: the instance's frames 0, 30 and 59 within one analysis pixel; no composite and no readback; the path is the file's, with the key the event has on the root (the review's F1) | runs wherever a decoder does |
| t4629, rewritten | the same | unfollowed only without an executor (a test that hands none); a track's wand reads nothing | — |
| t4635 | the same | the key: an edit inside re-lays (a layer moved, a file relinked, a nested composition edited); an edit beside does not (another event on the root, the instance moved); two instances read one path; equal after the project is loaded again | — |
| t4625 | `kt-app/src/mask_tests.rs` | the composition case flips: the switch on, the progress and "Lost at" as for a file | the instance case composes |

**Red first.** t4627 and t4628 are red on the code before by construction — today both owners are `unfollowed`
(`followed_file`, `wand_follow.rs:402–412`): shown so, then green (the tasks say it, as 2.2 does). Waits by
`kt_time::test_deadline()` — and t4636 is red on the code before by the same construction (the sub-plan gets no
paths today). The numbers by the tree at the tip: t4627, t4628, t4635 and t4636 free, t4629 this change's (t4802
went to `ffmpeg-download-keep-first`); t4630 and t4632 are other changes'.

### D9.7 The words of 3.3, against the rules and the catalogues

What holds: the switch's name is the catalogue's ("Track its region", `en.toml:2301`); "Lost at {0}" (`:2304`) in
the error style with the click (rule 16); the track's sentence is `follow_track_still`'s (`:2308`); the last sentence
is D3's. Changed by the review: "a speed effect" named nothing the person can find; the text promised the first pass;
"the region stays where you put it" was a second wording for `follow_hint`'s one thing; the card's Cons line was
stale on both counts.

**The What's new line** (`docs/guide/whats-new.md`, kt26.12; it goes in with task 3.3, when the code is in):

> **The magic wand's region follows a moving object.** Click the wand on a moving object and its mask goes with it
> from frame to frame: on an event, on a composition's instance and on an event with a time-stretch effect (Slowed,
> Slowed+Reverb). The mask's row has a new switch, "Track its region": off — every point stands where it was put. When
> the object leaves the picture the row says "Lost at 00:12:05.200 F06" in red, and a click on the time goes there. The region
> is tracked in the background: while a moment is not tracked yet the preview holds Loading and the row shows "Tracking
> its region: N %"; a tracked path is kept with the project's caches and survives a restart. A track's wand stays
> still: its colour is picked on every event of the track — to follow a moving object, put the layers in a composition
> and make the wand on its instance.

Rule 34 and the owner's class of kkt-26.12.05 ("a long job says its progress and what holds it") stand in the clause
about the first pass: the row says "Tracking its region: N %", a moment not tracked yet holds Loading, and the text
promises no first pass. Rule 10 is not touched: the line speaks of the row and the click, of no second hint place.
The lost time is copied in the row's own format (`format_timecode`, kt-app `util.rs:417`: `HH:MM:SS.mmm F##` — the
review's A6).

**The catalogues of the two reasons that remain** (the review's A4): `follow_off_composition` changes its words — a
source inside the composition that the pass cannot open; `follow_off_warp` goes; `follow_off_executor` is new — no
executor to compose the picture. One key per reason, in the five catalogues, as 3.1b did; each value at most 160
characters. English: "A file inside this composition cannot be opened here, so its region stays where its points
are put" and "This place cannot compose the picture of a composition, so its region stays where its points are put".

**The card** (`docs/features/masks/shapes/wand-follows-the-picture.md`): its Cons line is corrected now (2026-12-17).
With tasks 2.4 and 3.2 in, 3.3 writes `status: done`, `we_have: yes`, `tests: [4620, 4622, 4623, 4624, 4625, 4626,
4627, 4628, 4629, 4635]`, the date, and the verdict.

**The owner's row** (`docs/owner-checks.md`). Its rows are numbered C1–C27; there is no H-numbered row; C20 (`:42`,
2026-12-01) asks of a TRACK's wand what D8 made still. The new row cites H23 in its text and asks what the person
sees. Its words, for the orchestrator to number:

> **The magic wand that follows (H23).** On a release build, open a clip in which something moves (a car, a shirt).
> Right-click the event › Маска › «Волшебная палочка» and click the moving object. Play the event from its start
> once: the first time, the mask's row shows «Отслеживание области: N %» and a moment not tracked yet holds
> «Загрузка…»; then the outline goes with the object. Play it again: no «Загрузка…», the picture is smooth. The same
> on a composition's instance (put the clips in a composition, make the wand on its instance) and on an event with
> the effect Slowed (a clip slowed down or backwards). Drag a point at another frame: from there the mask follows
> again. When the object leaves the picture, the row says «Потеряна в 00:12:05.200 F06» in red — click the time, the
> playhead goes there. Switch «Отслеживать область» off: the points stand where you put them. Is the first play's
> «Загрузка…» short? Is the second play as smooth as without the wand? Send the trace folder of that run (Вид ›
> Диагностика… › «Открыть папку трассы») and one line on what you saw on the first play.
>
> Where to go: H23 (kkt-26.12.05:27); wand-follow D9, tasks 2.4 and 3.2; What's new kt26.12; executor features-slow.

### D9.8 Rejected with this revision

- **The composed output for a time-warped event** (D8.1's first form): it buys a composite and a readback a frame to
  track what is a file's frame at a mapped time, and it tracks it worse (D9.3).
- **kt-gpu's `plan_key` as the path key**, and **a path per timeline frame for an instance** (D9.2).
- **`SIDE` or a device of its own for the pass** (D9.1).
- **`reel_as_root` as the pass's door**: it builds a root plan, not the nest's, and takes no overrides; the picture
  would not be the one the live plan reads.

### D9.9 As built (2026-12-20) — what the code adds to D9.1–D9.3, each found while it was written

- **The executor is a giver, not an engine.** `Config::executor: Option<Arc<dyn Fn() -> Option<Arc<dyn VideoGpuExec>>>>`, and
  kt-app and kt-cli hand `Arc::new(kt_gpu::wand_engine)`. A look asks it only when it found a composition's span to lay (D9.1's
  laziness, held exactly: a project whose composition paths the folder or the store holds asks nothing); with none, or with no
  device, the wands of that composition are `Unfollowed::Executor` and their rows say so. kt-gpu counts the pictures it gives
  (`wand_pictures()`, beside `wand_reads()`): t4627 holds the pass to one picture and one readback a frame.
- **What names a composition is published, not recomputed.** Only the pass opens a composition's sources, so only it knows
  their identities; the reader (the live plan, the export, the editors) asks the store: `WandPaths::instance(content)` answers
  `Followed { ident, analysis }` or `Unfollowed` for the content the instances share (`instance_content`, which is also the nest
  key's second half). The pass replaces the whole map at each look, so a reader never sees a half-looked project. A content not
  in the map was not looked at: a frame is incomplete there while one of its seeds follows (the pass looks within the build —
  Loading for a moment, not a seed standing at its key).
- **The doors the pass uses (kt-engine `video.rs`).** The lift is `nest_plan(sub, clip, outer, cache, inner, quality)` — one
  construction that `layer_src` folds into the root plan and `VideoRenderer::nest_plan_at` hands to the pass; with it
  `nest_layers` (the order of the pass's own cache, `layers_at` at the instance's decode quality). The sub-plan's context takes the
  root's paths (`outer.wand_paths`), which is what makes a composition's own events events.
- **The frames.** `Compose` (in `wand_follow.rs`): one `VideoRenderer` of the project per laying — built when the first
  composition's span is to be laid, dropped with the look — a `BurstCache` of its own (64 MB of video), the files the pass opened
  (their names adopted into the cache, so an inner event's following seed reads its path there too) and the generators raised by
  `gen_sources`. A frame: what the plan wants is read into the cache, the sub-plan is built, the executor composes and reads it
  back. A picture that cannot be made (a source not here, an incomplete composite) ends the span as failed.
- **The key, as a function.** `wand_follow::composition_ident(project, seq, overrides, ident_of)` — the content, then every media
  the composition reads (a nested composition by its own content and media), mixed with a tag of its own; `None` when a file
  inside cannot be opened (then `Unfollowed::Composition`, the reworded reason). Durable only when every source inside is. The
  analysis size is the raster's (`s.raster`, else the project's — as `build_reel` assembles it); the step is the reel's own fps
  (`nest_fps`), else the project's. t4635 asks the function directly, so it needs no device.
- **The keys stay on the animation ruler.** D9.3 asks that the key's frame, the pass's spans and the reader's sample be one
  axis — the frame's own tick. The keys are automation keys and stay where R.33 puts every automation key (the curve editor
  shows them there); the pass (`refs_of`) and the reader (`own_tick`) take each key's frame as the frame the plan shows at that
  tick of the ruler — `clip_timeline_at`, then `clip_frame_keys` / `frame_tick`, the one function that picks the picture. The
  host is not touched. A speed curve that runs back turns the ruler's order around: the references are sorted by their frames.
- **A time-stretched event's window is where its frames are** (`wand_paths::warped_range`, asked by the pass's `window` and
  the plan's `material_span` alike). D9.3's line 2 says "the warp's span, not the linear range"; as built it is the span as the
  plan's position has it (`video::material_pos`): a speed that runs back past the entry point holds the file's first frame, so
  the window starts at frame 0 and never at a tick below zero (at −1 from frame 59 over 60 frames the run reaches −1: 60 frames,
  not 61 with a frame no source has); a reversed event mirrors the consumed stream and its window stands a frame lower; a
  blending one also takes the frame after each position that stands between frames, and none after one on the grid — so a whole
  speed blends nothing and lays what the unblended event laid (t4628's count of 0). At half speed over 60 frames the last frame
  shows the source's frame 30 (`material_ticks` rounds 29.5 up). t4808 asks the function; t4628's and t4629's counts stand on it.
- **A slowed instance lays again when its span ends past the unslowed one's.** An instance under Slowed reads the same path
  at the ticks the effect maps its frames to, and its window on its own time is the warp's span. An instance of 118 frames at
  half speed maps to frames 0–59 — the unslowed instance's window, and nothing is laid again; one of 120 maps to 0–60, and its
  forward half-span (30–60) is another key than the unslowed's (30–59), so the pass lays it. That is the file's rule (D2: a
  span's end is in its key — an event one frame longer lays its forward half-span again), and the instance keeps it.
- **One span of each per key.** Two events of one file — a slowed one and a plain one, in t4628 — hold one half-span of each
  with the same key; the look keeps the LONGER of the two, and the shorter reads the path it lays (before: the first met was laid,
  and the longer one laid it again from the reference).
- **The count that says done comes last — in the pass's laying** (`run`; found-defects 1254, fixed here). A span's last frame is counted
  after its path is in the store, and the count that completes a laying is said once a fresh look has published the rows' states: before, the count came
  first and the states with the pass's next look — a reader waiting for the count (the tests' `laid`) came a moment too soon in 6 of
  900 runs. The count's number of calls is the same. **An export's `lay_for` keeps its own order**: one look for its range, published
  BEFORE the laying, and the count said after each put with no look after — its rows say laid from the pass's next look, which it wakes.
  No reader meets that count with a state today (the export's callback reads the count alone; the row's percentage needs `done < of`),
  and a test that waits for it reads `mask_state` only after the pass's look (the review of 2.4, A1).
- **A span the source cuts short is not asked again while the build stands** (found-defects 1252, fixed here): `lay` says how a
  span ended — laid, failed, stopped — and a failed span's key stays in a set until the build moves. Before, the pass looked
  again at once and asked the span as fast as it could. The row rests too (found-defects 1255, 3.2): a wand with a span in
  that set is published `MaskState::given_up`, and the row shows no percentage for it — before, "Tracking its region: N %"
  under a count that never moved and a repaint every 250 ms for as long as the build stood. The row names no cause yet.
  **Revision 3 (D10):** as built here, `lay` keeps nothing of a span that fails (`Laid::Failed` returns before the put), so every
  frame of that span — the cut's own side, the key's own frame — stays unknown, and the preview holds Loading there for as long as the
  build stands (found-defects 1265). D10 names the cause and shows the frames past the cut; tasks 4.3 and 4.4.
- **The row keeps its width** (3.2; spec-features' A2 on 3.1, rule 3): the place of "…100 %" and of the longest "Lost at" is
  taken for as long as the wand follows, so in a narrow mask panel the row neither wraps nor unwraps while the pass lays
  and when the loss is said.
- **Where a row says a loss under a warp.** `lost_at` and the order's `Job.tl` need the root's tick of a frame of the owner's
  own time; without a warp it is the linear inverse, with one the frame whose mapped tick is the nearest — found by a cursor
  (`TickMap`), since the samples of a span come in one direction. An event inside a composition goes through the instance's map
  (`ToRoot`).

### Not verified

- **The idle check on the heavy showcase**: the live `idle` with the three wands (`src/scripts/live/idle.py`) is not
  written; t4626 and t4626b hold the harness's scene of three wands, on the tests' disc.
- Everything that only a run tells: the pass's time a frame on the heavy showcase, the idle check, t4627's pixel, the
  agreement of the pass's picture with the live one at the analysis size, the cost of a `VideoRenderer` per build on
  the pass's thread.
- **Built and tested by nothing (the review of 2.4, A7):** an export's laying of a composition's missing spans whole —
  `lay_for`'s callers are the two export bodies (`src/libs/kt-engine/src/export.rs`), and t4624b exports a file's event; and the
  order of an inner span by the root ticks of the instance nearest the playhead (`Job.tl`, through `ToRoot`). A render started right
  after a project with an instance's wand opens is the first thing a person meets there.
- **The door on the Windows loader.** Under wine (2026-12-20, `d885be5e`, the orchestrator's run) the filter's 20 tests
  passed (t4622 and t100 leaky), but three of the twenty passed by skip: t4627 and t4624b (the `windows` container has no Vulkan
  driver — "wgpu adapter unavailable … vulkan drivers/libraries could not be loaded") and t4625 (it returns at once through
  `no_device()`; the kt-app binary ran captured, so its line is not in the log). So 17 of the 20 ran their bodies,
  `VideoGpuExec::wand_picture` composed nothing there, and the instance's follow is unverified under wine. Its first run on Windows
  is the CI's `windows-picture` job at the push of master. Nothing of the fix of 1254 ran under wine either (`d885be5e` is before it):
  its 33 lines are unrun on the Windows loader until the merged tree's run.

### D9.10 The pass's work counted (3.2, 2026-12-20) — written before the code

The idle check on the heavy showcase needs the pass VISIBLE. A pass still laying was invisible to the live meter: its decodes, its
composites and its renderer are its own (invariant 5), and no counter of `kt_time::work` moved — a meter that waits for "nothing moves"
would have called rest what was a pass mid-flight, and the check would have passed over it. Three counters join that list, appended as
every one there (the journal's LOAD records and the trace name them by index): **`wand_file_frames`** — a frame of a file's event the
pass followed (read and stepped); **`wand_reel_frames`** — a frame of a composition's instance followed (one sub-composite, one readback
and the step); **`wand_builds`** — the pass built its renderer of the project (once per laying that has a composition's span). Each of the
three also keeps its TIME, the nanoseconds the pass's thread spent in what it counted since the process's start (`work::timed`, one
function; the other counters keep none). They print where every counter prints: the journal's LOAD line (`wand_reel_frames 12, …` in a
busy second, nothing at rest), the trace's WORK records, and the live bench's dump (`<geom>.load.json`: the count, and for these three
`<name>_ns`). In the Diagnostics window they stand in three words of the catalogues (W1, 2026-12-23), as the threads do beside them. The preview's work stays apart: `composites` counts the preview's asks and `engine_builds` the player's builds, so the
builder-cost guard does not count the pass's renderer — its own counter does, and D9.4's numbers are count ÷ time. The live scenario
`idle_wands` reads them: it waits until they stand still, then holds its rest check over the whole list. A relaxed add a block in the
pass; nothing else moves (invariant 11: a counter steers nothing).

**As built (2026-12-22, branch `wand-follow-s5`).** Three kinds appended to `kt_time::work::Work` (its `ALL` is 21 long), each with its time by
`work::timed` — the other kinds keep none (t4810). The pass counts a block when it is laid (`lay`: a file's frames `WandFile`, an instance's
`WandReel`) and its renderer where it is built (`Compose::new`: `WandBuild`). They print where every counter prints — the journal's LOAD line, the
trace's WORK records — and the live dump carries `<name>_ns` beside each; in the Diagnostics window they stood by their own
name, as the threads do (t4812), until the orchestrator's W1 of s5 (2026-12-23): a person read `wand_reel_frames 19` beside translated
words — since then three keys of the five catalogues say them, «кадры палочки в файлах», «кадры палочки в композициях», «сборки движка
палочки» in Russian. `kt-cli showcase --wands` makes the scene: a following wand on the longest plain cut of a file, one on the instance of the
reel that stands under the playhead when the project opens (the first run found it on the intro, 20 s away — t4811 holds the rule), and a static
one on the first video track. The scenario `idle_wands` waits for the counters as for any job, prints D9.4's line, holds that the frame under the
playhead is SHOWN, and rests over the whole list. **The scenario was green twice over a black preview** before it held the picture: "Loading…"
at rest, the row saying the wand laid — found-defects 1266, D9.11.

**The instance's count, answered (2026-12-23, found-defects 1269).** D9.4's "56–57 against 65" was a count of the timeline's frames: the instance
with the wand carries `slowed_reverb`, and the pass lays over the warp's span — the frames the effect shows (D9.3): 56.00 by the code's window, 56
laid; without the effect 65.00 and 65. The four variants' numbers are in the row.

### D9.11 The reference of an instance's span is the moment its plan shows (2026-12-22, found-defects 1266)

The first live `idle_wands` on the heavy showcase was green over a black preview: "Loading…" at rest while the row said the wand laid. The
showcase keys the instance's seed at the arithmetic middle of its time — 63.6 frames in, between two frames. The pass mapped every key by
`video::frame_tick`, an EVENT's rule: the decoded frame at the key's tick of the ruler, floored to the grid. A composition's instance has no
decoded frame there: its plan shows a MOMENT of the reel — the continuous inner time (R.56: "there is no floor here by construction") — and the
preview's `own_tick` named the span by it. Two references, two keys, one path laid and never found: `follow_seeds` answered Unknown for every
frame, the frame was incomplete as a frame not decoded is, and nothing would wake it — the pass was done.

- **The cure:** one rule for the pass and the plan. `video::inner_tick` is the instance's: the continuous moment at the tick, on the reel's own
  grid when it has one (R.62) — `clip_inner_tick`'s rule, written for a model event. `refs_of` maps an instance's keys by it, an event's by
  `frame_tick` as before. Nothing moves for a key on the grid: the moment IS the frame. t4825 — an instance's key half a frame off the grid:
  before the cure the plan's seed stood at its key on every frame ("the instance: frame 0: the seed at (161.7, 90.0) is off the disc at (60.0,
  90.0)"); after it, on the disc at the frames 0, 30 and 59, and the pass composed the reel's moments half a frame off the grid — the key's own.
- **What a key off the grid costs:** its path is sampled at the key's offset from the grid; the plan, at a frame, reads the sample at or before
  its moment (`seed_at` truncates) — within a frame of the picture. A time the row shows for a lost seed can stand between frames; the click
  seeks, and the playhead lands on a frame.
- **Who meets it:** any instance whose own start stands between frames (the showcase's do — `source_in` is 31.8 frames in): a click on it keys
  the seed off the grid; a project whose fps changed after its keys were made; a project imported with times of its own. No test of the harness
  met it: every scene keys on the grid.
- **By reading, not reproduced (found-defects 1267):** an EVENT's wand inside a composition with an fps of its own. The pass maps its keys on
  the project's grid (`owner` gives an inner event the root's step), the plan reads the path on the reel's. The cure is two lines in `owner` —
  the grid of the timeline the event stands on, its instance's own — and wants a test first; not made here.

## D10. What the person sees of a wand — where it stands and for how long (2026-12-22; the owner's C33)

The owner, on the report of stage 29 (`docs/ktprompts/kkt-26.12.20.txt`, line 33 — C33): "твое вот это СТРОКА - она блядь где появится?
на один микрокадр который монтажер не увидет никогда? или что блядь? такое поведение неприемлемо - думай как нормально делать." The rule
`docs/user-feedback.md` keeps of it (2026-12-20, 18:50): a state is shown WHERE THE PERSON LOOKS and FOR AS LONG AS IT STANDS; HOW it is
made visible is designed, built and shown to him by a live scenario's screenshot — never asked as a choice of words; nothing that names a
cause may flash. K2 of kkt-26.11.10b (line 3) is the same rule for the preview: "catchung up надпись ну очевидно можно в том же месте
где loading писать" — a wait says its cause where Loading is written.

**What stands today, against it** (the code of 3.1–3.3 and of s4, read at orch `1fc63400`):
- A loss is said in the row — "Lost at …" in red, a click goes there (`masks.rs:294–300`) — and WHAT TO DO is the hover's
  (`follow_lost_hint`): the status line holds it six seconds (`STATUS_TTL_MS`) and the next note replaces it. The cause and the way out
  stand nowhere, and only a person who opens the event's mask row and hovers the time ever reads them.
- A wand the pass cannot follow shows a greyed, unticked box (`masks.rs:261–269`) — it reads as "off", though nobody switched it off —
  and the reason in the box's hover. A track's wand has no switch at all, and its reason in the hover of the row (`:245–250`).
- While the pass lays, a frame whose path is not laid holds "Loading…" with no word of what it waits for (`app.rs:9071–9094`): the row
  has the percentage, and with the mask panel closed the person meets the eternal Loading of R.67 item 13 (checklist 34).
- A span the pass gave up leaves EVERY frame of that span unknown for as long as the build stands — `lay` keeps nothing of a span that
  fails (`wand_follow.rs:1043`: it returns before the put) — so the preview holds Loading there and the row "names no cause yet" (D9.9):
  found-defects 1265.
- At a lost frame the person sees the region go wrong or vanish, and nothing on the picture says why.

**The decision: four places, each with one job — and the status line, for hovers alone.**

1. **The picture's corner line** — new. One line over the picture at its lower left, in the place and style of a running frame save
   (`save_frame.rs:507–534`: `black_alpha(190)`, 13 px, the probe is the line's own rect): the precedent of a state that stands over
   the picture while its job runs (checklist 35), and a place that costs nothing standing — it is taken only while a line stands
   (checklist 13). It stands while its state stands ON THE FRAME ON SCREEN and goes with it; its colour is the state's (below); it is
   elided to the picture's width and whole on hover (`elide_galley`, checklist 7); where there is a place to go, a click goes there. With
   a running frame save both stand, the wand's above the save's. It is drawn where that chip is drawn (`app.rs:9069–9070`), so it stands
   in the detached preview as that chip does (t4819 holds that case too). Probe `preview.wand_state`. It is neither a scrim nor the
   centre: the person must see the picture — the region on the object is what went wrong.
2. **Loading's place** (K2; as built for the sound device's wait and the catch-up): a frame that WAITS for a path says what it waits for —
   "Loading… — tracking the wand's region: N %" — the third choice of the place's one text (`app.rs:9079–9087`: the sound device's wait,
   the catch-up, then this, then Loading's own word). The causes before it say that no picture can come at all; this one says a picture is
   coming. Probe `preview.wand_tracking`. Gone the moment the picture comes; no word of it while the frame is complete.
3. **The mask's row** (as built; its reserved width kept — checklist 3): the switch, then ONE line in the reserved place — the state's
   NAME, short, in the state's colour; a click on a time goes there. It stands while the state stands AT ALL, whatever frame is on
   screen. The names — "Tracking its region: N %", "Lost at 00:12:05.200 F06", "Stopped at …", "Not followed", "Stands still" — are each
   no wider than the row's reserved width: the gallery 3.2 measures (`masks.rs:281–285`) takes the stopped mark too, three letters
   wider than the lost mark and taken once for every following wand — so the row neither wraps nor unwraps when a state comes or
   goes. The CAUSE is not the row's: it is too long for the row's width, and it stands where the person looks for it (1 and 4).
4. **The bell** (item 18, as built): ONE Warn when the pass finds a state that means "this wand does not follow, though its switch is on"
   — not followed (D8.5) and stopped at a cut (D9.9's gave up) — naming the event, the wand and the frame, with a button under the line
   that goes there (a `NoticeAction` of its own beside `PersistentCache`, `app.rs:92–97`: the playhead goes to the frame and the event is
   selected; the row is not opened — that is the person's next click). It is the place for a wand the person is NOT looking at: one that
   stopped or lost its picture while another event was being edited. Said once per finding: not again while the state stands, again when
   it comes back after it was gone (the interface keeps what it has said, by event, mask and cause; the bell's own "×N" is for consecutive
   equals, `app.rs:5383–5396`). A LOSS is not noticed there: an object leaving the picture is the normal end of a track, and the picture
   and the row say it where the person looks (checklist 9).
5. **The status line: hovers only** (checklist 10). A hover repeats words that already stand — the switch's hint, the row's line, the
   corner line when it is elided — and is never again the only place of a cause. Nothing of a wand's state is a `note()`, and nothing of
   it flashes: a line comes with its state and goes with it. The pass laid is not said at all — its lines go and the outline follows
   (checklist 9).

**Which wands a frame reads.** The line and Loading's word are drawn from the model's facts and the pass's published map: at a repaint
the interface walks the events whose span holds the frame on screen, on the tracks that are shown, and asks `mask_state` of each of their
masks that follows (one snapshot of the map per repaint — the engine gives it, `WandFollow::states()`; the plan's walk is not asked on the
interface thread, D5's rule of spec-features' A3). Several wands in a state at one frame: their lines stack, three at most, the third
ending with "+N" of the rest. **«Shown» (as built, the branch's review of 2026-12-30): the composite's own rule read from the model facts
the walk already holds** — the event's video track not muted, not voted out by a solo and above zero level (`video.rs`'s `silent_lane`,
the plan's silent skip and its alpha weights), and nothing the composite paints WHOLE over the frame in front of it: a video event on a
LOWER lane number (the composite's foreground is lane 0, the background the large lanes — `video.rs`'s composition order; the live
scenario's own cover check reads the same) at full level, no masks, no transition window on it and the identity geometry, on a track
shown, full-level, Normal and maskless, with pixels the model promises opaque (a generator whose kind declares no alpha; a file's frame
is whole in practice); an event inside a composition is asked through the chain of instances standing over the frame, each shown and
uncovered. A cover the model cannot promise whole leaves
the line standing — the line errs by hiding (the row and the bell carry the cause meanwhile), never by standing over a foreign frame; the
reel's own layers are not walked (the interface asks no plan on the UI thread — D5's rule). t5440–t5443.

**The states.** One text per state; where each stands, and until when. Red (`app::HINT_ERROR`) is an impossibility — shown as an error, never
as a faded hint (checklist 16); amber (`theme::BADGE_ON`, the analysis bar's colour) is a hold; the plain text is a job.

| The wand | The picture | The row | The bell | Stands until |
|---|---|---|---|---|
| follows (laid) | the outline goes with the object; no line | the switch on; no line | — | — |
| tracks (the pass lays: a wand made, the switch on, a key put or moved, a cache missed at an open; outrun by the playhead alike) | a frame that waits: "Loading… — tracking the wand's region: N %"; a frame that is shown: no line | "Tracking its region: N %", plain text; drawn again four times a second only while it runs (as built) | — | laid: both go, nothing is said |
| held (the play's pressure vote holds the pass — D4; the words are `background-during-play`'s and come with it) | the waiting frame: Loading's line, then " — paused while playing" | "Paused while playing", amber | — | the vote drops |
| lost (the object left the picture at frame F) | at or past F: the corner line, red — "Lost at 00:12:05.200 F06 — put a key where the light changed, or widen the tolerance"; before F no line; on the paused preview the path's lost frames red ±1 s (as built) | "Lost at 00:12:05.200 F06", red; a click goes there; its hover the whole sentence | — (not noticed) | a key stands at or past F — the pass lays again: "tracks" — or the switch goes off |
| stopped (a span the pass gave up: the source gives no frame past F) | from F the picture IS SHOWN and the seed holds its last position (the engine's part, below; today Loading for as long as the build stands); the corner line, red — "Stopped at 00:00:16.800 F08 — the file gives no frame there" | "Stopped at 00:00:16.800 F08", red; a click goes there; its hover the sentence and the way out | one Warn — "«Wedding, cut 3»: the magic wand stopped at 00:00:16.800 — the file gives no frame there" — with the button "Go there" | the build moves and the span is laid, or the switch goes off |
| not followed (no executor for a composition's picture; a file inside a composition the pass cannot open — D8.5) | the outline stands where its points are; the corner line, red — the reason's whole sentence (`follow_off_composition`, `follow_off_executor`, as built) | the switch greyed; "Not followed", red; its hover the sentence | one Warn — "«Wedding, cut 3»: the magic wand does not follow — " and the sentence — with the button "Go there" | the cause goes (the file comes back): "tracks" |
| a track's wand (still by D8.2) | the outline where the colour is; no line | the switch greyed (today none) and "Stands still", plain text; its hover the sentence and the way out (`follow_track_still`, as built) | — | — |
| hover | — | the switch: `follow_hint` (as built); the row's line: its whole sentence | — | — |

**What stays the hover's alone, and why:** a track's wand's cause. Nothing is wrong with its picture — the state is by design (D8.2) and
permanent; the row names it standing, the switch is greyed, and the reason is the greyed switch's hint, where checklist 10 puts it. The
corner line is not spent on it: it would stand over every picture of every track's wand for ever.

**The engine's part (task 4.3): a span the pass gives up is laid to its cut and marked lost from it.** Today `lay` returns `Laid::Failed` at
the first frame the source does not give and keeps nothing of the span (`wand_follow.rs:1043`); its key goes into the gave-up set (`:438`),
the row is published `given_up` (`:342`), and every frame of the span — the cut's own side, the key's own frame — asks a path the store
does not hold: the plan gives the masked layer no picture, and Loading stands for as long as the build stands. The decision:
- at the frame the source does not give, `lay` fills the rest of the span's ticks with LOST samples at the last good position — the key's,
  when nothing was laid before the cut, as "the seed's colour takes no region at its own key" already does — and keeps the span. Not in the
  folder: a span the source cut short is laid again by the next build, and the key stays in the gave-up set.
- a key of that set is "known and stopped": the look publishes `laid`, `given_up`, and `lost_at` = the cut's timeline frame (the earliest, as
  a loss's). The count of a laying is unchanged.
- the reader changes nothing: `seed_at` (`wand_paths.rs:298`) answers a lost sample, the frame is complete, the picture is shown, and the
  wand's region is the colour's at the held seed — as at any lost frame (the requirement's own words). The export reads what the store
  holds, as for any lost span.
- the memo may drop the span (bounded by bytes): the gave-up set keeps a copy of its samples with its key (25 bytes a frame), and a look
  puts them back when the store no longer holds them — the span is asked no more while the build stands, as today.
- `MaskState::given_up` stays for the row's word; t4807 is rewritten to the new facts (the seed at frame 50 lost at frame 39's position; 41
  frames read, not one more; the new build asks once more — 51), t4626b (the idle with a gave-up wand) stands as it is.

**The words** are the catalogue's, ×5 (t125, t100), each value at most 160 characters (D9.7's rule), and are NOT asked of the owner: the
apply shows them to him by the live scenario's screenshots (C33). New keys: `masks.follow_stopped` "Stopped at {0}", `masks.follow_stopped_hint`
"From here the file gives no frame, so the wand stands where it was last seen. Check the file, or end the event where the file ends. Click —
go there", `masks.follow_not_followed` "Not followed", `masks.follow_track_line` "Stands still", `preview.wand_tracking` "Loading… — tracking the
wand's region: {0} %", `preview.wand_lost` "Lost at {0} — put a key where the light changed, or widen the tolerance", `preview.wand_stopped`
"Stopped at {0} — the file gives no frame there", `notice.wand_stopped` "“{0}”: the magic wand stopped at {1} — the file gives no frame there",
`notice.wand_not_followed` "“{0}”: the magic wand does not follow — {1}", `win.notice_go_there` "Go there"; with `background-during-play`:
`masks.follow_paused` "Paused while playing". The sentences of a refusal and of a track's wand are 3.1b's, unchanged. The times are
`format_timecode`'s, as the row's are.

**The cost at rest.** The line is drawn at a repaint that came for another reason; it asks no wake of its own — the percentage's wake is the
row's (as built) and a path landing wakes the preview (as built). The walk is the model's events at one frame and one snapshot of the
map: t4824 holds that nothing repaints and no frame is asked for it (found-defects 1255's rule, for the line).

**Red first** (my block; each red on the code before by construction — the words and the line do not exist, and the frame past the cut
holds Loading):

| Test | Where | Holds |
|---|---|---|
| t4817 | `kt-app/src/mask_tests.rs` | the row: a track's wand's switch greyed and its line; a wand not followed — the switch greyed, the line red, the sentence on hover; a stopped span — the time red, the click; the row as high with a line as without |
| t4818 | the same | Loading's words on a frame that waits for a path; the device's words and the catch-up keep theirs; nothing of it once the picture came |
| t4819 | the same | the corner line at a loss: red, the whole sentence, at the picture's lower left; before the loss no line; above a running frame save; a click goes to the frame; elided when wider, whole on hover; the same in the detached preview |
| t4820 | the same | stopped: the picture shown past the cut, no Loading; the row, the line, ONE notice with its button going to the event; the file back — "tracks", then laid, the lines gone |
| t4821 | the same | not followed: the switch greyed, the line red with the sentence, one notice; the cause gone — the lines go |
| t4822 | `kt-engine/tests/wand_follow.rs` | a gave-up span is laid to its cut and lost from it: `seed_at` answers a lost sample, `laid` and `given_up` and `lost_at` = the cut; 41 frames read and no more; the next build lays it again; the store's drop is repaired with no read |
| t4823 | `kt-app/src/mask_tests.rs` | said once: a finding is noticed once while it stands and again when it comes back; nothing of a wand's state in the status line without a hover; a line does not come and go inside one laying |
| t4824 | `kt-app/src/idle_tests.rs` | the corner line at rest: no repaint, no frame asked |

**The live scenario** `wand_states` (planned; on the showcase with wands that s5's `kt-cli showcase --wands` makes, and on copies of the
sources it touches — a file is renamed away and back, and the owner's media is not touched). Eight steps, a screenshot each — the owner's
evidence (C33; checklist 26):
1. a wand made on a moving object: the row's "Tracking its region: N %" and, on a frame not laid yet, Loading's words;
2. laid: the quiet row, the outline following, no line;
3. the frame past a loss: the red corner line with the sentence, the row's red time;
4. the hover of the row's line: the status line repeats the sentence;
5. a track's wand: the greyed switch and "Stands still", its hover;
6. an instance's wand with a file inside the composition renamed away: "Not followed" red, the red line with the sentence, one notice; its
   button goes to the event;
7. the file back: "Tracking …", then laid — the lines gone, nothing said;
8. an event whose source gives no frame past a cut: "Stopped at …", the picture shown past the cut, the red line with the cause, one
   notice.
A loss on real footage is made certain by the wand's own tolerance (a model's parameter, narrowed until the colour takes no region) or by
footage where the object leaves; a cut by a fast-start copy of a source, cut short — the apply's fixtures.

**What's new and the owner's row** (proposed words for 3.3's texts — the orchestrator numbers the row): the What's new line of D9.7 gains
"…and while a moment is not tracked yet the preview says so where it says Loading; when the object leaves the picture, the picture's
lower corner says what to do"; the owner's row C31 gains "…and over the picture's lower corner a red line says what to do. The same words
stand in the bell once, with a button that goes there, when a wand stops or cannot follow".

**Class walk** — "a state a person must see while it stands":

| Place | Today | Decision |
|---|---|---|
| a wand's states | the row; hovers; Loading's bare word | D10 |
| a lost video device, no device | the preview's place in words where Loading is written; the notice once (`lost-device-words`, the owner's C29) | the precedent of 2 and 4 |
| the play's pressure (the analysis bar) | "paused" in the bar | `background-during-play`'s; its words take the row's amber when it lands (the table's "held") |
| a render's phases | the render window, its phase | unchanged |
| a missing source | a Warn per file; placeholders with names | F-RES-009's change designs the cause on the placeholder |
| a save's failure; autosave | the bell, red on repeat | unchanged |

**Rejected.**
- **A scrim with the cause**: it hides the picture, and the picture is what the person must see.
- **A notice per loss**: noise — an object leaving is the normal end of a track (checklist 9).
- **The whole sentence in the row**: wider than the row's reserved width; the row would wrap and unwrap (checklist 3). The row names the
  state; the sentence stands on the picture and in the hover.
- **"Lost at" for a cut**: two causes, two things to do — a key or a wider tolerance against a file to check. "Stopped at" is its own word.
- **A track's wand without a switch** (as built in 3.1b): a hunt — the person looks for the switch and finds none (checklist 16). The
  switch is there, greyed, and the row says it stands still.
- **A flash "Tracked" when the pass ends** (C33): the pass laid is said by its lines going.
- **An unfollowed switch shown ON**: a switch that says "on" where nothing follows (checklist 33).

## D6. Format

`Seed.follow: bool`, `#[serde(default = true)]`, written only when false; the file version by content (the next free
one at the merge): 19 on this branch (`PROJECT_FILE_VERSION_WAND_FOLLOW`, after save-frame's 18), moved up if another
change takes 19 first. The creation key is `Mask::key_new_seed`, called by the gesture that puts the seed. OTIO: in the mask's `metadata["kt"]` with the wand; the "What OTIO export loses" row of the wand
gains "and whether its seeds follow". The envelope's version is v22 only by content — a wand seed switched off (found-defects 1256: as first built the
flag went out under v14 and a build before this change dropped it on its rewrite; the class of `KT_META_V12`–`V21`); t4809.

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
