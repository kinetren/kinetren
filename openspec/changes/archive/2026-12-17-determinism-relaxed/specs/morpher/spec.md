## MODIFIED Requirements

### Requirement: An automated event grid in a morpher costs one cell per frame
A morpher layer whose chain holds an event grid with automated column and row counts SHALL
NOT rebuild the renderer, the effective events or the automation plan while the automation
moves. Per frame it SHALL cost one geometry series with the sample cost of the tile rule (capability
`video-fx`) and, where the layer's strength is 0, nothing of the layer. The
rendered frames SHALL hold the stored frames of the range within `FrameTol::GEOM` (determinism-relaxed: the range was
first recorded on the CPU composite before this change), in preview and export.
Why: the owner's exact case (ktprompts v26.10.18 item 8): "an event grid with automation 0 →
12×30 → 12×10 → 0 in the morpher manages to drop fps". The bound turns "is it simple?"
into a number a test holds.

#### Scenario: The owner's automation, counted
- **WHEN** a 4 s event (960×540 synthetic pattern) is partly covered by a morpher block with an event grid whose cols/rows are automated 1×1 → 12×30 → 12×10 → 1×1 (the owner's "0" clamps to 1), with fades at the block edges, and the range is rendered frame by frame through the preview path and exported
- **THEN** the renderer is built once (`prefetch_rebuilds` unchanged during the range); per frame the counters show at most one geometry series for the grid with a sample cost of at most one cell × 16 plus the outer ring plus one copy per frame pixel; frames where the strength is 0 show zero layer passes; every exported frame equals the preview frame, and the range (every other pixel of every other row, twelve frames) is within `FrameTol::GEOM` of its stored reference `t946_range`
- **TEST** t946 (`src/libs/kt-engine/tests/morph_grid_cost.rs`)

#### Scenario: The counted cost is the counted frame's
- **WHEN** two frames of the case are composed one after the other on the test process's shared engine, and the first is composed again
- **THEN** the engine's last cost is the second frame's, and each measured composite reports its own cost: the counters a bound is held to are read under the same hold of the engine as the frame (`testkit::compose_measured`), never after it — under load a parallel test's frame was counted against t946b's bound (318720 against 82944)
- **TEST** t1939 (`src/libs/kt-engine/tests/morph_grid_cost.rs`)
