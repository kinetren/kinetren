---
id: F-CMP-007
title: Effects with several outputs — a band split whose parts chain on, a keyer's matte and spill, channels apart
status: in-progress
priority: B
cost: L
category: compositing/graph
editors: [resolve-21, nuke-17, after-effects-26, premiere-26, vegas-pro-2026, fcp-12]
we_have: partial
crates: [kt-plugin-api, kt-model, kt-fx, kt-engine, kt-app]
invariants: [1, 2, 3, 4, 7, 11]
ui_rules: [9, 13, 17]
round: null
point: null
tests: [t4304, t4305, t4306, t4306b, t4306c, t4307, t4308, t4309]
depends_on: [F-UI-008]
trackers: []
services: []
checked: 2026-12-06
---

# F-CMP-007 — Effects with several outputs — a band split whose parts chain on, a keyer's matte and spill, channels apart

## Essence

The owner (`kkt-26.11.29.txt` line 20): a filter of frequencies could have several OUTPUT components, each chained on
further — "это только пример того как вообще разные фильтры должны быть устроены". An effect that splits its input
into parts (low/mid/high bands, a matte and the keyed picture, red/green/blue, mid and side, the direct and the reverb
tail) gives each part a socket; the person wires a part through effects of its own and merges them back.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| DaVinci Resolve (Fusion) | 21 | node outputs; Channel Booleans; Delta Keyer's outputs | a Fusion node has one main output and some have more; the keyer gives the keyed image and its matte is read by a separate node [NOT VERIFIED against the manual] |
| Nuke | 17 | multichannel streams, Shuffle, Keylight's outputs | one pipe carries many channels (rgba, depth, mattes); a Shuffle routes them; a node's "outputs" are channels of one stream [NOT VERIFIED live] |
| After Effects | 26 | no multi-output effects; precompose and duplicate | a split is made by duplicating the layer and filtering each copy [NOT VERIFIED live] |
| Adobe Premiere | 26 | none | — |
| VEGAS Pro | 2026 | none for video; audio: multiband dynamics as one plugin | the bands live inside the plugin's window [NOT VERIFIED live] |
| Final Cut Pro | 12.3 | none | — |

**Outside the core.** Audio tools are where several outputs are ordinary: a crossover is a plugin with N outputs.

| Program | Version | What it is called | How it works |
|---|---|---|---|
| Ableton Live | 12.4.5 | Multiband Dynamics; "Audio Effect Rack" with chains split by "Chain select" and Multiband Split presets | a rack runs parallel chains, and a multiband split preset puts a band filter at the head of each chain [NOT VERIFIED live] |
| Logic Pro | 12.3.1 | Multipressor; Splitter in Pedalboard | a splitter sends frequency or level bands to two parallel paths and mixes them [NOT VERIFIED live] |

## The trick behind it

**1. A split that sums back to the input.** A crossover's bands are only useful if, with nothing between, they add up to
the input exactly (Linkwitz–Riley crossovers sum flat in magnitude; a linear-phase split sums back within the audio tolerance). Otherwise
"split, do nothing, merge" changes the sound and every band edit carries that error.

**2. One computation, several readers.** The keyer computes the matte once; giving the matte and the picture as two
outputs costs nothing more than one. Copying the effect to get the second part (After Effects' duplicate-the-layer) costs
it twice and drifts apart when one copy is edited.

**3. An output is a socket of the node, not a new effect.** Nuke's channels and Fusion's outputs keep the parts of ONE
node: deleting it removes all the parts' wires; the parts' names are the node's.

## Pros

- Multiband work (compress the lows only, saturate the mids) is wiring, not a special multiband effect per idea.
- The keyer's matte and spill, a camera's channels, a reverb's tail become usable without a second instance.

## Cons

- A node with outputs needs a graph to show it: the chain view cannot (the chain is a line).
- Delay of a band (an IIR crossover's phase) must be the same for all bands, or a merge combs.

## What users say

The owner, `docs/ktprompts/kkt-26.11.29.txt` line 20, whole: "к слову о fx-графах, вот маленький пример по аудио - вполне
себе можно же сделать filter частот так, чтобы у него было несколько выходных компонент, которые можно дальше чейнить..
это только пример того как вообще разные фильтры должны быть устроены".

NO QUOTES: of other users. Not searched in this round (2026-11-29): the forums of Fusion and Nuke on "multiple outputs" and of
Ableton's racks on "multiband split" are the places to look; the rows above are from the products' known behaviour, marked.

## How it fits Kinotrain

CAPABILITY: openspec/specs/plugins/

### What already exists

- The wiring is `SlotInputs { main, second, matte }` of `FxIn::{Prev, Source, Slot(n)}` in `src/libs/kt-model/src/fx_graph.rs`;
  an audio node is `AudioState::process(buf, pos, key)` in `src/libs/kt-plugin-api/src/lib.rs`: one buffer in, the same buffer out.
- The effect graph with branches and Merge (fx-graph-dag): a node has ONE output; Merge has Background, Foreground and
  Matte inputs; a compressor has a Key input.
- Kernels with parts inside: the greenscreen computes the matte and the despill; Camera ISP stages; VHS Tape (luma, chroma);
  Slowed+Reverb (dry, wet); the EQ's bands; `filter` (one band).

### What is missing

- A plugin declaring several outputs, sockets for them, and wires from them; a crossover that sums back.

### What hinders

- Every node output today is "the next frame of the chain"; plans (`plan_chain`, the audio node chain) treat a node as
  one output. A second output is a value kept and read by a later node: the fx-graph-dag "held" frames already do that for
  branches (MAX_HELD).

## Estimate

| What | Answer |
|---|---|
| Scope | L |
| Where | kt-plugin-api (outputs in the manifest), kt-model (`fx_in` naming an output), kt-fx and kt-engine plans, kt-app graph sockets |
| Project format | yes: an input names `(slot, output)` |
| Tests | a split merged back is the input; a band through an effect changes only its band; a matte output equals the alpha |
| Depends on | F-UI-008 (the graph) |
| Breaks compatibility | no: output 0 is today's output |

## Verdict

In progress in the change `fx-graph-outputs` (2026-12-06): declared outputs, a wire from any of them computed only when
read, sound outputs (band split LR4, filter reject, width mid/side, echo and reverb dry/wet, dynamics' gain) and the
picture's second target (the greenscreen's matte) are built; the linear-phase split, Merge of N, the spill, the channel
split and join (a node with N inputs) and the crossover's band view are still to come.

## Sources

- The owner's line 20 of `docs/ktprompts/kkt-26.11.29.txt`.
- fx-graph-dag's design (D2 reads, D5 Merge): `openspec/changes/fx-graph-dag/design.md`.
