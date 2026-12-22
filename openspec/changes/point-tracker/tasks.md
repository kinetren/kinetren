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

- [ ] 1.1 `Tracker`, `TrackPoint`, `Sample`, the samples behind one pointer, validation, `SetTrackers`, split/copy rules;
      t3521, t4904
- [ ] 1.2 `kt_model::placement` moved from kt-fx (`src/libs/kt-fx/src/geom.rs:111-193`), kt-fx calling it — a pure
      refactor: the Geometry tests and the goldens green before it and after it
- [ ] 1.3 the link owner `ParamOwner::Tracker { id }` (`tracker<id>` in a path, the form `mask<id>` has) and its channels
      — the canvas and the source, the pairs, the four corners, the inverse — read from the samples, linear between them;
      link resolution
- [ ] 1.4 format by content (the next free version — 20 today), one line of samples a second per point; t3525

## 2. The run and the plane (kt-fx, kt-engine)

- [ ] 2.1 the matcher: BUILT by `wand-follow` S1 (`kt_fx::track`, `src/libs/kt-fx/src/track.rs`; t4620, t4620b) and not
      built again. t3520 is the tracker's guard on it for the tracker's form (`Template::new`, the prediction) — expected
      green today, and its first run is recorded as a guard's
- [ ] 2.2 the run on the pass's reader (design D3, D4): `Config::open`, the native size, `material_range`, a backward span
      in forward blocks; a `Background` job asked by the session, yielding to a play and saying so; the stop rules; ONE
      `SetTrackers` at the end or at the stop; the progress; t3522. Starts after wand-follow's archive, by the order
- [ ] 2.3 the plane's matcher in kt-fx beside `track.rs`: corners, the seeded robust fit, the region refinement with the
      ignore mask (`Template::masked`); t3528
- [ ] 2.4 the defaults (box sizes, both ways, the native size, the thresholds); t3530

## 3. Consumers (kt-engine through links)

- [ ] 3.1 the apply gestures writing links with offset expressions: Attach event… (the `geometry` owner), Effect centre,
      Corner pin, Stabilize; t3523, t3524
- [ ] 3.2 the plane's gestures; `Mask.attached` in `ClipMaskPlan`; a wand's seed rides a tracker by a link on its rows;
      t3529, t4905
- [ ] 3.3 `kt-cli track` — the session's body by a command, writing the project; t4906

## 4. The interface (kt-app)

- [ ] 4.1 the preview's right click, the boxes and the path mesh (built once per revision, generation, frame and view), the
      "Tracking" section and the tracker's row with the session's controls and Apply, i18n ×5; t3526, t3531
- [ ] 4.2 the live scenario `scripts/live/tracker.py` (written with the scenario): the two PATH lines of `ui-reach`;
      t3527; the TEST lines take the form `src/scripts/live/tracker.py` once the file is on disk (`live-coverage.py`
      reads it); an `idle` scene with a tracked event and two links

## 5. Close

- [ ] 5.1 What's new; F-MSK-005 — `status`, `tests`, `checked` and the verdict with `CAPABILITY: openspec/specs/tracking/`;
      the capability's `design.md` is this design at the archive
- [ ] 5.2 the OTIO lost-list row as planned
- [ ] 5.3 the UI checklist read against the change (design, "The UI checklist at apply"); the Windows side by
      `scripts/windows-test.sh --check`
