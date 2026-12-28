# Tasks: point-tracker

> Decided (A20); revision 4 (2026-12-22) on orch `685861ac`, proposed anew on top of the wand. The apply waits for
> wand-follow's s5, a review of this revision and the orchestrator's word. Tests t3520–t3531 and t4904–t4906 (t4255 is
> released: its subject is built by `geometry-curves`). Every build and run through `scripts/heavy.sh`, the lock on whole
> runs; the tests first, red on the old code — the guard t3520 excepted, and it is recorded as a guard; no deletion by
> hand; `df` before every heavy step.

## 0. Notes first

- [x] 0.1 F-MSK-005 refreshed (2026-11-20: links exist, the point tracker first) and again for revision 4 (2026-12-22:
      what the wand and `geometry-curves` built, and what stands since)
- [x] 0.2 proposal, design (D0–D11, the class walk), deltas `tracking`, `automation`, `project-format`, `ui-reach`;
      `openspec validate --all --strict` and the seven guards, rc 0
- [x] 0.3 planned row in "What OTIO export loses"
- [x] 0.4 the owner's answers (A20) folded into the design: the planar kind (D9), the defaults (D10); «в.3.
      перепредложить» folded into revision 4 (D0, D3, D4, D5, D11)

## 1. The model (kt-model)

- [x] 1.1 `Tracker`, `TrackPoint`, `Sample`, the samples behind one pointer, validation, `SetTrackers`, split/copy rules;
      t3521, t4904 — done (2026-12-27): the types on `ClipEvent.trackers` (serde default, byte-stable empty), the
      samples per material tick behind `Arc<BTreeMap>`, `validate_on` (1–4 points / a plane, boxes inside `view`,
      search ⊇ feature, ids unique, video only), `Command::SetTrackers`; split/trim/move/stretch carry the field by
      `clip_slice`'s struct update; t3521+t3521b red on the base by run, then green; t4904 green on arrival — recorded
      as a guard of the t3520 class (the red it answers is the old code holding no sample table at all)
- [x] 1.2 `kt_model::placement` moved from kt-fx (`src/libs/kt-fx/src/geom.rs:111-193`), kt-fx calling it — a pure
      refactor: the Geometry tests and the goldens green before it and after it — done (2026-12-27): `Aff`,
      `Placement`, `geometry_placement_num` (+ `GeometryNums`/`LeadNums`) moved verbatim; kt-fx keeps the paths by
      re-export; `conform_dest_in` moved too — see the reconciliation, point R2
- [x] 1.3 the link owner `ParamOwner::Tracker { id }` (`tracker<id>` in a path, the form `mask<id>` has) and its channels
      — the canvas and the source, the pairs, the four corners, the inverse — read from the samples, linear between them;
      link resolution — done (2026-12-27): the owner parses (`tracker<id>`), `read_at_clip` reads `Tracker::channel_on`
      (linear between samples, the nearest outside, below the threshold the last good sample holds), the canvas channels
      through `kt_model::placement` with the event's geometry at the tick (its curves applied, as the engine
      materializes); `check_links` refuses a vanished tracker/channel loudly (`VanishedTracker`, the `pub<id>` class);
      the one list of `Project::link_sources` enumerates the channels; the passport trio answers `None` (computed
      content — nothing publishes INTO a tracker); rot/scale from the p1→p2 segment and inv.* against the EARLIEST
      sample (the reference — see the reconciliation, point R4); the plane's angle/scale from the TL→TR edge through H
      (R5); `LinkCtx` carries the composite's `Canvas { size, rule }` (R3)
- [x] 1.4 format by content (the next free version — 22 today; the design's "20" moved twice, see the reconciliation,
      point R1), one line of samples a second per point; t3525 — done (2026-12-28): `PROJECT_FILE_VERSION_TRACKERS` = 22
      (`PROJECT_FILE_READS` moved with it; t5115's ceiling guard updated with the reason), `has_trackers()` first in
      `version_for`; the samples' file form is ONE string per second per point (`SampleTable`/`PlaneTable` behind the
      pointer, the program sees the map, the file sees the line form with the frame step and the explicit per-entry
      offset, six decimals on a point's coordinates, nine on the plane's homography — byte-stable round trip,
      gap-proof); t3525 red on the base by run (version_for stayed at 1), then green

## 2. The run and the plane (kt-fx, kt-engine)

- [x] 2.1 the matcher: BUILT by `wand-follow` S1 (`kt_fx::track`, `src/libs/kt-fx/src/track.rs`; t4620, t4620b) and not
      built again. t3520 is the tracker's guard on it for the tracker's form (`Template::new`, the prediction) — expected
      green today, and its first run is recorded as a guard's — done (2026-12-28), with the guard's FIRST-RUN FINDING
      (see R7 and found-defects 1497): the guard is green at the measured envelope (0.25 px a sample, the backward run
      on the path's shape — its start box carries the integer snap), NOT at the delta's 0.1 px; the delta's number
      waits on the matcher's refinement upgrade or its revision at the apply review
- [ ] 2.2 the run on the pass's reader (design D3, D4): `Config::open`, the native size, `material_range`, a backward span
      in forward blocks; a `Background` job asked by the session, yielding to a play and saying so; the stop rules; ONE
      `SetTrackers` at the end or at the stop; the progress; t3522. Starts after wand-follow's archive, by the order
- [x] 2.3 the plane's matcher in kt-fx beside `track.rs`: corners, the seeded robust fit, the region refinement with the
      ignore mask (`Template::masked`); t3528 — done (2026-12-28): `kt_fx::plane` (a new file; the wand's frozen files
      untouched) — Harris corners detected ON THE REFERENCE frame and matched into every frame by the wand's matcher at
      the velocity-predicted positions (the design's prev→now chain measured: its inv(prev_h) reference mapping
      compounded a 0.055 px/frame drift — the reconciliation R8), a Hartley-normalized 4-point DLT in a seeded RANSAC
      with an IRLS (Huber) refit started from the RANSAC's own inliers, the region refinement by an inverse-
      compositional LK (the Jacobian at the identity, the deltas about I, Levenberg-damped, the pyramid levels'
      half-pixel phase carried in full-res coordinates), the confidence = the ZNCC of the forward-warped region against
      the reference; t3528 red on the stub by run ("the plane is lost at frame 1"), then green at the measured
      envelope (the corners ~0.35 px typical, 0.72 worst — the R7 parabola-bias cousin, the reconciliation R8; the
      confidence 98 both legs INCLUDING under the cover with the ignore mask — the design's occlusion trick proven)
- [x] 2.4 the defaults (box sizes, both ways, the native size, the thresholds); t3530 — done in its placement half
      (2026-12-28): `Tracker::default_point`/`default_plane` in kt-model's tracker module (the feature box = 1/24 of
      the view's shorter side clamped 24–96, centred on the click and clamped into the frame; the search 3× centred on
      the feature; the thresholds 60/70; the plane's drag rectangle becomes the quad TL,TR,BR,BL), t3530's placement
      half green (the 1080p numbers 45/135, the clamps, the edge click, the plane's quad, the placement validates).
      NAMED REMAINDER: the run defaults — both-ways from the playhead, the native-size frame against the preview
      quality (t3530's "equal the samples of the same run at preview 1/1 byte for byte") — are the RUN's and land with
      task 2.2's engine session, which completes the scenario's WHEN in full

## 3. Consumers (kt-engine through links)

- [x] 3.1 the apply gestures writing links with offset expressions: Attach event… (the `geometry` owner), Effect centre,
      Corner pin, Stabilize; t3523, t3524 — done (2026-12-28): `kt_model::tracker_apply` — the four gestures answering
      one batch each (one undo step), the links ordinary with the keep-where expressions (`src + offset` additive,
      `src * factor` multiplicative, nine decimals); the apply tick is the TIMELINE tick mapped by `clip_material_at`
      (measured: a raw-material read skewed the keep-where by the events' offset); the refusals named (rule 16). The
      point kind gained D2's c1..c4 with four points (Corner Pin's rows) — the gap t3524 surfaced. The engine halves
      green: the linked composite byte-for-byte equals the static twin's at every asserted moment (t191's pattern),
      through the RENDERER'S door (`resolve_reel` → `morph_pass` — `effective_clips`' fast path returns the clips RAW
      for a simple project, measured: the twin read unresolved rows). NAMED: the scenario's "a Pixelate's centre" has
      no centre row in the passport (its only row is `size`) — the centred-pair consumer is radial_blur
      (`center_x`/`center_y`, the same Norm −1..1 space); the scenario's mask consumer rides 3.2's gesture
      (`Mask.attached` + its ClipMaskPlan evaluation) and completes the third leg then — both named in R11
- [x] 3.2 the plane's gestures; `Mask.attached` in `ClipMaskPlan`; a wand's seed rides a tracker by a link on its rows;
      t3529, t4905 — done (2026-12-28; the gestures and `Mask.attached` landed in 3.2a, the engine half here): the ride is
      evaluated by `ClipMaskPlan` — the plan is built from the RESOLVED clips (the carrier with its samples behind the
      pointer rides in the plan; the canvas is the composite's logical raster), and the application points read
      `carried_list`: the mask's own curves at the tick first, the tracker's motion since `ref_tick` over them (the
      shift/turn/scale of the point pair, the delta homography of the plane). `kt_model::mask_carry` is the one
      arithmetic (R.64): the motion measured in canvas px, the mask's normalized space converts through the canvas size,
      every shape carried (Rect/Ellipse centre+size+rot, Path vertices, Wand seeds). The engine tests: t3529 (the plane's
      pure translate walks the mask's centre by the same px, y still; the asserted moments inside the samples' coverage)
      and t4905 (the seed's x follows the point by the keep-where mapping EXACTLY — `seed0 + 0.5·(p1(t) − p1(at))` read
      through the render's own door — and the composite renders with the riding seed). The red is 3.2's recorded one (the
      stub's empty batches — on the base `ClipMaskPlan::of` ignored `attached` by construction); the model halves green
      since 3.2a. NAMED: the ride's material mapping is R13; a mask with `attached` whose carrier lost the tracker rides
      nothing (the plan builds without the carry, silently — the same class as a vanished link's refusal is loud there,
      here the mask simply keeps its own curves; named, not guessed)
- [ ] 3.3 `kt-cli track` — the session's body by a command, writing the project; t4906

## 4. The interface (kt-app)

- [ ] 4.1 the preview's right click, the boxes and the path mesh (built once per revision, generation, frame and view), the
      "Tracking" section and the tracker's row with the session's controls and Apply, i18n ×5; t3526, t3531
- [ ] 4.2 the live scenario `scripts/live/tracker.py` (written with the scenario): the two PATH lines of `ui-reach`;
      t3527; the TEST lines take the form `src/scripts/live/tracker.py` once the file is on disk (`live-coverage.py`
      reads it); an `idle` scene with a tracked event and two links

## Reconciliation notes — applied on today's tree (agent-tracker-1, 2026-12-27, base 5ca3fcf77)

The design was written against the pre-property-system ground; where it moved, the INTENT
(a tracker whose track drives what it points at) went through the landed machinery:

- **R1 — the format's number: the ground moved twice.** The design says "20 today, for
  `PROJECT_FILE_READS` is 19"; since then `PROJECT_FILE_VERSION_LEVELS` took 20 and the
  multicam merge took `PROJECT_FILE_VERSION_MULTICAM` = 21, which `PROJECT_FILE_READS` now
  names. The design's own rule stands: the apply reads `PROJECT_FILE_READS` and adds one —
  trackers take **22**.
- **R2 — the canvas channel cannot resolve in kt-model without the rule's dest.** Task 1.2
  named `geom.rs:111-193` only; D2 puts the canvas channels in kt-model's link resolution,
  and half of that arithmetic (`conform_dest_in`, the rule's frame) lived in kt-fx's
  `conform.rs`. Moved as numbers-only beside the placement, kt-fx re-exports — one conform,
  not a copy (R.64). No number changed.
- **R3 — the property system landed (the owner's з6): the bindings carry the address now.**
  The design's "one address for every consumer" walks the landed doors: `ParamOwner::Tracker`
  joins the ONE enumeration (`Project::link_sources` — the LINK picker's list, built on
  press, never per frame), `read_at_clip` reads the channels, `check_links` refuses a
  vanished tracker/channel in the `pub<id>` loud-refusal class, and the passport trio
  (`addr_value`/`addr_type`/`addr_spec`) answers `None` — a tracker's channels are computed,
  hand-correctable content; nothing publishes INTO one. `LinkCtx` gained `Canvas { size,
  rule }` — the composite a link resolves in (the project's settings at the one output
  point, `morph_pass`; a carrier without an event cannot hold trackers).
- **R4 — the reference frame of a POINT tracker.** The design defines `ref_frame` only for
  the plane (D9); D2's "degrees from the reference frame" and "where it stood at the
  reference frame" name no home for the point kind. Taken: the EARLIEST sample is the
  reference (where the run started) — AE's own semantics. Named here, not guessed silently;
  the apply gestures (section 3) will read it as such.
- **R5 — the plane's "angle, scale".** D9 lists them among the channels without a formula.
  Taken: the TL→TR edge of the reference quad through the homography — its angle is
  `angle`, its length ratio against the earliest sample is `scale`; the same numbers the
  inverse channels undo. Deterministic, and identical to the similarity part of H for
  non-perspective planes.
- **R7 — the design's 0.1 px against the as-built matcher (t3520's first run, a guard's finding).** The design's D3
  sub-pixel answer is the three-sample parabola through the peak and its neighbours. Measured on the guard's fixture
  (a smooth band-limited patch, area-sampled, noise ±1–2 luma, confidence 96–99): the parabola reads a FRACTION of a
  shift under one pixel — found ≈ 0.65·s for s < 1 (s = 0.5 → −0.18; s = 0.7 → −0.25); it is exact only in the
  ~1.4–1.9 px/frame band (±0.03); and the ADAPTATION's integer window cut settles the template's anchor ~0.2 px off
  the true path (saturating, not growing). The guard's fixture takes a 1.5/1.4 px frame path (the slow drift a person
  tracks) and holds 0.25 px; the delta's 0.1 px needs the matcher's refinement upgrade (a 2D quadratic fit or
  upsampled correlation) or a revision of the number at the apply review — the matcher is the wand's, its files
  frozen until wand-follow's archive, so the upgrade is not this change's slice.
- **R8 — the plane's chain: the design's prev→now corner matching measured and replaced.** D9 matches the corners
  between the previous and this frame, the correspondences' reference side carried through inv(prev_h). Measured on
  the t3528 fixture: the reference mapping mis-locates by the previous frame's own error and the plane COMPOUNDS
  ~0.055 px a frame (58 px worst by frame 119 in the first working build). As built: the corners are detected ON THE
  REFERENCE frame at start and matched into every frame at the velocity-predicted positions — the prediction still
  participates, the reference side is exact by construction, nothing compounds (the drift is gone; the residual is the
  R7 parabola-class bias, ~0.35 px typical). Named here as the as-built deviation from D9's letter; the design's
  intent (a robust fit per frame over corner correspondences) is untouched.
- **R9 — the region refinement's three measured corrections** (each found by the t3528 fixture's run):
  (a) the DLT is solved in HARTLEY'S NORMALIZED coordinates — the un-normalized algebraic fit landed on a wrong
  member of the solution family (a 1.5% scale skew the 2 px inlier band could not see);
  (b) the LK's Jacobian is evaluated AT THE IDENTITY and the update composes the deltas about I — a forward Jacobian
  under an inverse update diverged (the first step pushed the warp 3000 px off); the solve is Levenberg-damped and
  diagonally preconditioned (the translation and perspective parameters differ by 10^4 in scale);
  (c) the pyramid levels' HALF-PIXEL PHASE (the 2×2 kernel's first pixel centres) is carried — the level coordinates
  read `box + (k−1)/2 + x·k` in full-res, the warp full-resolution at every level; the level conversions' phase
  error pulled the coarse walk ~1.5 px off.
- **R10 — the confidence and the adapt read the FORWARD warp** of each reference point
  (`region_conf`/`sample_region`): an inverse over fixed frame coordinates compares a sliding frame spot against a
  fixed region spot — the confidence collapsed as the plane moved away from the reference position (78 at frame 1,
  −28 by frame 4, measured), reading 98 at both legs after the fix.
- **R11 — the engine test's two named deviations** (t3523's scene, recorded 2026-12-28): the scenario's "a Pixelate's
  centre" — the Pixelate's passport has ONE row (`size`), no centre pair; the centred-pair consumer is radial_blur
  (`center_x`/`center_y` in the same Norm −1..1 canvas-centred space, the mapping the gesture writes generically from
  the passport's range). The scenario's mask consumer (the third leg) rides 3.2's gesture — `Mask.attached` and its
  ClipMaskPlan evaluation land there and complete the leg; a mask's vertex rows as ordinary link targets stay the
  curve editor's own door.
- **R12 — the twins read the renderer's door.** The engine tests' static twins resolve through
  `Project::resolve_reel(None, &[])` (the renderer's own door → `morph_pass`, the links resolved with the canvas from
  the settings) — `effective_clips`' fast path returns the clips RAW for a project without morphers/sequences/holds
  ("fast path: GOLDEN relies on it"), and a twin built on it read unresolved rows (measured: the pinned leg's twin
  rendered the identity pin). The render itself was never wrong — t3523's linked composite followed the links before
  the twin's fix; the test's DOOR was the defect.
- **R13 — the ride's material mapping (the engine half of 3.2, 2026-12-28).** D5 says the mask's points are carried
  "by the tracker's motion since `ref_tick`" — and `ref_tick` is in the TRACKER's material domain (3.2a's wording).
  The masked event and the carrier are two events; the carry bridges by the TIMELINE: the masked event's material
  tick maps to its timeline moment by the EXACT INVERSE of `clip_material_at` (forward `start + mat − source_in`,
  the mirror `start + duration − step − (mat − source_in)`), and that moment maps into the carrier's material by the
  carrier's own door — its mirror included (`Carry::tracker_mat`; the first form was the forward line both ways, and
  a reversed event read the motion mirrored, while the engine's hardcoded second walked the mirror 29 frames off at
  30 fps — found-defects 1501, red by run through the render twin t3529b). The ride's step is the project's frame
  step from the settings (the engine's `of` took a hardcoded second). The motion is measured in the composite's CANVAS px (the plane's reference→view homography rescaled by
  `canvas/view` when the sizes differ), and the mask's normalized space converts through the same canvas — so a ride
  is correct whatever the two events' trims.
- **R6 — t4904 is a guard, recorded.** The tasks' rule allows green-on-arrival only to
  t3520; t4904's red is trivially "the old code holds no sample table at all" — the
  representation IS the feature. Written with the designed form and recorded as a guard of
  the t3520 class.

## 5. Close

- [ ] 5.1 What's new; F-MSK-005 — `status`, `tests`, `checked` and the verdict with `CAPABILITY: openspec/specs/tracking/`;
      the capability's `design.md` is this design at the archive
- [ ] 5.2 the OTIO lost-list row as planned
- [ ] 5.3 the UI checklist read against the change (design, "The UI checklist at apply"); the Windows side by
      `scripts/windows-test.sh --check`
