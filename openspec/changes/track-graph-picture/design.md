# Design: track-graph-picture

## D1. The track stage

`VideoTrackStage.fx_in = Track::active_fx_in()`; hashed into `content` only when not empty (a line's keys
stay); `track_stage_layer` hands it on. The executor lowers it as any layer's. A time kind in a track's arm
stays transparent: a track has no second moment to read (track-stream-stage D1).

## D2. The event's own warp

`fx_graph::own_warp`: the first warp on every path to the Output (`is_whole`) — on the trunk, or past the
join of the arms. `clip_warp_in` maps by it; `clip_warp` and the engine's layer ask the same function.
A COMMAND still refuses a time kind past a join (`ReadBranches`, t3209b): a person puts Slowed before the
branch. The place exists because a layer's effects follow the target's Output with no check, as a warp of
the patch's sound lane does.

`fx_graph::line_reads`: the reads the render opens. `reads` also lists one whose own chain branches; the
render built it as a line of every ancestor, so the event's graph collapsed.

## D3. What the model adds to a branched chain

`ClipEvent::add_time_slot` and `mirror_halves`: at the trunk's end (`insert_lead` wires it: every reader of
the trunk's value reads the new slot). Appended at the Output it would open a read that branches, and the
whole batch was refused: adding Slowed to the sound of a pair whose picture branches did nothing. The
callers move masks, switches, curves and slot addresses (found-defects 906's rule).

A frame hold of an event with a Slowed in an arm drops that slot: one warp slot per chain, and the piece
stands whole.

## D4. Class walk: who walks a chain as a list

| Reader | Found |
|---|---|
| video track stage (picture, key) | the defect; D1 (t3396) |
| event, composition instance, layer live and baked | run the graph (t3254 holds all five carriers to one picture) |
| sound: event, track stage, scene hash | run the graph (t3212, t3217); the hash holds the stages' Debug |
| `clip_warp` → waveform, filmstrip, cuts, trims, reel expansion | took an arm's Slowed; D2 (t3255) |
| `MorphPatch::chain_for`/`auto_for` (the sound's warp handed to the picture) | took an arm's; D2 (t3255) |
| the render's reads over a layer-extended chain (picture and sound) | built as a line; D2 (t3257) |
| the pair's speed, the device's halves, the frame hold | appended past the join, refused; D3 (t3256) |
| OTIO (event, reel instance, track) | writes and reads `fx_in` per slot |
| copy, presets, paste, undo, effect cells (`Place::After`, `Arm`, `MorphAfter`) | carry the wiring (t3224, t3222) |
| prewarm (`run_shapes_in`), decode step and stream stage (trunk) | by the wiring |
| kt-cli `probe` | prints an event's graph; a TRACK's as a count of slots: prints its graph now |
| kt-cli `fx-cost --clip` | measures the slots one after another: says so for a branched event |
| effect cells of a TRACK | none exist (the gallery there shows the effect on a sample) |
| a stream effect of a LAYER over a branched event | passes the frame (its front would branch): found-defects 913 |
