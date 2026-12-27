# Proposal: wand-rework

> DESIGN ONLY (propose draft, 2026-12-25, base orch `7f179cd8`). The owner's з1 of the round of 2026-12-25
> (verbatim, `docs/user-feedback.md`): «По поводу magic wand - оно работает отвратительно, и кстати - очень
> неудобно с ней работать и не понятно как». Nothing built here. It stands on `wand-follow` — S1–S3b, S4 and
> D10's 4.1/4.3 are built; its open tasks 4.2 (Loading's word), 4.4 (the picture's corner line), 4.5 (the bell),
> 4.6 (the idle) and 4.7 (the live `wand_states`) are THE FLOOR of this change: the states' places are designed
> there (D10, the owner's C33) and are not proposed again. Tests t4850–t4859 (features-slow's block; renumbered
> at the apply on a collision, as the registry says).

## Why

The owner asked for a "нормальный magic wand который работает в реальном времени" (H23, kkt-26.12.05 line 27);
wand-follow built the follow, and with the follow in his hands he says the wand «работает отвратительно», is
«очень неудобно» and «не понятно как». Three complaints in one line, and each is a mechanism in the tree, not a
mood (the design's diagnosis names every place):

- **The result breaks where the follow ends.** The region is grown, at every frame, from the colour read at the
  seed's position on THAT frame (`src/libs/kt-fx/src/wand.rs:262`, `seed_colour` in `contours`). A followed seed
  that is lost holds its last good position (wand-follow D1.4) — the place where the object WAS — so from the loss
  to the span's end the seed stands on whatever the picture now shows there, and the mask floods that foreign
  colour: the car leaves and the mask eats the road for the rest of the shot. And a loss never ends: D1.4 holds
  the seed to the span's end, so every occlusion (a car behind a pole, two frames of a whip pan) is a dead loss
  the person must key around by hand.
- **The gestures have traps.** The tolerance ring's handle stands `8 + 0.9·tol` px from the seed
  (`src/apps/kt-app/src/maskctl.rs:216-218`, `:350-352`): at tolerance 0 it is 8 px away — inside the seed's own
  grab zone, and the nearest handle wins (`:992-998`), so widening a too-tight wand drags the SEED off the object
  and silently keys it there (every drag tick writes the model, `:1336-1363`). Every one of those ticks publishes
  a build; the path key carries the tolerance (`src/libs/kt-engine/src/wand_paths.rs:139-158`), so the whole path
  re-keys and re-lays, and while it lays the frame under the playhead has no picture (wand-follow D4,
  no-partial-picture): the person dials the tolerance and his picture flickers to Loading.
- **The flow is invisible.** The armed wand's gestures are said only when the pointer is over the picture
  (`maskctl.rs:1006-1024` puts the hints under `resp.hovered()`); its switch, its tolerance number and every state
  word live in a row the gesture does not open (the Geometry node's Masks group, `src/apps/kt-app/src/masks.rs`);
  and at this tip a waiting frame says bare «Loading…», a loss and a stop stand nowhere but that buried row
  (wand-follow 4.2/4.4/4.5 — the floor). A word that says nothing where the person looks is the C33 class.

## What Changes

- **The region grows from the seed's own colour class, never from a foreign colour.** At a frame whose path
  sample says the step found no pixel of the seed's class (a carried position, a lost run), the seed gives NO
  region there — the mask is honestly absent, and the corner line (4.4) says why. The light promise is kept: the
  class moves as the follow's template adapts, as it does today. A static wand (follow off) and a track's wand
  read the colour under the point as before — their per-frame read IS their behaviour.
- **A loss can end.** After a loss the step keeps looking, within its own search box, at each frame; when the
  matcher and the colour clear the bars again for two frames running, the seed follows on from there. The samples
  between stay lost; the row keeps the earliest loss; the picture's line (4.4) stands only inside the lost run the
  frame on screen is in. Occlusions cure themselves; a far re-entry stays the person's key (the documented flow).
- **The click shows its region at once.** A seed at its own reference frame is answered from the key alone — the
  position IS the key — so the frame under a click, a correction or a key drag is complete without the store, and
  the Loading belongs only to frames off the keys. A build published inside an open mask gesture starts no look;
  the gesture's end lays the exact key once.
- **A drag previews on held paths.** While a tolerance, space or seed drag of a wand is live, seed positions may
  be read from the held path of the same reference (the exact key lays at the gesture's end): the person sees the
  dial's effect per frame with no flicker; the export always lays the exact key. A seed drag shows its region live
  from the preview's own last picture and writes the model ONCE, at release — one build, one path lay, one undo
  step, one key.
- **The ring leaves the seed's zone.** The tolerance handle keeps a minimum screen distance from the seed's grab
  zone, and the drag starts from anywhere on the ring's circle, not only from the dot.
- **The armed tool says its gestures.** While a mask tool is armed, its gestures stand in the status line's MODE
  slot (the existing priority hover → mode → message → standby) — not only under the pointer. The seed's hint
  says what the drag does: a key on this frame.
- **The mixed case names each cause.** `stopped_at` stands beside `lost_at` (the review's variant (а), named in
  `masks.rs:350-362` as the later feature): a tracking loss at T1 and a stop at T2 say their own words in the row
  and on the picture's line — today the one line names the earlier time under whichever word comes first.
- **Not here:** the states' places (row, corner line, Loading's word, bell) — wand-follow's open 4.2/4.4–4.7, the
  floor; a neural tracker (A20); any new window, panel or strip (the owner's з5 prohibition; rule 22); a change of
  the follow's on-by-default (H23).

## Capabilities

### Modified Capabilities

- `video-fx`: the wand's region at frames its seeds follow — one colour class for the follow and the region, no
  region from a foreign pixel, a lost run that can end in a re-find, the reference frame complete from its key,
  the gesture's preview on held paths.
- `ui-timeline`: the wand's gestures on the picture — the ring's grab clear of the seed, a drag from the circle,
  a seed drag that keys once at release, and the armed tool's words in the mode slot.

## Impact

- kt-fx: `wand_follow.rs` — the sample's `found` fact, the re-find after a loss; `wand.rs` — the region gated by
  the seed's class on followed frames (`FOLLOW_REV` 3: the store lays again; the value's bytes change by one flag).
- kt-engine: `wand_follow.rs` — a reference frame answered from the key, no look inside an open gesture, the loss
  runs published beside the earliest (`WandFollow::state_at_frame`); `wand_paths.rs` — the held path of the same
  reference for a gesture's preview; the export's `lay_for` untouched (exact keys).
- kt-app: `maskctl.rs` — the ring's minimum offset, the drag from the circle, the seed drag's single write at
  release with the live region from the preview's picture, the mode-slot hint while armed; `masks.rs` — the row's
  words for the mixed case (`stopped_at`); the five catalogues (`hint_seed` reworded, the mode hint new — shown
  by the live scenario's screenshots per C33, never asked).
- What's new (kt26.12): one line — the wand keeps its region to the object's colour (a loss empties the mask
  instead of flooding the shot), an occluded object is picked up again by itself, a click shows its region at once
  without a flash, and the tolerance ring is grabbed from the circle.
- The owner's check row and the feature card `F-MSK-010`'s line are written with the code (task 4.2), the
  orchestrator numbers the row.
