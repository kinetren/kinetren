---
id: F-MSK-010
title: A wand that follows the picture — the seeds carried over time, the region found again on every frame
status: done
priority: B
cost: M
category: masks/shapes
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: yes
crates: [kt-model, kt-fx, kt-engine, kt-gpu, kt-app, kt-time, kt-cli]
invariants: [4, 5, 7, 11, 12]
ui_rules: [4, 12, 16, 27]
round: kkt-26.12.05
point: H23
tests: [t4620, t4620b, t4621, t4622, t4622b, t4623, t4624, t4624b, t4625, t4626, t4626b, t4627, t4628, t4629, t4631, t4635, t4636, t4807, t4808, t4809, t4810, t4811, t4812, t4817, t4818, t4819, t4820, t4821, t4822, t4823, t4824, t4825]
depends_on: [F-MSK-008, F-MSK-005]
checked: 2026-12-28
---

# F-MSK-010 — A wand that follows the picture — the seeds carried over time, the region found again on every frame

## Essence

The editor clicks once on a shirt, a car or the sky at one frame of a moving shot, and the mask holds that
object for the whole event. Nobody keys the click point frame by frame. The owner, `kkt-26.12.05.txt` line 27
(H23): "я имел ввиду нормальный wagic wand который работает в реальном времени... ты пользователю предлагаешь
каждый кадр выделять?" The built wand (F-MSK-008) recomputes its region every frame, but from seeds that stand
still unless keyed: over a moving shot the click point falls off the object.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| After Effects | 26 | Roto Brush 3: base frame, span, Freeze | strokes on a base frame propagate frame by frame inside a span (20 frames by default, edges dragged); Freeze caches the propagated segmentation, and the matte can still be refined without propagating again (src 1) |
| DaVinci Resolve | 21 | Magic Mask (2): strokes/clicks, Track Forward/Reverse, reference frames | the strokes themselves are tracked forward and backward and their positions per frame are cached; dragging a stroke at a frame makes a REFERENCE frame that overrides the track there; one-frame tracking for hard motion; "Clear Selected Track Data" (src 2) |
| Adobe Premiere | 26 | Object mask | a click selects an object, tracked forward/backward by a model [NOT VERIFIED live] |
| Final Cut Pro | 12 | Magnetic Mask | AI isolation with an analysis pass over the clip [NOT VERIFIED live] |
| VEGAS Pro | 2026 | AI Smart Masking | AI segmentation tracked through the event [NOT VERIFIED live] |

## The trick behind it

**1. What is tracked is the person's CLICK, and the matte is re-derived from it per frame.** Resolve caches
the strokes' positions per frame and keeps them apart from the reference frames (where the person dragged a
stroke). Repeatability comes from the reference frames, speed from the cache (src 2). A correction is "drag
the click at this frame"; it never repaints a mask.

**2. The work is a pass in time order, and its result is a cache.** Propagation needs the previous frame's
answer, so every tool runs an analysis pass from a base or reference frame, forward and backward, and keeps
the result. AE's Freeze names that cache (src 1); Resolve's tracked frames are the same thing. Random access
(scrub, render) reads the cache; what is not analysed yet is shown as such.

**3. A colour seed sits where a point tracker cannot hold.** A wand is clicked into a FLAT area (a shirt, the
sky), and a flat patch has no texture for template matching. What has texture is the region's EDGE. So the
carrier to track is the seed's whole region box (its outline against the surroundings), and inside the box
moved to the next frame the seed is found again by colour. This is the detail neural tools hide and a plain
point tracker gets wrong.

## Pros

- One click holds a moving object: the owner's "в реальном времени" without a network.
- Corrections are ordinary seed keys (reference frames); nothing new to learn.
- The region stays exact per frame (F-MSK-008); only the seed's position comes from history.

## Cons

- A pass in time order over the event: a cost once per edit of the seeds, shown with progress.
- An object that leaves the frame or is hidden loses its seed; the loss must be said at its time.
- On a composition's instance the pass composes the instance's picture and reads it back once per frame of the instance's own time — slower than a file's pass, and the person meets that on the first play (wand-follow D9). An event under a time-stretch effect (Slowed, Slowed+Reverb) follows in its source's frames, as a file does, with nothing composed. A track's wand never follows: a track's masks have no time (wand-follow D8).

## What users say

NO QUOTES: the 2026-12-05 search read Adobe's Roto Brush help and Adobe community threads on re-propagation
(src 1), and Blackmagic's forum and manual pages on Magic Mask tracking (src 2). The thread texts were seen only
as search snippets, so nothing is quoted verbatim. The owner's words are in "Essence".

## How it fits Kinotrain

CAPABILITY: openspec/specs/video-fx/
- The built chain: `Seed.follow` on a wand's seed (`src/libs/kt-model/src/mask.rs`); the follow step — `point-tracker` D3's matcher — in `src/libs/kt-fx/src/track.rs`;
  the pass, a Background job with sources of its own, in `src/libs/kt-engine/src/wand_follow.rs` and its cache in `src/libs/kt-engine/src/wand_paths.rs`;
  a composition's picture through one door, `VideoGpuExec::wand_picture` (`src/libs/kt-gpu/src/engine.rs`). The decisions: the change `wand-follow`'s
  design (D1–D10), in `openspec/changes/wand-follow/design.md` until it is archived. Invariants 4, 5, 11, 12; UI rules 4, 12, 16, 27.

## Estimate

| What | Answer |
|---|---|
| Scope | M |
| Where | kt-fx (the follow step), kt-engine (the follow job, the path cache, the order), kt-model (one flag on a seed), kt-app (the seed path, the lost mark, progress) |
| Project format | a seed's `follow: false` only, by content |
| Tests | a moving disc followed from one click; a reference key re-follows; loss said; cache and idle |
| Depends on | F-MSK-008 (done); the matcher of F-MSK-005 (built here first if `point-tracker` has not landed) |
| Breaks compatibility | no |

## Verdict

Done as `wand-follow` (2026-12-20; tasks 1.1–3.1b in the orchestrator's tree, 3.2 and 3.3 with them). Each seed is
carried by its region's box (ZNCC over the edge texture) and found again by colour inside it. The pass runs in time
order from the seed's keys — the reference frames — behind the play, in a Background job with sources of its own, and
its path is a cache keyed by what determines it, with a disk tier. A wand follows on every event: a file, a generator,
a title; under a time-stretch effect, in its source's frames; on a composition's instance, in the composed picture (one
composite and one readback a frame of the pass — slower than a file's, and the first play shows it); an event inside a
composition as on the root. A track's wand stands still by design (wand-follow D8.2) and its row says so. The mask's row
has "Track its region", the pass's percentage, and "Lost at" with its time and a hint. Measured on software rendering
alone (llvmpipe) with the tests' disc: 1.0–1.5 ms a composed frame at 320×180 and 6.3 ms at 1920×1080; and on the heavy
showcase (2026-12-22, the live `idle_wands`, the pass's work counted — t4810–t4812): 16–19 ms a frame of an instance's
wand (a composite, a readback and the step) beside 0.7–1.1 ms a file's, the pass's renderer built once in 3–9 ms; three
wands laid cost nothing at rest — no counter moves, no frame, no thread of ours wakes. The idle check found one thing on
the way: a key off the frame grid on a composition's instance left the frame under the playhead incomplete for good,
"Loading…" over a black preview at rest (found-defects 1266, cured — t4825). The wand's state stands where the person
looks (2026-12-28, D10, tasks 4.1–4.7): a frame that waits for a path says so in Loading's own place ("Loading… —
tracking the wand's region: N %", t4818); the picture's lower corner carries a red line while the state stands on the
frame on screen — the loss's, the stop's and the refusal's sentence, whole on hover, a click where there is a place to
go, above a running frame save too (t4819, t4820) — and at rest it costs nothing (t4824); the bell says a stop or a
refusal ONCE with a button that goes there, and a loss — the normal end of a track — is not noticed (t4821, t4823); the
row names every state standing (t4817). **On a card not
measured** — the owner's row C31 says so, and his run is the first.

## Sources

- (src 1) Adobe, "Roto Brush and Refine Matte": https://helpx.adobe.com/ca/after-effects/desktop/roto-brush-and-refine-matte/roto-brush/roto-brush-refine-matte.html ;
  Adobe community, "after effects roto brush slow propagation and span adjustment":
  https://community.adobe.com/t5/after-effects-discussions/after-effects-roto-brush-slow-propagation-and-span-adjustment/m-p/14517112 (search result, 2026-12-05)
- (src 2) Blackmagic forum, "Tracking problems in magic mask": https://forum.blackmagicdesign.com/viewtopic.php?p=1144507 ;
  DaVinci Resolve 18.6 manual mirror, Magic Mask: https://www.steakunderwater.com/VFXPedia/__man/Resolve18-6/DaVinciResolve18_Manual_files/part2861.htm (search result, 2026-12-05)
