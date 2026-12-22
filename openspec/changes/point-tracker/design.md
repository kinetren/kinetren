# Design: point-tracker

> DESIGN ONLY, revision 4 (2026-12-22), base orch `685861ac`: proposed anew on top of the wand by the owner's «в.3.
> перепредложить»; his A20 stands (`proposal.md`). Every fact is read from the tree, from `openspec/changes/wand-follow`
> and from `docs/reviews/changes-audit.md` §4 C; nothing is built or run. What may start first is in D11.

## D0. What revision 3 said and the tree answers

Revision 3 (2026-11-25, base `fc60a5d9`) was written before `magic-wand-mask`, `wand-follow` and `geometry-curves` landed.
Nine of its statements, and what stands today:

1. **"The Geometry node lacks a link address on both ends; task 1.2, after row 838's class."** Built by `geometry-curves`
   (archived 2026-12-21): `"geometry" => ParamOwner::Geometry` (`src/libs/kt-model/src/links.rs:51`, `:71`), the node's
   passport and `set_value` as a slot's, its curves in `geometry_auto` (`published.rs:343-350`); the main spec says so
   (`openspec/specs/automation/spec.md:1056`, "The Geometry node leads a link as an effect does"), and row 838 is fixed with
   its tests (t3267, t3268, t3273, t3274). **The owner `geo` and t4255 are gone from this change.** What stays of 1.2 is the
   placement's arithmetic (D2).
2. **"The matcher — `kt_media::tracker`."** Built by `wand-follow` S1 (2026-12-08) in kt-fx, `src/libs/kt-fx/src/track.rs`
   (265 lines), and its head names this change as its second caller: `Luma` (`from_rgb`, `from_rgba`, `half`, `cut`), the
   three-level `Pyramid`, `Template` (`new`, `masked`, `adapt` at `ADAPT_AT = 90`), `Found { x, y, conf }`, and
   `step(p, t, pred, r)`. Tests t4620, t4620b (`src/libs/kt-fx/tests/wand_follow.rs`). **Not built again here** (D3).
3. **"`Mask.follow`."** The name is the wand's: `Seed.follow` (`src/libs/kt-model/src/mask.rs:131-136`, wand-follow 2.1,
   t4621) is "a seed follows the picture from its keys". The mask's gesture here is `Mask.attached` (D5).
4. **"Head controls: the corner row of the preview (`preview-canvas-and-gizmos`)."** That change (archived 2026-11-30) built
   effect handles from declared rows and the preview's zoom and pan; it built no corner row of controls, and the tree has
   none. The wand's controls are in its mask row (wand-follow 3.1: the switch, the progress, the lost mark). The tracker's
   are in its own row (D4).
5. **"The run is an offline job that makes no progress while the transport plays."** The wand's pass runs while playing, at
   background priority, by the owner's rule of 2026-12-06 (spec-engine's F1 on S3). The tracker's run follows it: a
   `Background` job that yields to the play and says so (D4).
6. **"A track is content in the event; the wand's path is a cache."** Both stand, and the difference is the design's (D8).
7. **Sample keys — the material tick on the project's frame grid** (revision 3's D0.5). Stands.
8. **A second of samples is one string** (D6). Stands.
9. **D11's waits.** `shared-events` (archived 2026-11-25), `preview-canvas-and-gizmos` (2026-11-30), MASKS free
   (`magic-wand-mask`, 2026-12-01), row 838 (`geometry-curves`) — all over. What stands: `wand-follow` is active with its s5
   in flight (the live `idle` with three wands on the heavy showcase, D9.4's numbers); the reader this change rides is built
   since its 2.4 (2026-12-20) and its files are its until the archive (D11).

## Context

Read on orch `685861ac`:

- **Links** (`src/libs/kt-model/src/links.rs`, R.61): `CurveSource::Link { path, expr }`, a path
  `"<event>/<owner>/<param>"`; the owners as `links.rs:46-72` spells them — `gen`, `clip`, `geometry`, `mask<id>`,
  `fx<slot>`, `fx<slot>.mask<id>`. Between events the denominator is the timeline tick; a link does not cross a reel
  boundary; cycles are refused; derived sources resolve in `morph_pass` in topological order; curves are compiled once per
  revision (compiled-curves).
- **The wand's follow** (`openspec/changes/wand-follow`, active; its tasks 1.1–3.3 built):
  - the matcher, `kt_fx::track` (D0.2);
  - the follow step, `kt_fx::wand_follow::Follow` (`src/libs/kt-fx/src/wand_follow.rs`, 312 lines): `start(pic, shape,
    seed)`, `step(pic) -> Sample` — the luma plane by the wand's colour space, the pyramid, the prediction by the last step
    (`pred = (bx + vel.0, by + vel.1)`, `:222`), `track::step`, `LOST_BELOW`, the template's adaptation (`Adapt::Relative`
    since t4620b), then the colour re-find that is the wand's own;
  - the pass, `kt_engine::wand_follow::WandFollow` (`src/libs/kt-engine/src/wand_follow.rs`, 1165 lines): parked with no
    clock, woken by a build, Play, pause or a stop; its own source through `Config { open: Open, root, executor }` (`:47-54`),
    each media opened once per look at the wand's analysis size (`:518-526`), dropped after; a backward span reads blocks
    forward and walks them back; a composition's picture composed by an executor of its own (D9.1); a time-stretched event
    read at its source's mapped ticks (D9.3); `lay_for` for an export (`:450`);
  - the material window: `wand_paths::material_range(source_in, start, duration, reversed, step)` (`:85`) and
    `warped_range` (`:98`) — the mapping of a span's ticks to the frames a plan shows;
  - the store, `WandPaths` (`wand_paths.rs:195`): a memo over a disk tier of the persistent cache (`paths/`).
- **Masks** on the preview (shape-masks, archived 2026-12-01): vertices by stable id, `Mask.auto` curves in the owner's
  material domain, `ParamOwner::Mask`; evaluated for a clip by `ClipMaskPlan` (`src/libs/kt-engine/src/video.rs:220`).
- **The Quality of a frame** is its size (`kt_media::Quality { width, height }`, `src/libs/kt-media/src/lib.rs:49`); the
  native size is the source's own.
- **Corner Pin** (F-FX-004) exists (`src/libs/kt-fx/src/video.rs`, `kt-plugins-builtin`); effect centres on the preview are
  numeric pairs.
- **Offline sources** (invariant 5) and the scheduler's `Background` class; the format's highest read version is 19
  (`PROJECT_FILE_READS`, `src/libs/kt-model/src/project_file.rs:138`), chosen by content (`version_for`, `:141`).

## Goals / Non-Goals

**Goals:** AE-class point tracking and Mocha-class planar tracking, both sub-pixel with a confidence; correctable sessions;
one address for every consumer; deterministic samples; nothing the wand built is built again.

**Non-Goals:** 3D camera solve, AI object tracking (a matte, not a transform — F-MSK-005; the owner: a neural one later),
automatic reframe for formats (a consumer later: `frame-format-variants`); a tracker on a composition's instance or under a
time-stretch effect (the reader's rules exist; the tracker takes them in the change after its first apply); any change to the
wand's pass, its store or its row.

## D1. The model

```text
ClipEvent.trackers: Vec<Tracker>                      // empty = not written
Tracker { id: TrackerId(u32), name, kind: TrackerKind, view: (f64, f64) /* the source's view when tracked */,
          threshold: u8 /* conf % */, points: Vec<TrackPoint>, plane: Option<Plane> }
TrackPoint { id: u8, name, feature: Rect, search: Rect, attach: (f64, f64),
             samples: Arc<BTreeMap<Tick /* material, on the project grid */, Sample>> }
Sample { x: f64, y: f64, conf: u8, manual: bool }     // x, y in source pixels of the event's media
```

- Samples are keyed by the material tick on the project's frame grid — the one `clip_source_pts` reads — so split, trim,
  move, reverse and speed need no edit (R.33's representation rule), and a sample stands for exactly the frame the plan
  shows (revision 3's D0.5; variable-rate files have no frame number).
- **The samples are behind one pointer.** `Model::document()` clones the project for a save, an export and a snapshot
  (`src/libs/kt-model/src/model.rs:1767`); a five-minute shot at 60 fps is 18 000 samples a point, and four points would be
  copied by every such clone. `Arc<BTreeMap>` is copied by its pointer; an edit makes a new table (`clone` only when the
  pointer is shared — the masks at a tick are shared the same way, `mask.rs:919-942`). Serialization sees the table, never
  the pointer.
- A split gives both halves the tracker (the same tables; ids of trackers are per event). A pasted event brings its
  trackers. A morpher source swap does not carry them (they describe the original material).
- `validate`: a `Points` kind has 1–4 points and no plane; a `Plane` kind has a plane and no points; rects inside the source
  frame; search ⊇ feature; ids unique in the event.
- The source's size at tracking is kept in the tracker (`view`), for the model knows no source sizes.

## D2. The address

- **The owner:** `ParamOwner::Tracker { id }`, spelled `tracker<id>` in a path — the form `mask<id>` and `fx<slot>` have
  (`links.rs:52-57`), not revision 3's `trk<id>`.
- **Channels per point:** `p<k>.x`, `p<k>.y` — in the CANVAS (−1..1, the space of the Geometry node's `pos_x`/`pos_y`, the
  event's own placement at that tick applied); `p<k>.sx`, `p<k>.sy` — source fractions; `p<k>.conf`. With two points `rot`
  (degrees from the reference frame) and `scale`. With four, `c<k>.x/.y` in 0..1 of the canvas (Corner Pin's rows). For
  Stabilize `inv.x`, `inv.y`, `inv.rot`, `inv.zoom`: the Geometry rows that hold the feature where it stood at the reference
  frame, over the event's own base geometry.
- Between samples linear; outside the nearest; below the threshold the last good sample (extrapolation is an option of the
  gesture, off).
- **The placement's arithmetic moves to kt-model** (`kt_model::placement`, numbers only): the canvas channels and the
  inverse ones are computed by the placement (frame, rule, zoom, turn, anchor), links resolve in kt-model, and kt-fx depends
  on it. Today it is kt-fx's — `Aff`, `Placement`, `geometry_placement` (`src/libs/kt-fx/src/geom.rs:111-193`); kt-fx calls
  the moved function, so there is one arithmetic (R.64's rule). A pure refactor, green before the tracker's first line.
- An expression sees one value; a canvas position under a zoom and a turn needs x and y together — so the channels are given
  in the canvas and the expression keeps a constant offset only (revision 3's D0.2, standing).

## D3. The matcher

**The wand's, not built again.** `kt_fx::track` (D0.2): integer Rec.709 luma, an integer 2× pyramid of three levels, ZNCC
coarse to fine (every position within the radius at the top level, ±2 px below), the parabola through the peak and its four
neighbours, the confidence = peak ZNCC × 100, `Template::adapt` at `ADAPT_AT` (7/8 old + 1/8 new, integers).

What a run adds around it:

- **The frames**: an offline source of the event's media, opened through the pass's `Config::open`, read at the source's
  NATIVE size (`Quality { width, height }` of `info()`) — never the preview's quality and never the pass's analysis size;
  the luma of each frame by `Luma::from_rgba`.
- **The step**: the template is `Template::new` of the feature box at the start frame (unmasked — the form S1 kept for this
  change); each frame, the prediction by the last step as `Follow::step` has it (`wand_follow.rs:222`: constant velocity),
  `track::step` within the search box, `Template::adapt` at `ADAPT_AT`. Whether this loop and `Follow::step`'s inner half
  become one function is decided by who comes second: the tracker's apply is after wand-follow's archive, and then the lift
  is a refactor of the archived code with t4620 and t4620b green.
- **Determinism**: the sums are integers and one division per position is f64 — the same samples on one machine, within
  0.01 px across machines (determinism-relaxed). The stored samples, not a re-run, drive every render.
- **Cost**: a 64×64 feature in a 160×160 search at three levels ≈ 1.5 M multiply-adds per point per frame — milliseconds;
  the decode dominates. A forward run reads frames sequentially (one span; the decode-request-storm rule of reading
  forward); a backward run reads GOP-sized blocks forward and walks them back, as the pass does.

## D4. The session

- **Start:** right click on the preview → "Track point" puts a point at the click with the default boxes (D10); up to four.
- **The controls stand in the tracker's row** — a "Tracking" section of the event's effects window, one row a tracker: ◀◀
  (backward continuous), ◀| (one frame back), |▶, ▶▶, stop (Esc), the threshold, Apply. The wand's row carries its switch,
  its progress and its lost mark in the same window; the place is where a person already reads a following region, and one
  action has one door (ui-reach). The status line says the progress and a stop, as it says the wand's.
- **A run**: a job of class `Background` asked by the session — never woken by a build, as the wand's paths are; it yields
  to a play and says so in the row when the play's pressure holds it (the pass's own words for the same state). It starts at
  the playhead's material frame, keeps its samples in the job, and writes them with ONE `SetTrackers` command at the end or
  at the stop — one undo step; the progress shows live from the job's channel. It stops at a confidence below the threshold
  (the stop frame is shown in the error style with its confidence), at the event's material edge, on Esc; a Play does not
  stop it (D0.5).
- **Correction:** dragging a point at a frame writes a `manual` sample (one undo step); tracking from there continues.
- **The preview draws**: the boxes at the current frame, the path of samples ±2 s as one mesh (built once per revision,
  generation, frame and view — the rule of wand-follow's A1), low-confidence samples red.
- **kt-cli** tracks by one command (`kt-cli track <project> --event <id> --point <k> --from <tick> --both`) and writes the
  project: a script and a test's door to the same body.

## D5. Apply gestures (write links)

| Gesture | Writes |
|---|---|
| Attach event… (choose an event) | its Geometry `pos_x`, `pos_y` (+ `rot`, `zoom` with two points) linked to the channels — `<event>/geometry/pos_x`, the owner `geometry-curves` built — with the expression keeping it where it stands now (`value + offset`; `value * factor`) |
| Effect centre (choose a slot) | the slot's `_x`/`_y` pair linked, mapped into the slot's coordinate space |
| Corner pin | adds a Corner Pin slot (or uses the selected) with its four corners linked to c1..c4 |
| Attach a mask… (choose a mask) | `Mask.attached: Option<Attached { event, tracker, ref_tick }>`: its points are carried by the tracker's motion since `ref_tick` (shift; turn and scale with two points; the homography of a plane), over its own curves, when `ClipMaskPlan` evaluates it. Not `Mask.follow` — that name is the wand's (D0.3) |
| Stabilize | the tracked event's own Geometry rows linked to `inv.*` |

- A **wand's seed rides a tracker by a LINK** on its rows `s<id>.x`/`s<id>.y` (the rows exist since magic-wand-mask): no
  new field on `Seed`; the seed's own following (`Seed.follow`) stays its own and a person turns it off where the link is
  to lead.
- Each gesture is one undo step; the links are ordinary links (visible in the curve editor, removable).

## D6. Format and OTIO

`.ktren`: the next free version by content (`has_trackers()`) — 20 today, for `PROJECT_FILE_READS` is 19; the apply takes
the next free at its moment and the row says which. A second of samples is one string per point
(`"2700000 3000: 0.41321 0.27710 96, …"`), deterministic and git-friendly (R.70's line rule); a project without trackers is
written byte for byte as before.
OTIO: trackers in the clip's `metadata["kt"]`; linked parameters are effect parameters there already; a foreign editor sees
static values (a row in "What OTIO export loses", planned since 2026-11-20).

## D7. Idle

A tracker does nothing until a run; at rest the path mesh is cached; a link reading a tracker is compiled once per revision
(compiled-curves), the per-frame cost is a binary search in the samples. An idle scene with a tracked event and two links
is added to `idle` (wand-follow's t4626 is the pattern).

## D8. Class walk — "a result that must be addressable, not buried in its consumer"

| Analysis | Today's home | Addressable? |
|---|---|---|
| a wand seed's path | a cache of the pass (`WandPaths`, the folder's `paths/`) | no, and rightly: a pure function of frames and keys, rebuildable, never corrected by hand |
| a tracker's samples | the event (this change) | yes, `ParamOwner::Tracker` — they are corrected by hand (`manual`), saved and applied; a cache could be dropped and a correction lost with it |
| sync offsets (F-SPD-004) | sidecar | applied as moves, not linked — fine (a one-time result) |
| loudness (LUFS) | sidecar, shown | not a property — could become a link source later (a level follows loudness) |
| peak pyramid | sidecar | read by meters/waveforms; not linkable — out of scope |
| a stabilizer (F-MSK-006) | later | the same owner kind: `inv.*` is its channel set |
| the plane (D9) | this change | the same owner kind, other params |

The class is "an analysis whose result a consumer reads by address": the tracker is the second member after the Geometry
node (`geometry-curves`), and the difference between a path and a track is the row above.

## D9. The planar kind (the owner's A20)

```text
Plane { quad: [(f64, f64); 4] /* reference corners, source px */, ref_frame: i64,
        ignore: Option<MaskId> /* a mask of the event: the area left out */,
        samples: Arc<BTreeMap<Tick, PlaneSample>> }
PlaneSample { h: [f64; 8] /* reference → frame, h33 = 1 */, conf: u8, manual: bool }
```

Matcher per frame, in the run's direction (all integer luma, the project math; repeatable on one machine, within 0.01 px
across machines):
1. predict H from the last two samples (constant velocity in the homography's parameters);
2. corners (Harris on the integer luma, the strongest 200 inside the warped quad minus the ignore mask, a fixed tie-break
   by position) are matched between the previous and this frame by the wand's matcher — `track::step` with
   `Template::masked` where the ignore mask covers a corner's box;
3. a robust fit: RANSAC with a fixed seed derived from the frame number (deterministic), 4-point DLT, then an iteratively
   reweighted least squares (Huber) over the inliers;
4. refinement on the whole region: an inverse-compositional Lucas–Kanade on the 3-level pyramid minimising the luma
   difference between the reference template (the region at `ref_frame`, `Template::masked` by the ignore mask, adapted at
   conf ≥ 90 as the point template is) and the warped frame; at most 20 iterations per level;
5. confidence = the ZNCC of the warped region against the template × 100.
A manual correction drags one corner at a frame; that sample's H is refitted from the four corners and the run continues
from it.

Channels (`tracker<id>`): `c1..c4.x/.y` (the quad through H), `x`, `y` (its centre), `angle`, `scale`, `h0..h7`, `conf`.
Apply gestures: Corner pin (c1..c4), Attach event… (a Corner Pin on the attached event's picture fitted to the quad — full
perspective), Effect centre (centre), Attach a mask… (D5), Stabilize (the inverse homography onto the tracked event, as a
corner pin of its own picture).

## D10. Defaults — the most convenient and exact (the owner's A20)

| Setting | Default | Why |
|---|---|---|
| point feature box | 1/24 of the shorter side, 24–96 px, centred on the click | big enough to be unique, small enough to be one feature |
| point search box | 3× the feature, moved by the predicted velocity | follows fast motion without a manual box |
| plane | a rectangle drag or four clicks; the quad shown with its grid | Mocha's spline replaced by a quad: a plane is what is tracked |
| "Track" (one button) | both directions from the frame under the playhead to the event's edges | one gesture for the usual case; the four direction buttons stay |
| resolution | the native-size frame, never the preview's | exact |
| sub-pixel | on (parabola for points, LK refinement for the plane) | exact |
| stop threshold | 60 % points, 70 % plane | a plane's ZNCC over an area is higher for the same quality |
| template adaptation | at conf ≥ 90, 1/8 per frame (`ADAPT_AT`) | holds through slow light changes, not through occlusions |

## D11. What is built, what waits, in what order

| Part | Needs | May start |
|---|---|---|
| the matcher (2.1 of revision 3) | — | **built** (wand-follow S1) |
| the Geometry owner (1.2 of revision 3) | — | **built** (geometry-curves) |
| 1.2: `kt_model::placement` moved from kt-fx — a pure refactor | nothing | now |
| 2.3: the plane's matcher over decoded frames, with its fixture (t3528) | nothing: a new file beside `track.rs` | now |
| 1.1, 1.3: the model and the format | nothing (shared-events is archived) | now |
| 2.2: the run on the pass's reader | wand-follow's 2.2–2.4 (built); its files stay its until the archive | after wand-follow's archive, by the order |
| 3, 4: the gestures, the row, the preview | 1.1, 2.2 | after them |

The apply itself waits for wand-follow's s5 and a review of this revision (the order of 2026-12-22).

## Rejected

- **A tracker inside a mask** (Premiere/FCP) — one consumer only (F-MSK-005).
- **Timeline-time samples** — every trim would drift them.
- **An ML tracker** — a matte, not a transform; weights and runtime are a separate decision (the owner: a neural one
  later).
- **Mocha's spline as the planar region** — a quad plus an ignore mask covers it; splines are the masks' job.
- **A tracker's samples as a cache, like the wand's paths** — a path is rebuildable and never corrected by hand; a track
  is corrected, saved and applied (D8).
- **The matcher written a second time in kt-media** (revision 3's plan) — one arithmetic, the wand's (R.64).

## Risks / trade-offs

- **The run touches the pass's reader.** `Config::open`, `material_range` and the backward blocks are the pass's functions
  in its files; a tracker's run calls them and adds none. If wand-follow's s5 moves them, this change's 2.2 takes the moved
  forms — it starts after the archive by the order.
- **Samples behind a pointer** (D1): `Arc` in a document type is new for events (the masks at a tick already share one).
  Serialization is by the table; equality of two trackers is by the table, not the pointer.
- **The format's number moves** (D6): 20 is today's next; two changes in flight may take it first. The apply reads
  `PROJECT_FILE_READS` and adds one; the row says which.
- **A run goes on under a play** (D0.5): the wand's rule, with the same cost — background priority, the play's pressure
  holds it, and the row says so.
- **The plane's refinement is new arithmetic** (D9): no fixture proves it before t3528; the test is written with the
  matcher, red first on a stub.

## The tests

t3520–t3531 are revision 3's and free in the tree; t4255 is released; t4904–t4906 are new. Red first, on the old code,
except where said.

| test | where | what |
|---|---|---|
| t3520 | `src/libs/kt-fx/tests/tracker.rs` | a synthetic target along a known sub-pixel path with noise, 120 frames: every sample within 0.1 px, confidence ≥ 90; backward the same; two runs identical. A guard on the wand's matcher for the tracker's form (`Template::new`, the prediction) — expected green today, and it stands |
| t3521 | `src/libs/kt-model/tests/tracker.rs` | edits never shift samples |
| t3522 | `src/libs/kt-engine/tests/tracker.rs` | the session: an occlusion stops the run, a correction continues it; one undo step a run; the run yields to a play |
| t3523, t3524 | `src/libs/kt-engine/tests/tracker_links.rs` | one track drives three consumers; four points pin, two stabilize |
| t3525 | `src/libs/kt-model/tests/project_file.rs` | round trip of a tracker; one line a second; the older reader refuses naming the version |
| t3526, t3527 | `src/apps/kt-app/src/reach_tests.rs`, live `scripts/live/tracker.py` | track and attach a title by mouse |
| t3528, t3529 | `src/libs/kt-fx/tests/tracker.rs`, `src/libs/kt-engine/tests/tracker_links.rs` | the plane under a known path, with and without the ignore mask; a plane pins a layer |
| t3530 | `src/libs/kt-fx/tests/tracker.rs` | the defaults: one click, one Track, at a low preview quality — the samples equal the native-size run's |
| t3531 | `src/apps/kt-app/src/reach_tests.rs` | track a plane and pin a picture |
| t4904 | `src/libs/kt-model/tests/tracker.rs` | the samples are behind one pointer: a document's clone shares it; an edit makes a new table and leaves the old one whole |
| t4905 | `src/libs/kt-engine/tests/tracker_links.rs` | a wand's seed rides a tracker by a link on its rows, and its own following stays its own |
| t4906 | `src/apps/kt-cli/tests/cli.rs` | `kt-cli track` writes the same samples as the session's run; a render of the project reads them |

A live run is paid for the gesture's hit (a click that places a point, a drag that corrects it, the row's buttons) and the
two paths of the ui-reach scenarios — places never touched live. The arithmetic, the model and the format are the headless
tests'.

## Migration

- The format grows by one version by content; a project without trackers is written as before and read by this build.
- `kt_model::placement` is a move: no number changes (the Geometry tests and the goldens stay green).
- The wand's files are not edited by this change before wand-follow's archive.
- The catalogues gain the tracker's keys in five languages, written together.

## The UI checklist at apply

Items of `src/apps/kt-app/CLAUDE.md`, "Checklist before closing ANY UI item" and "Classes the owner repeated, numbered":

- **One door for one action**: the session's buttons stand in the tracker's row alone; the preview's right click places a
  point as it makes a mask (D4).
- **R.67 — every UI scenario carries a PATH line**: two scenarios in `ui-reach`, and the live scenario
  `scripts/live/tracker.py` is named in the TEST lines as `src/scripts/live/tracker.py` once it is on disk.
- **A test asserts the CONSEQUENCE from where the person acts (R.40)**: t3526 and t3531 drive the clicks, the drags and the
  buttons, and read the title's place and the picture's corners.
- **Localization (R.19)**: every word of the row, the stops and the Apply menu is a key of the five catalogues.
- **Idle (invariant 12)**: an idle scene with a tracked event and two links; no frame is asked at rest.
- **Say where to change it (rule 19)**: a stop names its frame and confidence; a link names its address.
