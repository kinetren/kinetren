# Tasks: fx-graph-outputs

> DESIGN ONLY until the orchestrator's go. After `fx-graph-dag` is archived. Tests t4304–t4308.

## 1. Contract and model
- [x] 1.1 `OutputDecl`, the registry's refusals; `FxIn::Slot(n, out)` with `out` omitted at 0; t4304 (`src/libs/kt-plugin-api/tests/outputs.rs`) — written (D7: `FxIn::Out`, `Node::Slot(slot, out)`, `NoSuchOutput`, project format 16 by content; t4304 in kt-plugin-api and kt-model), runs after stage 26's finish
- [x] 1.2 the planner computes an output only when read (D2); t4305 (`src/libs/kt-fx/tests/graph_outputs.rs`): no extra wire, the same plan — done: a value is (slot, output), an extra output is held right after its slot (`PlanOp::Hold { out }`), see D8

## 2. Sound
- [x] 2.1 `process_split`, `band_split` (LR4 and linear phase), Merge Sum of N; t4306 (`src/libs/kt-engine/tests/band_split.rs`) — done: `process_split`, the sound plan's extra outputs and `band_split` LR4 (D7); Merge Sum of N (D9: `SlotInputs.more`, t4304b, t4306d; the editor's further sockets, t4308b); the linear phase (D10: complementary FIRs by FFT, 85 ms reported, t4306e; the window's Phase row, t4308c)
- [x] 2.2 the outputs of `filter`, `slowed_reverb`, `delay`, `stereo_width`, the dynamics' gain (D4) — written: filter "reject", width mid/side as (M,M)/(S,−S), echo and reverb dry/wet parts weighed by the mix, gate/limiter/compressor "gain" (makeup out); plain `process` keeps its bytes (a const-generic `run`); t4306b/t4306c green (2026-12-09), t973c keeps every kind's sound

## 3. Picture
- [x] 3.1 a second target per extra output of a pass; the greenscreen's matte and spill, `channels` and `channels_merge`; t4307 (`src/libs/kt-engine/tests/fx_graph_render.rs`) — the second target (`barrier::Node::Out`, `GpuCtx.outputs`) and the greenscreen's matte done (D8); `channels`/`channels_merge` done (D11: named picture inputs, `Slot::In`, t4307b byte for byte, t4308d by mouse); the spill output (t4307c) and the Y/Cb/Cr split and join (t4307d) done
- [ ] 3.2 the rest of D4's picture rows — `edges` (t4307e), `glow` (t4307f), `vhs_tape`'s luma and chroma (t4307g) and the vignette's mask by D12's form B (t4307h; inside a geometry window t4307i and t4307j by 3.3) done; `camera_isp`'s stages and `datamosh`'s vectors: designed as D13 and D14, built as 3.2a and 3.2b
- [x] 3.3 found-defects 941, D12's fix (b): a tap kind's output read inside a geometry window is made by a pass of its own beside the fused window (the window is not cut and the line stays the fused tap's), so reading it changes nothing in the picture; t4307i then byte for byte, and the picture-edge scene (geometry 0.8 → wired vignette → geometry 1.15) added to it. The mask's pass takes the geometry the window applies to a pixel: a positioned tap inside a window counts in the window's coordinates, or the mask drifts from where the vignette darkens (spec-engine on 2fe7a384) — done: `plan::outputs_beside`, t4307i byte for byte on both scenes, t4307j the side program; the cut form stays where the side program is not exact (a decode step, K×, two such slots)
- [x] 3.2a `camera_isp`'s stages as outputs (D13, designed 2026-12-09; built 2026-12-09, `STAGE_OUTPUTS`, `Plan::stage_out`, view formats 6–8 in `s11_view.wgsl`): seven stage outputs through the View pass as `Out`, luma and chroma without YUV in the line, the View row's truncation with an output wired; t4307k, t4307l
- [ ] 3.2b `datamosh`'s vectors as an output (D14, designed 2026-12-09): `StreamKernel::outputs`, the applied vectors as a block picture, `ChainPlan::preheld`; t4307m, t4307n

## 4. Interface and close
- [x] 4.1 the dots, their names, the kind colours, the crossover's band view; t4308 (`src/apps/kt-app/src/node_editor_tests.rs`, PATH); live step — the dots, their names, a matte output's colour (dot and wire) and the live scenario `node_graph_outputs` done; the crossover's band view (frequencies dragged on a spectrum) done (t4308e, live step `crossover`)
- [x] 4.2 format by content, OTIO row; What's new; F-CMP-007 verdict; registry F10 — done: the project file by content (`has_outputs`), the OTIO envelope v21 by content (t4309), the row in "What OTIO export loses", What's new, F-CMP-007 in progress, F10 partial
- [ ] 4.3 (follow-up, spec-engine on de3ee950) an output's dot says when reading it runs its effect a second time (wherever `outputs_beside` makes it beside the line: a geometry window, a run, a K× chain — D12, D13.5): the effect graph asks the plan whether a slot's output is made beside, one fact for both axes (spec-engine on 88f8acb0)
