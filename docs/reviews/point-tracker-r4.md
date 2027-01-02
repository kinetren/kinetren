# Review: point-tracker at 43a474177ca0c7d9dedf174383d4767238bc0aa5 — revision 4 of the design over the wand (mosh-sharp's, branch `point-tracker-r4-mosh`: one commit on orch `685861ac`) — 2026-12-22, 18:38

Reviewer: spec. Scope: the order of 16:58, item (3), second half, read as a PROPOSE — a revision of a DESIGN — against the owner's A20
(`docs/ktprompts/kkt-26.11.20.txt:31`: "the first two, by default - the most convenient and precise. later the net - a neural net"), his T1 (`kkt-26.11.01.txt:60`), his
«v.3.» (`docs/user-feedback.md:3339`: the design is rewritten on what is built, not closed) and the audit's §4 C (`docs/reviews/changes-audit.md:145-153`,
mine). Nine files over the base, 428 lines added and 228 removed: the change's seven (`design.md` +249/−106, `proposal.md` +37/−54, `tasks.md` +44/−19,
four deltas), the card F-MSK-005 (29), the README row (2). No product line, no row of found-defects. A review by reading: no build, no test run; what ran were
read-only scripts — the deltas of both revisions compared, the numbers searched, the guards on exports. Line numbers are the tip's; the code's are orch
`685861ac`'s. Numbers were not taken.

**Verdict: merge-ok 43a474177ca0c7d9dedf174383d4767238bc0aa5 as a PROPOSE.** No finding. The revision does what the owner chose: each of revision 3's nine
statements is answered by the tree (D0), and every cite I checked holds (section 1). The deltas are four ADDED; from revision 3 one scenario is removed and one
behaviour is reversed, each named on the owner's word; the rest is re-homed or renamed (section 2). The tests' numbers are free; the card and its row are in
order; the merge into orch's tip `367ab85f` is clean, validate 77 of 77 and six guards rc 0, with `why-it-does-not-open` over it (section 3). Owed
before the apply — which waits for wand-follow's s5 and its archive, by the order: **A1** the move of D2 is larger than written; **A2** the point kind's
reference frame has no home in the model; A3 the numbers of t3528 are promises until measured; A4, A5 words.

## (1) The revision against the tree

D0's nine statements, checked at `685861ac`:

1. **The Geometry owner is built.** `"geometry" => ParamOwner::Geometry` (`kt-model/src/links.rs:51`; `to_text` `:71`); `geometry_auto`
   (`published.rs:343-350`); main's automation spec, "The Geometry node leads a link as an effect does" (`openspec/specs/automation/spec.md:1056`); row 838
   fixed, its tests t3267, t3268, t3273, t3274 in the tree; the folder `openspec/changes/archive/2026-12-21-geometry-curves`. So t4255 is released — no test
   of that number in the tree — and revision 3's scenario "A geometry row is linked and read" is gone from the delta: built by another change, named in D0.1.
2. **The matcher is built.** `kt-fx/src/track.rs`, 265 lines; its head: "Callers: the wand's follow pass (`wand_follow.rs`) and point-tracker's runs";
   `ADAPT_AT = 90.0` (`:18`); `Luma { from_rgb, from_rgba, half, cut }`, `Pyramid`, `Template { new, masked, adapt }`, `Found`; t4620 and t4620b
   (`kt-fx/tests/wand_follow.rs:64`, `:109`).
3. **`Seed.follow` is the wand's** (`kt-model/src/mask.rs:131-136`); the tracker's mask gesture is `Mask.attached`.
4–5. **No corner row of the preview exists; a run goes on under a play.** The tracker's controls go to its own row (D4). Revision 3's "stop … on Esc and on
   Play" and "make no progress while the transport plays" are gone from the delta: the owner's rule of 2026-12-06 (`docs/user-feedback.md:3177-3179`: "otherwise
   in the region loop it will never build the cache at all until the user stops"; wand-follow's design `:121-125`, spec-engine's F1 on S3).
6–9. **The wand's files as the design cites them.** `kt-fx/src/wand_follow.rs` 312 lines (`pred` at `:222`); `kt-engine/src/wand_follow.rs` 1165
   (`Config { open, root, executor }` at `:47-54`, `lay_for` `:450`, the analysis size `:518-526`); `wand_paths.rs` (`material_range` `:85`, `warped_range`
   `:98`, `WandPaths` `:195`); `ClipMaskPlan` (`kt-engine/src/video.rs:220`); `kt_media::Quality` (`kt-media/src/lib.rs:49`);
   `PROJECT_FILE_READS = PROJECT_FILE_VERSION_WAND_FOLLOW = 19` (`kt-model/src/project_file.rs:136-138`) — 20 is today's next; `Model::document()`
   (`model.rs:1767`); the masks at a tick share an `Arc` (`mask.rs:919-942`); `Aff`, `Placement`, `geometry_placement` in kt-fx (`geom.rs:111`, `:145`,
   `:193`); the archives `2026-11-25-shared-events`, `2026-11-30-preview-canvas-and-gizmos`, `2026-12-01-magic-wand-mask`.

- **The class walk (D8)** — "an analysis whose result a consumer reads by address": a wand seed's path (a cache — rebuildable, never corrected by hand)
  against a tracker's samples (content — corrected, saved, applied), with loudness, the sync offsets, the peak pyramid and the stabilizer to come placed by
  the same question. The difference is argued from what the thing is.
- **D5's gestures** write ordinary links, one undo step each; a wand's seed rides a tracker by a link on its rows `s<id>.x/.y` — no new field on `Seed`; the
  wand's files are not edited before wand-follow's archive (Migration, Risks).
- **The UI checklist at apply** — one door for one action: the session's buttons in the tracker's row alone, the preview's right click places a point; rule
  22's place order, a section of an existing window and no new one (`src/apps/kt-app/CLAUDE.md:414`); C33 — a stop is shown in the error style with its frame
  and confidence, and stands in the row; R.67 — both ui-reach scenarios carry PATH; invariant 12 — an idle scene with a tracked event and two links.

## (2) The deltas

- **Four deltas, all `## ADDED Requirements`:** `tracking` (the new capability: four requirements, nine scenarios), `automation` (one requirement, three
  scenarios), `project-format` (one, one), `ui-reach` (one, two). Main's specs are not touched before the archive.
- **Against revision 3** (`git diff 685861ac 43a47417 -- openspec/changes/point-tracker/specs/`): one scenario removed — automation's "A geometry row is
  linked and read" (t4255), its subject built by `geometry-curves`; one behaviour reversed — tracking's requirement, "stop … on Play … make no progress
  while the transport plays" → "a job of background class … that goes on under a play and says so in its row". Both are named in D0 on the owner's word. The
  rest: re-homed (`kt-media/tests/tracker.rs` → `kt-fx/tests/` and `kt-engine/tests/`; t3522 to kt-engine), renamed ("Mask follows" → "Attach a mask…"; "the
  preview's corner row" → "the tracker's row"; the plane's "feature matches" → corner matches by the wand's `track::step` with a masked template), and four
  scenarios added — "A document's clone copies no samples" (t4904), "The run yields to a play and is one undo step" (t3522), "kt-cli tracks by the session's
  body" (t4906), "A wand's seed rides a tracker" (t4905). By count: `tracking` 6 → 9 scenarios, `automation` 3 → 3, the other two as they were.
- **The tests.** t3520–t3531 and t4904–t4906 — fifteen, each in a TEST line and in the design's table; none of these numbers in the tree at the base, in
  orch's tip, in the merged trees. t3520 is a guard on the wand's matcher in the tracker's form, expected green today, recorded as a guard's (tasks 2.1).
  Four files are the change's to make (`kt-fx/tests/tracker.rs`, `kt-model/tests/tracker.rs`, `kt-engine/tests/tracker.rs`,
  `kt-engine/tests/tracker_links.rs`); the other three exist.
- **The live scenario** is named `scripts/live/tracker.py` in ui-reach's first TEST line — the form `live-coverage.py` does not read, so it is green before
  the file exists; task 4.2 changes it to `src/scripts/live/tracker.py` when the file lands. No scenario of that name is on disk.
- This change's `ui-reach` delta is ADDED: the title "One hint; an impossible action…" is not this change's — it is shared by `dot-memo-popups` and
  `why-it-does-not-open` alone (that review's A4).

## (3) The card, the merge

- **The card F-MSK-005:** `candidate` → `in-progress`, `we_have: no` → `partial` — the matcher and the follow are the wand's, and the card's new section says
  what "there is no tracking" below means since 2026-12-22; crates + kt-fx, kt-cli; `round`, `point`, `checked`. The README row: `candidate`/`no` →
  `in-progress`/`partial`. `features-index.py` rc 0. The close moves the card's CAPABILITY to `tracking` (task 5.1).
- **No row of found-defects is taken.** The next free after `why-it-does-not-open`'s 1305 is 1306.
- **The merge.** Orch's tip at the verdict is `367ab85f` (18:15: five documents). Into it: clean, tree `d398a4e4`. With `why-it-does-not-open` `be49091f`
  over it: clean, tree `14935913`. On a full export of that tree: `openspec validate --all --strict` 77 of 77 (55 active and 22 specs); six guards rc 0 —
  `features-index`, `live-coverage`, `specs-user-path`, `ktprompts-index`, `capture-guard`, `dist-check` (the export's own script).

## Owed before the apply — after wand-follow's s5 and its archive

- **A1 — the move of D2 is larger than written.** D2 calls the move of `Aff`, `Placement` and `geometry_placement` "a pure refactor … numbers only". As the
  tree stands, `geometry_placement(f: &FxInstance, lead: Option<LeadCtx>, in_size, canvas)` (`kt-fx/src/geom.rs:193-198`) reads kt-fx's `LeadCtx`
  (`conform.rs:22-33`: `view`, `rule`, `raster`) and the conform frame, `conform_dest_in` (`conform.rs:71`); `ConformRule` itself is kt-model's. So the move
  carries `LeadCtx` and that arithmetic too — or the cut is named another way. The callers whose paths change are the walk D2 does not have: kt-fx
  `geom.rs:1009`, `mask.rs:69`, `:421`, `tests/placement.rs:12-32`; kt-app `geomctl.rs:25`, `:222-284`, `:558-603`, `:744`, `layout_tests.rs:15961`,
  `:16444`, `:17149-17191`; and for `LeadCtx`/`ConformRule` — kt-app `app.rs`, `settings_window.rs`; kt-cli `main.rs`, `tests/cli.rs`; kt-engine
  `video.rs`, `video_plan.rs`, `moment_key.rs`, `tests/conform_rule.rs`, `tests/stills.rs`. D2 before task 1.2: what moves, in what order, and the goldens
  named.
- **A2 — the point kind's reference frame has no home.** D2: `rot` is "degrees from the reference frame"; `scale` and `inv.*` are measured from it. The
  model of D1 gives `Plane` a `ref_frame` and `Attached` a `ref_tick` — the point kind nothing. Say which frame it is (the run's first sample? the apply's?)
  and where it is stored; it is in the format (D6), so before tasks 1.1 and 1.4.
- **A3 — the numbers of t3528 are promises until measured.** 0.2 px without the cover, 0.5 px under it, confidence ≥ 70 % — for arithmetic that does not
  exist; the design says so itself (Risks). At the apply the measured numbers go into the row, and a miss changes the spec's numbers by a review — never the
  test by tuning.
- **A4 — a word.** `proposal.md`: "`geometry-curves` (archived 2026-11-21)" → 2026-12-21 — the folder's date; D0.1 has it right.
- **A5 — the new owner's walk.** `ParamOwner::` is read in nineteen files — kt-model `project.rs`, `links.rs`, `published.rs`, `slot_addr.rs` and four of
  its tests; kt-app `camera_editor.rs`, `fx_editor.rs`, `pubparam.rs`, `transition_editor.rs`, `layout_tests.rs`; kt-cli `showcase.rs`; kt-otio `convert.rs`
  and its test; kt-engine `tests/nest_param.rs`; kt-gpu `tests/gpu_render.rs`. The compiler lists each match that needs the `Tracker` arm, and each
  `Mask { … }` and `ClipEvent { … }` literal for the two new fields; one line of the design may say so, the list at the apply's first commit.

## Not verified — what a run would tell

- Everything of the product: the plane's matcher, the session on the pass's reader, the links, the format, the row, the preview, `kt-cli track` — the
  apply's, after wand-follow's archive.
- t3520 green today (the guard); t3528's numbers; t3522's "no frame of the loop is late because of it".
- The live scenario's two paths and their screenshots.
