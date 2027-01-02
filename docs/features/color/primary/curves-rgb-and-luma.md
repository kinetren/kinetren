---
id: F-CLR-002
title: RGB/Luma curves and curves "by attribute"
status: done
priority: A
cost: L
category: color/primary
editors: [resolve-20, premiere-26, fcp-12, vegas-pro-2026, after-effects-26]
we_have: no
crates: [kt-plugin-api, kt-model, kt-fx, kt-gpu, kt-engine, kt-app]
invariants: [7, 11, 12]
ui_rules: [1, 8, 9, 13, 17]
round: mosh-sharp
point: change color-curves
tests: [t4915, t4916, t4917, t4918, t4919, t4920, t4921, t4922, t4923, t4924, t4925]
depends_on: [F-CLR-009]
checked: 2026-12-22
---

# F-CLR-002 — RGB/Luma curves and curves "by attribute"

## Essence

A "input → output" curve on a square. The diagonal means nothing has changed; raise the middle and the picture gets lighter; place two points, pull the left one down and raise the right one, and you get an S: shadows darker, highlights brighter, midtones almost untouched. Overall brightness (the composite curve) is adjusted separately, and each of R, G and B is adjusted separately — this is how a stray tint is removed from the shadows without touching the highlights. A second, fundamentally different group: the X axis does not show a channel value but a FEATURE of the pixel — its hue or saturation — and the curve says what to do with the pixels that have that feature. "Mute only the reds" is a single mouse movement, without a selection and without a mask.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| DaVinci Resolve | 20.3.2 | Curves: Custom + Hue Vs Hue / Hue Vs Sat / Hue Vs Lum / Lum Vs Sat / Sat Vs Sat | a palette on the Color page, with its own palette at each node. Custom — Y/R/G/B, channels can be linked and unlinked. The full set of feature-based curves, and the point is placed by CLICKING ON THE PICTURE in the viewer rather than on the graph (the vendor's own description says a value is chosen simply by clicking in the viewer). The benchmark that users of every other editor compare against |
| Adobe Premiere | 26.x | Lumetri Color → Curves: RGB Curves + Hue Saturation Curves | one section of the panel with two blocks: classic RGB/Luma, and feature-based curves with an eyedropper (Hue vs Sat is confirmed by support threads). The panel is an effect on the clip; the same Lumetri carries over into After Effects. The section has a heavy reputation: complaints about a stray tint caused by the Lumetri curves themselves, and the "the only way out is the old RGB Curves" advice, have been around since 2019 |
| Final Cut Pro | 12.3 | two SEPARATE effects: Color Curves and Hue/Saturation Curves | Color Curves — Luma, Red, Green, Blue plus a free-form curve for "custom color": pick the eyedropper at the top of one of the colour curves, then click or drag over a colour in the viewer. Hue/Saturation Curves — six curves (Hue vs Hue, Hue vs Sat, Hue vs Luma, and three by saturation and brightness ranges). These are EFFECTS that you add, not a permanent palette |
| VEGAS Pro | 2026.0 | "Color Curves" (OFX) and the Color Grading panel | TWO unconnected systems in one product. The old OFX Color Curves — composite plus R/G/B, with points that have TYPES, like animation keyframes (Linear — white-grey, Hold — red). The Color Grading panel — wheels, HSL sliders, curves, LUTs; feature-based curves arrived late (per the release history: Hue vs Hue in VP20, August 2022; Hue vs Sat, Sat vs Sat and the curve eyedropper in VP20 build 214, October 2022; Hue vs Lum and Lum vs Sat do not appear in the release history). The panel does NOT support keyframing at this point; the vendor's forum states this directly |
| After Effects | 26.x | Curves effect + Lumetri Color effect | its own Curves — channels only (RGB and each channel separately, plus alpha), a pencil for a free-form map, saving and loading a curve as a file. Feature-based curves do not come from its own effect but from the same Lumetri as in Premiere |

## The trick behind it

**1. A point on a feature-based curve is not a point but a TRIPLE, and its two outer points ARE the very qualifier.** Apple's help describes the mechanism literally: you sample a colour from the picture with the eyedropper, and three control points appear on the curve. The middle one is the colour you sampled; the two outer ones limit the selection to a narrow range of hues. So one gesture of "poking the foliage" does what, in a classic grading setup, you would build as a secondary correction: it selects a range of tone, gives it a width (softness is literally the distance to the outer points), and opens a handle for modifying it. Colourists value this not as a convenience but as a DIFFERENT QUALITY of result: they report that hue-vs-hue and hue-vs-sat curves are faster to use than secondaries and sometimes produce fewer artifacts than a qualifier. This also shows how such a curve DIFFERS from an RGB curve rather than merely "resembling" one: in an RGB curve both axes are the same quantity (input and output of one channel), and "do nothing" is the DIAGONAL; in a feature-based curve the axes are different quantities (X — hue, Y — saturation), "do nothing" is the HORIZONTAL line in the middle, and the eyedropper is mandatory, because you cannot reliably hit the right hue on a horizontal scale by eye: the graph has no picture on it.

**2. The domain of this curve is a RING, but the widget is a rectangle, and this is still broken in the reference product.** Hue is cyclic: 360° is again 0°, so the curve has to continue across the seam, and a point at red has to live at both edges at once. Resolve does not do this: users report that on hue-vs-hue/sat curves in the Color page the green input hue gets stuck when you try to shift it past zero toward yellow, and they ask for it to wrap back around to 359.99. The same class of error sits at the other end: an RGB curve's end points are pinned to (0,0) and (255,255), and you cannot move the black point to the right without adding extra points; users ask for end points that move along the X axis, as in Resolve, without the extra points and the fiddling with their tangents. And a third case of the same illness is step size: the first item in the vendor's "COLOR GRADING CURVES IMPROVEMENTS" list asks for arrow keys to move a point in steps of 256 (matching 8-bit levels) rather than 100. Three different complaints, one cause: the curve widget is drawn without regard to what domain the curve has and what quantisation the pipeline beneath it uses.

**3. Five feature-based curves look alike, but they break in different ways, and the first to break is the one that touches BRIGHTNESS.** Users report that a slight Hue-to-Lum adjustment to darken a blue sky makes the clip fall apart into small fragments and a mosaic structure, while the same strength of movement on Hue vs Hue and Hue vs Sat works fine. A colourist's answer is the same: Hue vs Lum is a very tricky correction that needs a lot of detail and a soft correction, and it gets choppy very quickly. And this is not only about 8 bits: on 12-bit BRAW, Sat vs Sat produces bands, because the gradation between the affected and unaffected areas is much harsher and creates unnatural bands within a red surface. The practical conclusion for anyone building this: the artifact comes not from bit depth but from the HARSHNESS of the selection's falloff, and the softness of the selection boundary is as mandatory a parameter as the curve itself.

## Pros

- Selection and modification are ONE object: there is nothing to fall out of sync, nothing to forget to switch off, and editing the width of the selection is done with the same points as editing its edge.
- Softness is visible as the slope of the curve, not as a number "softness" in a field: it is clear by eye whether the transition will be ragged, even before the mouse is released.
- Fewer artifacts than a qualifier on the same task — by the direct testimony of colorists, and without a second layer and without a key.
- The composite curve and the channels are one widget with one vocabulary: learn a gesture once and apply it both to brightness and to a color shift.
- In an integer 8-bit path a curve is the cheapest effect possible: a table of 256 inputs is computed once per frame, and applying it is a single array lookup per channel, cheaper than any convolution.
- A curve trivially reduces to a LUT and back, so it can be exported and applied by another tool; no other kind of correction has such an exchange.

## Cons

- Eight bits: a steep curve GLUES neighbouring levels together. "This is an issue
  with 8-bit in general: it falls apart very quickly if you try to hit it
  too hard. Skies have always been a problem". The price of the table's cheapness is exactly this.
- A hard falloff of the selection gives bands regardless of bit depth — Sat vs
  Sat bands on 12-bit BRAW. So each per-attribute curve must have its own softness control, and this is one more entity in the UI.
- The ends are pinned. One cannot clip the shadows or highlights without a separate mechanism (shifting the end along X, soft clip) — the user places extra points and fights with their tangents.
- The hue axis is closed, while the rectangle is not: an edit "across 0°" requires either honest cyclic interpolation or duplicating points on both edges. Without this, red hues are edited worse than all the others — and this is an observed defect, not a theory.
- Two color systems in one product diverge: in VEGAS the old OFX can take keyframes, the new panel cannot, and the user has to keep in mind which of the two tools they are coloring with today.
- A curve point made from a keyframe drags along someone else's properties: in VEGAS it has a Linear/Hold type, the "new key type" setting does not act on it, and it is impossible to explain this to the user, because for a color curve "hold" means nothing.
- The eyedropper binds the tool to the VIEWER: the curve window stops being self-sufficient and requires a frame at hand. And grabbing the point after the eyedropper is a separate ailment: in Lumetri, after choosing a color with the eyedropper, the point sometimes cannot be taken with the mouse.
- A per-attribute curve knows nothing about space: "desaturate the reds" desaturates them both in a face and in a sign in the background. The area can be limited only by a mask — a tool the curve does not have.

## What users say

Why people hold on to per-attribute curves — the colorist's wording, not marketing:

> First - hue vs hue/hue vs sat is faster to use than secondaries /
> Second - sometimes it will produce less artifacts then qualifier
> — Val Andreev, Lift Gamma Gain, 23.10.2014,
> https://www.liftgammagain.com/forum/index.php?threads/hue-vs-hue-as-compared-to-using-secondaries.3743/

Not all curves are equal — the one that touches brightness is the one that breaks:

> When I e.g. try to darken the blue sky by slight Hue to Lum curve
> adjustment, the clip scene will start to fall apart in small "fragments
> or mosaic structure" with huge lumination variations.
> — Jan Frojdman, Blackmagic Forum, 02.03.2015,
> https://forum.blackmagicdesign.com/viewtopic.php?t=33024

> Hue vs. Lum is a very, very tricky correction where you need lots of
> detail and soft correction in order to make it work. It gets choppy very
> quickly.
> — Marc Wielage, same forum, 03.03.2015

Bands come not only from eight bits — the hardness of the selection falloff too:

> With Sat vs Sat, the gradation between what is affected and what is not,
> seems a lot harsher. It creates unnatural bands within the red of the
> bike.
> — InterrobangMP (Paul Rayner), Blackmagic Forum, 16.08.2022 (to the question
> «is it 8 bit?» the author replied «It's BRAW»),
> https://forum.blackmagicdesign.com/viewtopic.php?t=165970

> This is an issue with 8-bit in general: it falls apart very quickly if
> you try to hit it too hard. Skies have always been a problem,
> particularly with drastic changes in luminance and saturation.
> — Marc Wielage, Blackmagic Forum, 23.10.2015,
> https://forum.blackmagicdesign.com/viewtopic.php?t=33024

The most valuable are "left because of this" and "turned it on once and never again":

> I shot Prores HQ footage and I color graded it in Vegas Pro 21, in Vegas
> I get color banding but in Premiere pro it looks perfect.
> — Jimmie Brady, Creative COW, 04.06.2024 (same thread, his "I prefer editing
> with Vegas and I would hate to switch", and the advice in reply: "maybe do your
> color grading in Premiere and re-output the results into Vegas"),
> https://creativecow.net/forums/thread/color-banding-only-in-vegas-pro-not-other-softwares/

> I tried to use the RGB Curves (obsolete) and it worked perfectly, no
> yellow tint, so I'm no longer using the Lumetri Curves.
> — Jorge Jaramillo Hdz, Adobe Support Community, ≈01.2022,
> https://community.adobe.com/t5/premiere-pro-discussions/problem-with-lumetri-curves/td-p/10422834

The curve's domain is not closed — in the reference, in 2024:

> when adjusting the green input hue on hue vs hue/sat curves on the color
> page, it gets stuck if you try to shift the input hue further toward
> yellow than 0.00.
> — shmowells, Blackmagic Forum, 12.03.2024,
> https://forum.blackmagicdesign.com/viewtopic.php?t=197921

Curve widget: the point cannot be grabbed after the eyedropper, and for a neighbour a click on the point brings the program down:

> After using the eyedropper to select a color area in Hue vs Sat in
> Lumetri Color, I am not able to adjust the saturation. Mouse selecting
> one of the control "dots" does not work.
> — gsasaki, Adobe Support Community, ≈11.2025,
> https://community.adobe.com/t5/premiere-pro-discussions/hue-vs-sat/m-p/15548381

> I am using 'Color curves' video effect. When I am adding new points they
> are still 'Linear' (white/grey points), but I want them to be red as a
> default one ('Hold' points).
> — marcin_z, VEGAS Pro forum, 22.04.2026,
> https://forum.borisfx.com/t/hold-type-of-video-effect-as-a-default-point-in-vegas/22713

And what those who actually use the curve ask for:

> Allow curve end points to be moved along the X axis (like Resolve etc.),
> without having to make extra points (and fiddle with their tangency) in
> order to achieve that.
> — NickHope, VEGAS Pro forum, 04.04.2026 (in the same list — "Allow anchor
> points to be moved up and down with the arrow keys in 256 increments
> (corresponding to 8-bit levels), rather than 100 increments"),
> https://forum.borisfx.com/t/suggestions-improvements-new-features-boris-vegas-pro-2026/21773

## How it fits Kinotrain

CAPABILITY: openspec/specs/video-fx/
Done in `color-curves` (2026-12-26): the nine curves (Luma, R, G, B and the five by-attribute) as ONE pass over ONE 768-row table the kernel builds from the curve rows of the passport; one curve editor whose point gestures are the keyframe graph's (`point_gestures`); the eyedropper places the point(s) on the picture's colours — the tone curves byte-exact, the neutral untouched. In 16-bit projects the deep form is in as well (2026-12-30): the tone maps run over the encoded extended range (4096 rows), a highlight pushed past white follows the curve's own slope at the white point (t4923), and the eyedropper reads the shown SDR rendition (t4925).

## Estimate

| What | Answer |
|---|---|
| Size | L — a whole round. These are TWO different kernels (the per-channel table and selection by feature) and TWO different editors, not one effect with a checkbox |
| Where the main work is | `kt-fx` (scalar + AVX2), `kt-gpu` (the shader and the decision where to put the LUT — a texture slot or growing the uniform), `kt-model` (a "curve" type next to `ParamSpec`, which today describes only scalars, plus the cyclic hue domain), `kt-app` (a second curve editor + the eyedropper on the preview frame) |
| Project format | needs envelope version v5 (`KT_META_VERSION` = 4, `src/libs/kt-otio/src/meta.rs:17`); an old build must reject the file via `KtMetaTooNew`, not read it "almost the same way" |
| Tests to write | golden references for the new effects next to t26 (`kt-fx/tests/video_fx.rs`); SIMD parity next to t198; CPU↔GPU conformance next to t181 (only through `assert_frames_close`); no change to t11/t67 on projects without a curve; round-trip and v5 next to t192/t222; cyclic interpolation of hue across the 0°/360° seam — as a separate micro-test; editor layout and the grab of a point after the eyedropper — next to t221 in `layout_tests.rs`; repeatability of two runs with dithering enabled |
| Depends on | — . But F-MPH-007 determines whether a "grade on everything" will appear: without it the curve lives only on a clip |
| Breaks compatibility | forward no, backward yes |

## Verdict

We take it. Colour correction and LUTs entered the roadmap by the owner's direct choice (the owner's feedback rounds, R.18 item 6), and curves are the part of it that costs least in our integer 8-bit path: a 256-entry table fits onto the existing video-FX road without a single new concept in the engine.

The order is mandatory: first RGB/Luma — one kernel, one table, one window; feature-based curves as a second step. They are expensive not because of arithmetic but because of three things, each of which is broken in competitors and observable: a point on them is a TRIPLE (the centre plus two selection boundaries), the hue domain is CLOSED, and the eyedropper must take the colour FROM THE PICTURE. What to copy is not the list of five curves — VEGAS has that already since 2022 — but exactly these three properties: without them it becomes one more tool that "exists" but nobody uses.

Two decisions are made BEFORE the code and not during the round: (1) the rule "exactly one curve editor" is reworded as "exactly one KEYFRAME editor" — otherwise the colour curve either gets someone else's time axis or guts the shared widget; (2) whether dithering is on or off — it is the only answer to banding, and it must be counter-based, otherwise invariant No. 11 dies.

## Sources

- https://support.apple.com/guide/final-cut-pro/use-the-color-curves-effect-verf87ca7b62/mac (Luma/Red/Green/Blue, a free-form curve and the eyedropper that picks a colour from the viewer; accessed 2026-09-07)
- https://support.apple.com/guide/final-cut-pro/use-the-huesaturation-curves-effect-ver463347c6b/mac (six curves; the eyedropper places THREE points, the outer ones limit the hue range; accessed 2026-09-07)
- https://www.blackmagicdesign.com/products/davinciresolve/color (Custom Curves + Hue Vs Hue / Hue Vs Sat / Hue Vs Lum / Lum Vs Sat / Sat Vs Sat; picking a value by clicking in the viewer; accessed 2026-09-07)
- https://www.liftgammagain.com/forum/index.php?threads/hue-vs-hue-as-compared-to-using-secondaries.3743/ (curves against secondary correction in colourists' eyes; 2014)
- https://forum.blackmagicdesign.com/viewtopic.php?t=33024 (Hue vs Lum breaks the frame where Hue vs Hue and Hue vs Sat work; 8 bit; 2015)
- https://forum.blackmagicdesign.com/viewtopic.php?t=165970 (bands from Sat vs Sat on BRAW — harshness of the falloff, not bit depth; 2022)
- https://forum.blackmagicdesign.com/viewtopic.php?t=197921 (hue curve stops at 0.00 instead of 359.99; 2024)
- https://community.adobe.com/t5/premiere-pro-discussions/problem-with-lumetri-curves/td-p/10422834 (stray tint from the Lumetri curves, switch to the old RGB Curves; 2019–2022)
- https://community.adobe.com/t5/premiere-pro-discussions/hue-vs-sat/m-p/15548381 (Hue vs Sat in Lumetri, eyedropper, point cannot be grabbed with the mouse; 2025)
- https://creativecow.net/forums/thread/color-banding-only-in-vegas-pro-not-other-softwares/ (banding in VEGAS and none in Premiere on the same source; advice to grade in Premiere and return to VEGAS; 2024)
- https://forum.borisfx.com/t/suggestions-improvements-new-features-boris-vegas-pro-2026/21773 (section "COLOR GRADING CURVES IMPROVEMENTS": 256-level steps, lines at 16 and 235, end points movable along X, export to LUT; 2026)
- https://forum.borisfx.com/t/hold-type-of-video-effect-as-a-default-point-in-vegas/22713 (Linear/Hold point types in the OFX Color Curves; the Color Grading panel does not support keyframing "(yet)"; 2026)
- https://forum.borisfx.com/t/banding-noise/22231 ("bug involving how levels are handled in 8 bit"; 2026)
- https://www.vegascreativesoftware.com/vegas-pro/ (the composition of VEGAS colour tools: white balance, HSL sliders, curves, custom LUTs)

Caveats on the honesty of the check (all access dates 2026-09-07):

- **Adobe's help was unavailable this time**: `helpx.adobe.com` and `www.adobe.com` refused every request (proxy). The presence of a Curves section with Hue vs Sat and an eyedropper in Lumetri is confirmed by SUPPORT THREADS (`community.adobe.com`), not by documentation; the full list of Lumetri curves and the exact behaviour of its eyedropper (how many points it places) must be confirmed against the help in the next wave. The three-point mechanism is documented so far only by Apple.
- **The After Effects row relies on the generally known set of the Curves and Lumetri Color effects**, not checked against Adobe's help this time.
- **The forum `vegascreativesoftware.info` no longer exists**: all its addresses return 301 to the root of `forum.borisfx.com`. The threads have moved (search works), but the DIRECT LINKS to the old threads are dead — including those given as sources for F-AUT-001. The practical consequence for the base: the layer of VEGAS-user complaints before 2022 (that is, before feature-based curves appeared there) cannot be recovered from anywhere else, and the conclusion "VEGAS does not have this" CANNOT be drawn from today's forum.
- None of the five editors was actually launched live: everything above is at the level of trust 1–2 from `docs/features/_editors.md`.
