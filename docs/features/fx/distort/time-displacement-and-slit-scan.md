---
id: F-FX-020
title: Time displacement — slit-scan, a vertical gradient of time, footage as the gradient
status: researched
priority: C
cost: XL
category: fx/distort
editors: [after-effects-26, resolve-21, nuke-17, premiere-26, vegas-pro-2026, fcp-12]
we_have: no
crates: [kt-plugin-api, kt-engine, kt-gpu, kt-fx]
invariants: [4, 5, 7, 8, 11, 12]
ui_rules: [9, 13]
round: null
point: null
tests: []
depends_on: [F-FX-005]
trackers: []
services: []
checked: 2026-11-29
---

# F-FX-020 — Time displacement — slit-scan, a vertical gradient of time, footage as the gradient

STUDY ONLY: the owner's TODO for the future (`kkt-26.11.29.txt` line 24, row F13). Nothing here is planned to build.

## Essence

Each pixel of the output shows the input at ANOTHER moment: the top row now, each row below a frame earlier (a vertical
gradient of time), a thin slit swept into a picture (slit-scan), or a delay map taken from a picture — a gradient, a
mask, or the brightness of other footage ("footage as gradient"). A moving thing bends, smears and stretches through time
the way a still camera's rolling shutter or Trumbull's Stargate does.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| After Effects | 26 | Time Displacement (Distort) | a layer whose brightness says how many seconds each pixel looks back or ahead ("Max displacement time"), a "Time resolution" in frames per second [NOT VERIFIED against the page this round] |
| DaVinci Resolve | 21 | Fusion: Time Stretcher, Time Speed; third-party slit-scan | no built-in per-pixel time map found [NOT VERIFIED] |
| Nuke | 17 | TimeOffset, FrameBlend, a per-pixel time map by STMap-like setups over a frame stack | per-pixel time needs a stack of frames; done with gizmos [NOT VERIFIED] |
| Adobe Premiere | 26 | none | — |
| VEGAS Pro | 2026 | none built in | — |
| Final Cut Pro | 12.3 | none built in | — |

**Outside the core.** The technique is an art form older than editors: Golan Levin's catalogue (src 1, last edited
26.02.2015) lists over a hundred works. Those that name a mechanism this program would need:

| Work | Year | Mechanism |
|---|---|---|
| Douglas Trumbull, 2001 "Stargate" | 1968 | film moved past a slit while exposing: a slit swept over time |
| Zbig Rybczynski, "The Fourth Dimension" | 1988 | each of 480 lines one frame later than the line above: the vertical gradient of time |
| Toshio Iwai, "Another Time, Another Space" | 1993 | the time reference changes line by line across frames |
| Bjørn Barnekow, "TimeMirror"; Martin Reinhart, "tx-transform" | 1997, 1998 | one spatial axis swapped with time |
| Sidney Fels et al., "Video Cubism" | 1999 | planes or spheres sliced through the x-y-t cube of the footage |
| Camille Utterback, "Liquid Time" | 2000 | a viewer's position pushes regions into other times |
| Glen Murphy, "Robot Mirror"; James Seo, "Asynchrony"; Roman Haefeli, "T-Morph" | 2005, 2006 | brightness or a painted map as the time-displacement map: footage as gradient |
| Daniel Rozin, "Time Scan Mirror" | 2004 | a pixel column copied sideways over 30 s |
| Guy Hoffman, "Video Time Warping" | 2004 | per-pixel time remapping |

(The second half of the catalogue was read as a summary, not verbatim; its entries above are [NOT VERIFIED].)

## The trick behind it

**1. It is a lookup into a VOLUME, not into a frame.** Every output pixel picks `(x, y, t − D(x, y))`: the effect needs a
window of past input frames as deep as the largest delay. At 1080p a second of 30 frames is 250 MB of RGBA; the depth,
not the arithmetic, is the cost. The slit-scan art lives on this volume — slicing it by planes and spheres (Video Cubism)
is the same lookup with another D.

**2. Time resolution decides the look.** With a delay map quantised to whole frames the picture shows steps (bands); a
blend of the two neighbouring frames smooths them; After Effects exposes it as a "time resolution". The steps are
sometimes the point (Rybczynski's lines).

**3. The map can be anything.** A gradient, a shape, a mask, a title's alpha, other footage's brightness, a sound's
level over time: one effect with a second input is the whole family — the source pin of F-CMP-006 is how the person
gives it the map.

## Pros

- One kernel with a delay map covers slit-scan, the gradient of time, the axis swap and footage-as-gradient.
- Deterministic: a pure function of the frames in the window and the map.

## Cons

- The window of past frames: memory and decode depth far beyond `trails`' 7 frames (`fx-buffer-and-relief` D3).
- Playback of a deep window is a prefetch of many frames per output frame; the persistent cache would carry it after.

## What users say

The owner, `docs/ktprompts/kkt-26.11.29.txt` line 24, whole: "TODO: time displacement, as a MINIMUM: vertical gradient,
slit-scan, footage as gradient, https://www.youtube.com/watch?v=-crzMGEj36o a whole lot more in
https://www.flong.com/archive/texts/lists/slit_scan/index.html. Maybe the study of other effects should start from flong (not time
displacement)."

NO QUOTES: of other users. His video (src 2) is titled "Time Displacement Slit-Scan Techniques MIND BENDING EFFECTS"; its
content could not be read from this environment.

## How it fits Kinotrain

CAPABILITY: openspec/specs/video-fx/

### What already exists

- A stream stage's history on the device (`src/plugins/fx-video-codec/src/walk.rs`) is the nearest thing to a ring of frames.
- `trails` (designed, `fx-buffer-and-relief` D3): `Decl.past`, a window of up to 7 past input frames as reads.
- Frame blending of two neighbours (slowed video) and a stream stage's history (Datamosh, on the device).
- The fx graph's second inputs (Merge's matte) and the source pin designed in F-CMP-006.

### What is missing

- A deep window (hundreds of frames) kept on the device as a ring of frames, filled once per playback position, not read
  again per output frame; a delay-map input; a time resolution.

### What hinders

- Invariant 4 (the cache is the truth about coverage): a deep window is many frames per moment; the order and the bars
  must know them. Invariant 8: a timeline scroll must not ask them.

## Estimate

| What | Answer |
|---|---|
| Scope | XL (a ring of frames on the device is a new kind of state, like the stream history) |
| Where | kt-plugin-api (a deep window), kt-engine (its order and prefetch), kt-gpu (a texture array ring), the plugin |
| Project format | a new plugin id only |
| Tests | a gradient map of zero is the input; a map of k frames equals TimeOffset k; seek equals play |
| Depends on | F-FX-005 (`trails`' window), F-CMP-006 (the map's source) |
| Breaks compatibility | no |

## Verdict

Researched, future (the owner's TODO). When it is taken: a `time_displace` effect with a map input and a depth, after
`trails` and the source pin, and the device ring designed as the stream history was. His other suggestion — to study
OTHER effects starting from flong's archive — is noted for the next catalogue wave (F-FX-007): flong's lists are of art
techniques, not of editors' features, so they feed "what people make" rather than "what rivals ship".

## Sources

- (src 1) Golan Levin, "An Informal Catalogue of Slit-Scan Video Artworks and Research", last edit 26.02.2015:
  https://www.flong.com/archive/texts/lists/slit_scan/index.html (read 2026-11-29; the first ~40 % verbatim, the rest as a summary)
- (src 2) "Time Displacement Slit-Scan Techniques MIND BENDING EFFECTS": https://www.youtube.com/watch?v=-crzMGEj36o (title only)
