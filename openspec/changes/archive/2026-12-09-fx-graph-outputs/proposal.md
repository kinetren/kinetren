# Proposal: fx-graph-outputs

> DESIGN ONLY (spec session, 2026-11-29). Registry `kkt-26.11.29` F10. Note F-CMP-007. Tests reserved: t4304–t4308.
> Needs `fx-graph-dag` archived (its reads and held frames).

## Why

The owner, `docs/ktprompts/kkt-26.11.29.txt` line 20, whole: "к слову о fx-графах, вот маленький пример по аудио - вполне себе
можно же сделать filter частот так, чтобы у него было несколько выходных компонент, которые можно дальше чейнить.. это только
пример того как вообще разные фильтры должны быть устроены". Read whole: the band split is his example; the claim is that an
effect which has PARTS gives each part to the graph, for every kind of effect, picture and sound.

Today a node of the effect graph has one output; Merge has Background, Foreground and Matte inputs and a compressor a Key.
The greenscreen computes a matte and a despill and gives only their product; the EQ has bands it never hands out.

## What Changes

- **A plugin declares its outputs**: `Decl.outputs: &[OutputDecl { name, kind: Picture | Matte | Sound }]`, output 0 being
  today's. A node shows a dot per output, named; a wire from an output is a wire as today (`FxIn::Slot(n)` grows an output
  index; 0 by default, so every file stands).
- **The crossover** (`band_split`, sound): two to four bands with Linkwitz–Riley 4th-order filters at movable frequencies;
  the bands sum back to the input in magnitude (flat), and a "linear phase" choice sums back within the audio tolerance (`determinism-relaxed`'s `AudioTol`) at the cost of a
  latency the host compensates (PDC, R.48). Its outputs are the bands; Merge Sum puts them back.
- **Parts of existing effects as outputs** (the walk in design D4): the greenscreen's matte and its despill amount, the
  channels of a split (R, G, B, A; Y, Cb, Cr), mid and side, Slowed+Reverb's dry and wet, VHS Tape's luma and chroma,
  Camera ISP's stage taps already offered as its View.
- **The merge of N**: Merge Sum of sound takes several inputs (a band set) in one node.

## Capabilities

### Modified Capabilities

- `plugins`: outputs in the manifest, the registry's checks, their planning (computed only when read), the crossover's
  sum rule. The video-plan and audio-render specs gain their lines at archive, where the plans' code is.

## Impact

- kt-plugin-api (`OutputDecl`, the kernels' extra outputs), kt-model (`FxIn::Slot(n, out)`), kt-fx/kt-engine plans
  (held parts), kt-gpu (one more target per extra output of a pass), kt-app (the dots). Format: an input naming an output
  other than 0 raises the version by content; OTIO: the planned row of fx-graph-dag carries the output index.
- Idle: nothing; an output nobody reads is not computed (D2).
