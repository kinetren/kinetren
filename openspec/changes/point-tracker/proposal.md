# Proposal: point-tracker

> DESIGN, revision 4 (2026-12-22), base orch `685861ac`: proposed anew on top of the wand by the owner's "v.3.
> propose again" (kkt-26.12.20 M10, registry `kkt-26.12.20-index.md`); decided by his A20 (`kkt-26.11.20.txt` line 31). The apply waits for wand-follow's s5, a review of this revision and the orchestrator's word. Tests
> t3520–t3531 — none is taken in the tree, so they stay this change's; t4255 is released (its subject is built by
> `geometry-curves`); new ones from t4904. What `wand-follow` and `geometry-curves` built is named built and is not built
> again (design D0). By mosh-sharp, reading the tree; nothing built or run.

## Why

The owner, `kkt-26.11.01` T1 (line 60; registry `kkt-26.11.01-index.md`): "A cool pointracker, or whatever it is called in AE. And we have nowhere to even apply it, even the property system probably still is not made good, to bind one thing to another and so on. - this is a separate story."

And his A20 (`kkt-26.11.20.txt` line 31): "the first two, by default - the most convenient and exact. later a network - a neural network".

The second half of T1 is answered twice over: links (R.61, F-AUT-008, `src/libs/kt-model/src/links.rs`) let any numeric property follow another by address, and since `geometry-curves` (archived 2026-12-21) the Geometry node is a link owner — `<event>/geometry/<parameter>` (`links.rs:51`, `published.rs:115-125`); the row 838 that revision 3 waited for is fixed. What is missing is still something worth linking to: a point that follows a feature of the picture and keeps its place as data a person can correct, save and apply. Note F-MSK-005 found the trick that decides the design: a track must be an INDEPENDENT entity with an address that a mask, an effect parameter and another event can all read (VEGAS), not a field inside one mask (Premiere/FCP, where "Magnetic Masks are not included in XML exports"); and a broken track is the normal case, so tracking is a session with stops and corrections.

**Why a revision 4.** Revision 3 (2026-11-25) is behind the tree in three places (`docs/reviews/changes-audit.md` §4 C):

- the first half of its task 2.1 is BUILT by `wand-follow` S1 — the luma pyramid and the ZNCC step in `src/libs/kt-fx/src/track.rs` (the design said `kt_media::tracker`, which was never created); its follow and its pass (2.2–2.4) are built too;
- its 3.2 "`Mask.follow`" has a name the wand took: `Seed.follow` (`src/libs/kt-model/src/mask.rs:136`) is the wand's own "a seed follows the picture from its keys";
- its 1.2 "after row 838's class" has waited on nothing since 2026-11-25, and the three other waits of its D11 are over too: `shared-events` (archived 2026-11-25), `preview-canvas-and-gizmos` (2026-11-30), `magic-wand-mask` (2026-12-01 — `mask.rs` is free).

The owner's choice is the rewrite on what is built, not the closing ("v.3. propose again"; A20 is his word).

## What Changes

- **Two tracker kinds behind one address** (the owner, A20: "the first two"): a POINT tracker (AE's, below) and a PLANAR tracker (Mocha's): the person outlines a flat surface with four corners, and per material frame the tracker stores the plane's homography with a confidence, refined over the whole region, not from a few points; a mask of the event may be named as the area to ignore (a hand passing over a sign). Its channels are the four corners, the centre, angle, scale and the homography; Corner pin and "Attach event…" with full perspective are its natural gestures.
- **The matcher is the wand's and is not built again**: `kt_fx::track` — `Luma`, the three-level `Pyramid`, `Template` (`new`, `masked`, `adapt` above 90) and `step` (ZNCC coarse to fine, the parabola) — with the tests t4620 and t4620b (`src/libs/kt-fx/tests/wand_follow.rs`). The tracker calls it with the unmasked template, the form wand-follow S1 kept for this change (`track.rs:1-13`: "Callers: the wand's follow pass and point-tracker's runs"). The plane's matcher — corners, a seeded robust fit, a region refinement with the ignore mask — is new.
- **A run rides the wand's reader and writes project content**: the opener `Config::open`, an event's material window (`wand_paths::material_range`, `warped_range`) and the rule of reading a backward span in forward blocks are the pass's (`src/libs/kt-engine/src/wand_follow.rs`; wand-follow 2.2–2.4). A run is asked by the session, never woken by a build as the wand's paths are, and it reads the NATIVE-size frame where the pass reads its analysis size. The samples go into the event with ONE command (one undo step), never into a cache: a tracker with a manual correction cannot be deleted and built again.
- **The defaults are the most convenient and exact** (the owner): one click places a point with boxes sized to the picture (feature 1/24 of the shorter side, 24–96 px; search 3× with motion prediction); one "Track" runs both directions from the frame under the playhead; matching always on the native-size frame, sub-pixel; the planar kind refines on the full region every frame; the threshold 60 % (point) and 70 % (plane).
- **A point tracker belongs to an event** and holds 1–4 track points. Each point has a feature box and a search box (AE's two rectangles), and per MATERIAL frame a sample (x, y, confidence). Samples are tied to the material, so trims, moves and splits never shift them (the keys' rule, R.33). The samples are one shared table behind a pointer: a document's clone (`Model::document`) copies the pointer, never the samples.
- **Tracking is a session**: from the frame under the playhead, forward or backward, one frame or continuous; it stops by itself when confidence falls below a threshold or at the event's material edge, and on Esc. It goes on under a play at background priority and says so when the play's pressure holds it — as the wand's pass does. Dragging a point on the preview at any frame sets a manual sample and the next run continues from it.
- **The algorithm is deterministic**: the same media, boxes and start frame give the same samples on one machine, and samples within 0.01 px across machines; renders read the stored samples.
- **The result is an address**: every point exposes `x`, `y`, `conf`; two points add `angle`, `scale`; any numeric property can LINK to them — the existing link mechanism with one new owner, `tracker<id>` in a path as `mask<id>` is (`links.rs:52`); the `geometry` owner is built.
- **Apply in one gesture** (AE's "Apply", VEGAS's "Transfer Motion Data"): "Attach event…" (another event's Geometry position — and rotation/scale with two points — follows with the offset kept at the current frame), "Effect centre" (an effect's `_x`/`_y` pair), "Corner pin" (four points → a Corner Pin slot's corners), "Attach a mask…" (a shape mask is carried by the tracker's motion since a frame — `Mask.attached`, the name `Mask.follow` being the wand's; a wand's seed rides a tracker by a LINK on its rows `s<id>.x/.y`, and its own following stays its own), "Stabilize" (the inverse onto the tracked event's own Geometry). Each gesture writes links, visible and removable as links.
- **The session's controls stand in the tracker's row** of the event's effects window (a "Tracking" section), as the wand's switch, progress and lost mark stand in its mask row; the preview carries the points, their boxes and the path, and the drag that corrects a sample. Revision 3's "corner row of the preview" names a widget the tree does not have; one door for one action (ui-reach, "Paired ways of doing one action — one body; an action has one door").

## Capabilities

### New Capabilities

- `tracking`: the tracker entity, track points and samples, the session on the wand's reader, the plane's matcher, its determinism and cost.

### Modified Capabilities

- `automation`: a link may read a tracker's channels; the apply gestures write links.
- `project-format`: trackers raise the file by content.
- `ui-reach`: tracking on the preview and in the tracker's row, the apply menu.

## Impact

- kt-model: `ClipEvent.trackers: Vec<Tracker>` (`TrackerKind::Points | Plane`), its samples behind one pointer; `Mask.attached`; the Geometry placement's numbers moved from kt-fx (`kt_model::placement`, a pure refactor); the link owner `tracker<id>`; link resolution reads samples (linear between material frames); validation; `SetTrackers`.
- kt-engine: the tracker's run on the pass's reader (`Config::open`, the material window, the backward blocks); the plane's matcher over decoded frames (in kt-fx beside `track.rs`); the session's stop rules and progress; a mask carried by a tracker when `ClipMaskPlan` evaluates it.
- kt-app: the points on the preview, the session controls in the tracker's row, the apply menu, i18n ×5.
- Format: version 20 today by content (`PROJECT_FILE_READS` is 19); the apply takes the next free at its moment. A second of samples is one string per point. OTIO: trackers in the clip's `metadata["kt"]` — the row in "What OTIO export loses" (planned since 2026-11-20).
- Not in this change: a tracker on a composition's instance or under a time-stretch effect (the reader's rules for both are the pass's — wand-follow D9.1–D9.3; the tracker takes them in the change after its first apply); a neural tracker (the owner: "later a network - a neural network"); altering the wand's pass.
- Feature note: F-MSK-005 — `in-progress`, `we_have: partial` (the matcher and the follow are the wand's); its "How it fits Kinotrain" says what stands since 2026-12-22.

## Questions to the owner

Decided (2026-11-20, `kkt-26.11.20.txt` line 31, A20, whole): "Q32–Q35 tracker and wand: "the first two, by default - the most convenient and exact. later a network - a neural network"": the point AND the
planar tracker now, a neural one later, the defaults the most convenient and exact. Read again on 2026-11-25: "the first two" are the first two kinds of Q32 (point, planar); where the
controls stand (Q33) his words do not say, the recommended place was taken. His T1 (line 60, whole above) says a tracker must have somewhere to be applied ("nowhere to even
apply it") and calls the property system a story of its own: that system is the links, and the Geometry node is their owner since `geometry-curves`. Decided again (2026-12-21,
`kkt-26.12.20.txt`, "v.3. propose again"): the design is rewritten on what is built, not closed. No open question.
