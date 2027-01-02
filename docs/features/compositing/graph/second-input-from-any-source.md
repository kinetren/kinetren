---
id: F-CMP-006
title: A second input from any source — how an effect is told which layer, track or stream it reads
status: candidate
priority: B
cost: L
category: compositing/graph
editors: [after-effects-26, premiere-26, resolve-21, nuke-17, vegas-pro-2026, fcp-12]
we_have: partial
crates: [kt-model, kt-engine, kt-app]
invariants: [4, 5, 7, 8, 11]
ui_rules: [9, 13, 16, 17]
round: null
point: null
tests: []
depends_on: [F-UI-008, F-CMP-004]
trackers: []
services: []
checked: 2026-11-29
---

# F-CMP-006 — A second input from any source — how an effect is told which layer, track or stream it reads

## Essence

Some effects need a picture or a sound besides their own input: Datamosh's motion vectors, a key's matte, a
compressor's sidechain, a sound-reactive generator's ears, a displacement map, a transition's luma image. The editor
says "take it from THAT": the interview on track 3, the beat of the music, a title above. Today our answer is a short
menu of places relative to the event ("own / track above / track below") or one track, and the owner called it "utterly
cheap and crude" (`kkt-26.11.29.txt` line 19). This note looks at how others point an effect at a source.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| After Effects | 26 | layer parameter ("Displacement Map Layer", "Track Matte", "Set Matte"), the pick whip | an effect's parameter of type LAYER is a menu of the composition's layers, with "Source" or "Effects & Masks" beside it; the Displacement Map reads its control layer "without considering any effects or masks" and the help says to precompose it to get them (src 1); the pick whip is dragged from a property onto another layer's property to link it (src 3) |
| Adobe Premiere | 26 | Track Matte Key: "Matte: Video 2", "Composite using: Matte Alpha / Matte Luma", Reverse | the matte is a whole TRACK picked by name in a menu; whatever clip stands on that track at the moment is the matte (src 2) |
| DaVinci Resolve | 21 | Fusion node inputs (foreground, background, effect mask); Color page external matte; Fairlight Ducker source track | in Fusion every extra input is a pipe drawn from any node; on the edit page the choice is a track menu (the Ducker's source) [NOT VERIFIED against the manual] |
| Nuke | 17 | node inputs (pipes), the mask input on every node | a node has numbered inputs and a mask input; any node's output can be piped into any input, and a Copy/ShuffleCopy takes channels from a second stream [NOT VERIFIED live] |
| VEGAS Pro | 2026 | compositing parent/child (Make Compositing Child), mask generators | the matte is the track's parent in the track hierarchy: a structural relation, not a parameter [NOT VERIFIED live] |
| Final Cut Pro | 12.3 | "Image Mask" / "Shape mask" sources, role-based audio | a mask effect has an image well into which a clip is dragged [NOT VERIFIED live] |

## The trick behind it

**1. What is read: the layer as it is or as it was made.** After Effects' layer menu reads the SOURCE of the layer, not
its effects (src 1) — a person who keyed the control layer gets the unkeyed picture and learns to precompose. The
choice "raw / with its effects" is part of every source, and the wrong default is a classic trap.

**2. A place versus a thing.** Premiere's track matte is a PLACE (a track): whatever stands there at that moment reads,
so a cut on the matte track changes the matte. After Effects and Nuke name a THING (a layer, a node): move it and the link
follows. Both are useful — a "whatever is above me" mosh transplant is a place; "the vectors of the drum take" is a
thing — and our menu offers only places relative to the event.

**3. Pointing beats choosing from a list.** The pick whip and Nuke's pipe are dragged to the source where the person
SEES it; a menu of fifty layer names asks him to remember a name. With a timeline the natural target is the event under
the pointer.

## Pros

- A pin with a pick gesture serves every place where an effect reads something else, with one rule for cost and cycles.
- A thing-source survives moves and ripples; a place-source keeps the "what is above me" uses.

## Cons

- Every second source is a second read: its decode, its cache, its prefetch (fx-graph-dag D2 "reads", MAX_READS).
- A source in another composition crosses the reel boundary (links refuse it today); a source deleted leaves the input
  empty and must say so.

## What users say

The owner, `docs/ktprompts/kkt-26.11.29.txt` line 19, whole: "in datamosh (and other places) it is utterly inconvenient, for example
selecting the motion-source - like own/track above/belowe - just utterly cheap and crude.. and how to do it properly I don't know,
you propose".

NO QUOTES: of other users; the search of 2026-11-29 read Adobe's help pages (src 1–3) only.

## How it fits Kinotrain

CAPABILITY: openspec/specs/video-plan/

### What already exists — the walk of the same choice in the program

Datamosh's choice is `mosh::FROM` in `src/plugins/fx-video-codec/src/mosh.rs`; the graph's inputs are `SlotInputs` in
`src/libs/kt-model/src/fx_graph.rs`; links are `LinkPath` in `src/libs/kt-model/src/links.rs`.

| Place | Today's choice | Kind of source |
|---|---|---|
| Datamosh `vectors_from` | own / track above / track below (`mosh::FROM`) | a place relative to the event |
| Merge Foreground and Matte (fx-graph-dag) | a wire from a branch of the SAME event | the event's own picture |
| sidechain key (R.65) | one audio track | a place (a track) |
| Auto-ducking key (`auto-ducking-by-role`, designed) | tracks and roles | places and marks |
| links and formulas (R.61) | an address `clip/owner/param` typed or picked in the curve's menu, inside one reel | a thing, a number |
| sound-reactive generators | "Hears track" | a place (a track's files) |
| a track's device sound | "Device sound": an audio track | a place |
| camera | the 3D layers below it | a place (the stack) |
| morpher targets | below / a frozen list / named markers / areas | places and things |
| luma transition by an image (W5, not built) | — | would be a thing |
| a displacement map (W6's neighbours, not built) | — | would be a thing |

### What is missing

- One way to point an input at ANY source: an event of any kind, a track (its composite), a composition instance, the
  layer stack below — as a thing or as a place — with "as made / raw".

### What hinders

- A read of another event is a read in the order (invariant 4) and must be planned as fx-graph-dag's reads are.

## Estimate

| What | Answer |
|---|---|
| Scope | L |
| Where | kt-model (a source address, cycles), kt-engine (reads of other events), kt-app (the pin, the pick gesture, the source box in the graph) |
| Project format | yes: a source address on an input, by content |
| Tests | a source moved follows; deleted says so; a cycle is refused; the read appears in the order |
| Depends on | F-UI-008 (the graph), F-CMP-004 (the composite as a graph, horizon) |
| Breaks compatibility | no: today's three places stay as values of the place form |

## Verdict

Researched; the owner chose option (a) on 2026-11-30 (`kkt-26.11.30.txt` line 4, "you may delete the old ones, I am for breaking changes"): designed as the change `second-source-input`. The options as asked were Q82 (the questions put to him on 2026-11-25). Every option is for any source: (a) an input
pin on the node with a pick gesture onto the timeline, a source box in the graph, "as made / raw" and "this thing / this
place", recommended; (b) the same choice as a menu of every event and track with a Pick button; (c) relative places
kept and a thing added by pick. A design follows his answer.

2026-12-01: in work in `second-source-input` — the source address on a slot and a generator, the import door for the
three removed choices, the stream's picture and the key's and the generators' sound read from it, the dot, the pick and
the box (design D7–D11). Left: an instance's sound and picture, a bin card and an expanded band as pick targets, a
track device's sound half on the same gesture.

## Sources

- (src 1) Adobe, After Effects "Distort effects" (Displacement Map: the control layer read without effects or masks;
  precompose it): https://helpx.adobe.com/en/after-effects/using/distort-effects.html (search result, 2026-11-29)
- (src 2) Adobe, Premiere "Add a track matte key": https://www.adobe.com/learn/premiere-pro/web/add-track-matte-key ;
  https://helpx.adobe.com/si/premiere-pro/how-to/add-track-matte-key.html (search result, 2026-11-29)
- (src 3) Adobe, After Effects "Editing expressions" (the pick whip): https://helpx.adobe.com/after-effects/using/edit-expressions.html ;
  "Link properties": https://www.adobe.com/learn/after-effects/web/link-properties (search result, 2026-11-29)
