# Review: wand-follow S4 3.1 — 3a94fdaa (branch wand-follow-s4, on 6a923c53)

Reviewer: spec-features. Scope: the UI (masks.rs row, maskctl.rs overlay and paths, fx_thumbs.rs key), i18n, t4625,
against H23 and kt-app checklist 1–43. The engine side (FOLLOW_REV 2, mask_state, seed_paths) is spec-engine's.

**Verdict: merge-ok 3a94fdaa.** No blockers; four advisories, and the answer to the 3.2 question.

## Checked and fine

- **The switch "Track its region"** (the A2 word, one name with the render phase). It is on by default (rules 4, 27)
  and is a checkbox like its neighbours Invert, Every matching pixel and Fill holes.
  - Off is one step that writes `follow: false` on every seed (t4625 asserts depth + 1).
  - On again keys only a keyless seed, at the cursor. The click is the person's gesture, so rule 25 holds.
  - A track's wand gets no switch: a track's masks have no keys, so nothing can follow (consistent with D5).
- **The progress.** It shows only while the wand is not laid and only while switched on. The repaint runs 4/s only
  then (root rule 12, checklist 35).
- **"Lost at <timecode>"** is in the error style (rule 16). Its hint names the remedy and the click (rules 33, 34), and
  the click seeks.
  - found-defects 1031 is fixed: the curve widget no longer wipes the row's seek.
  - The time is the onset walked from the key, as D5 explains.
- **Overlay.**
  - The seed's key is set at the click (`key_new_seed`).
  - The handle, the contour and a drag's start stand on the path at the frame on screen.
  - A drag keys only the moved seed: the others go back to their keys first, and found-defects 1030 keeps the ring
    drag on the tolerance.
  - The paths are asked once per (owner, revision, store generation). `seed_paths` reads only the in-memory store, so
    the UI thread opens nothing (invariant 5).
- **The path on pause.** It spans ±1 s and is red where lost, with a dot at each key. It passes through the key exactly
  (found-defects 1029, t4622).
- **i18n ×5.** The zh strings bring no CJK glyph that the catalog did not already have, so the subset needs no
  regeneration. Arabic is in the whole-block font.
- **t4625 waits on `kt_time::test_deadline()`**, has a PATH, and drives the real row (the switch, the lost click and
  the path probe). The move to mask_tests.rs is fine: maskctl_tests.rs does not exist, and the spec and tasks now say
  so.

## Advisories

- **A1, the design's promise.** D5 says the paused path is "one mesh per revision (no allocation in draw paths)".
  `draw_paths` builds a `near` Vec and a polyline Vec per seed on every repaint of the overlay. There is no rest cost,
  since nothing repaints at rest, but the text and the code disagree. Either memo the screen polylines per (revision,
  generation, frame, view) or correct the sentence.
- **A2, rule 3, the row's width.** The percent and "Lost at …" appear and disappear in the switch's
  `horizontal_wrapped`, and the percent grows from 1 to 3 digits. In a narrow mask panel the row will wrap and unwrap
  while the pass lays, so the list jumps. Reserve the width of the longest text ("Tracking its region: 100 %"), or give
  the state its own fixed line under the switch while a wand follows.
- **A3, the effect cells re-key on any path.** `fx_thumbs` mixes `WandPaths::generation()` into every scene cell's
  key whenever the scene has a store, so a path landing for event A re-renders the cells of an effects window open on
  event B, which has no wand. This happens only while a pass lays, so it costs nothing at rest. Scope it to scenes
  whose event (or reel) carries a following wand, or note it in the D5 text. Measure it with 3.2's effects-window case.
- **A4, the track's row.** There is no switch and no text, which is fine by rule 33: there is nothing to say that a
  person can act on. If the owner ever asks why a track's wand does not track, the hint of the track's Magic wand item
  is the place for it, not a new line.

## The 3.2 question ("on a track": a track has nothing to follow)

Keep the track's wand in the idle check as a **static** wand. 3.2 measures what a wand costs at rest, and a track's
wand still makes a region every frame, so it still counts. Reword the "Rest costs nothing" scenario: "…a following
wand on an event and a wand on a track (static: a track's masks have no keys, nothing follows there)…". t4626 then
asserts no pass work for the track's wand at all, and no repaint from either.

## Correction (2026-12-09, while settling 3.2): one blocker, B1 — the verdict is now "merge-ok after B1"

**B1, rule 33: the switch reads on where nothing follows.** `for_spans` (wand_follow.rs) lays spans only for an event
whose source is `Source::File` and whose chain has no `warps_time` effect. A wand on a composition instance, or on an
event under a time-warping effect, gets the row's "Track its region" ticked, with no progress and no loss, while its
seeds stand as keyed. The person reads that it tracks.

Fix (design D8.5, task 3.1b): the pass publishes such a wand as `unfollowed` with its reason, and the row greys the
switch with the reason in its hover. This is one catalog key ×5, and t4625 gets a composition instance case.

2.4 (D8.1) then makes both follow through the composed output, and nothing is left unfollowed.

The 3.2 decision is wand-follow design D8, on branch `claude/spec-features-wand-follow-s4-r2` (from orch). A track's wand stays
static, like every track mask, with a hover saying why and where to track. D8 also adds A4's text, which supersedes my
"no text needed".

## Re-check: 3.1b at 5ef0212f (wand-follow-s4b, from orch 71054fcc) — merge-ok 5ef0212f

- **B1 fixed (found-defects 1034).**
  - `followed_file` is the one place that decides a skip. The pass's walk and the row's state both ask it, so they
    cannot disagree.
  - `publish` gives a skipped wand `MaskState::unfollowed` with its reason and reads no frames (t4629: zero reads, and
    the time-warped event published as unfollowed).
  - The row draws the switch greyed and unticked, with "…not tracked yet: its region stays where its points are put"
    as its hint, and shows no progress and no loss mark.
- **D8.4, the track's wand.** It has no switch. Hovering anywhere along the wand's row puts "A track's masks stand
  still: … on its event or on a composition instance" in the status line, after the row's own controls' hints. There
  is no new line (rules 10, 13, 33). t4625 covers the track case and the instance case.
- **The class found on the way is right:** egui never reports a disabled widget as hovered, so every greyed control's
  hint was lost. `hint_into` now also gives the hint of a disabled widget under the pointer (`contains_pointer`
  respects the layers above it), and rule 10 records it.
  - Advisory: with the hints now visible, a disabled control whose hint describes its action rather than why it is
    greyed reads as rule 33 half-done. Walk those hints when one is touched; this does not block.
- i18n: 3 keys × 5 catalogs.
- A1–A3 are recorded under 3.2.
- The t4506 red is from the base and is fixed by 0c09022f.
