# Video effects

## Purpose

A registry of 27 kinds of video effects (point-wise, barriers, geometry, 3D), a single
chain planner with WGSL kernels on the GPU, and the picker gallery with
thumbnails, variants and the strength axis — the picture in a cell equals the result of a click.

## Requirements

### Requirement: The video effect registry is closed by a reference cycle
Every video kind of the CLOSED built-in set — the core-owned kinds (`Geometry`, `CamMotion` as a
legacy reading) plus the built-in video plugins listed by the assembler (capability `plugins`) —
SHALL have a row in the tolerance table of the registry cycle, and the table SHALL cover that set in
both directions: a new built-in kind does not pass the completeness lock until its row is added.
Every kind MUST declare its class to the planner (point-wise / barrier / geo): a core kind by its
arm, a plugin by its manifest — an undeclared kind is refused at registration. The default of any
new parameter MUST give the former behaviour: the stored frames are not regenerated when parameters
are added. The defaults of "identity" kinds (Geometry, Pan 3D, Color Grade, Corner Pin, Drop Shadow
on an opaque frame) legitimately give one identity picture; the kind `Pan` was removed from the
registry, and it has no row in the table. A video plugin registered outside the built-in set MUST
NOT have a row and MUST NOT be required to have one.
Why: "a new variant compiles and silently does nothing" — a forgotten arm of the
classification became a barrier and broke geo series; the completeness lock makes this
a failed check, not a discovery of the user. With plugins the class moves into the manifest, and
the lock moves to registration; the references stay a property of the product (F-EXT-003).

#### Scenario: A new kind does not pass without a row
- **WHEN** a video kind is added to the built-in set without a row in the table or with a forgotten class
- **THEN** the cycle fails on the completeness lock, or the registry refuses the manifest
- **TEST** t329 (`src/libs/kt-gpu/tests/parity.rs`), t972 (`src/libs/kt-plugin-api/tests/registry.rs`)

#### Scenario: A plugin from the test door is in no reference list
- **WHEN** a plugin is registered through the test door beside the built-in set
- **THEN** it reaches the picker, and no reference list holds it
- **TEST** t976 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The ten original kernels and their properties
- **WHEN** each of the kernels of the first ten is applied to a test frame
- **THEN** the hashes match the reference; the mirror is an involution, blur preserves the mean and reduces the variance, greenscreen zeroes the alpha of the key corner, noise is deterministic by position, grid tiles are identical, the leading "Geometry" node with defaults is identity
- **TEST** t26 (`src/libs/kt-fx/tests/video_fx.rs`), t26 (`src/libs/kt-engine/tests/reverse.rs`) — the chain is applied in the single composite path, the cache stores the pre-FX frames (capability `video-plan`)

#### Scenario: A new parameter changes the picture, the default is identity
- **WHEN** an effect has gained a parameter (radius_y, thickness, noise size/colour, glow threshold/tint, VHS scan_step/jitter, key spill)
- **THEN** each non-zero value meaningfully changes the frame, and the default gives the bytes of the former kernel; the check runs over ALL channels, including those the kernel previously did not touch
- **TEST** t228 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: A grid larger than the frame does not overflow
- **WHEN** EventGrid is asked for more columns/rows than the frame has pixels
- **THEN** the grid is drawn from zero without centring, the frame size is integral, the result is deterministic
- **TEST** t299 (`src/libs/kt-fx/tests/video_fx.rs`)

### Requirement: The kernels are WGSL, held to stored frames within tolerances
A video kernel SHALL be its WGSL: the point-wise and barrier kernels of each video plugin, and
`geom_fused.wgsl`, which executes the program `geom.rs`/`plan.rs` build. There is no CPU or SIMD
copy of a kernel. The frames SHALL be held to the stored frames as capability `video-plan` states it
("The GPU is held to stored frames, only through tolerance classes"), and the planner changes with
`geom_fused.wgsl` in one commit as its "The chain plan is built in one place" says. A plugin's WGSL SHALL live in
its family crate. The fused geometry pass and the per-kind passes SHALL be assembled from the
registry's WGSL pieces when the GPU executor is created, and the assembled text SHALL be a pure
function of the registry.
Why: the owner deleted the copies (compute-kernels-render, 2026-11-04); the stored frames and the
loop over the registry are what keeps the picture from moving unnoticed.

#### Scenario: Each effect and each chain within its class
- **WHEN** each kind, geo series, pan3d chains, tap ops and K× barriers are computed
- **THEN** the divergence from the stored frames fits within the tolerance class of the kind; geo series and Pan3d — within GEOM
- **TEST** t181 (`src/libs/kt-gpu/tests/parity.rs`)

#### Scenario: The loop over the whole registry
- **WHEN** each video kind of the built-in set is run alone and "sandwiched" [grid, effect, zoom ×2], plus configured instances of identity defaults and warp-hard cases
- **THEN** the tolerance class is set by a table with a completeness lock over the built-in set; a failure of warp-hard — investigation and introduction of WARP from a measurement, not tuning GEOM
- **TEST** t329 (`src/libs/kt-gpu/tests/parity.rs`)

#### Scenario: The assembled shader joins the one path
- **WHEN** the GPU executor is created twice from the same registry, and the pilot point-wise plugin runs alone, inside a fused series and as a barrier position
- **THEN** the two assembled shader texts are identical, the fused series is one pass, and every frame is within the point-wise tolerance of its stored frame
- **TEST** t974 (`src/libs/kt-gpu/tests/parity.rs`)

### Requirement: The chain plan is built by one code
The chain SHALL be planned by the one planner of capability `video-plan` ("The chain plan is built in
one place; geometry series in one pass"), the rule's home; this requirement keeps the effects' side of
it: audio effects SHALL NOT get into the plan and SHALL NOT break a geo series.
Why: before the single planner, the chain traversal lived in two copies and diverged; a
divergence of segmentation must stay impossible by construction.

#### Scenario: Segmentation and budgets
- **WHEN** a chain contains geo steps, barriers, layer strength markers and exceeds the budget of primitives
- **THEN** the plan consists of runs/barriers/snapshots/mixes, the window is squeezed along the geo boundary, and the plan of a slice equals a piece of the plan of the whole
- **TEST** t306 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: A series of length 1 — the Legacy route
- **WHEN** a single Pan/CamMotion/Mirror without minification; a series of several geo steps; an audio effect inside a series; mirror∘mirror
- **THEN** the single one takes the Legacy route, the series goes through one fused pass, audio is transparent, the double mirror fuses into identity, the frame size of the series without resampling is integral
- **TEST** t297 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: The supersampling boundary is exactly 1 + 1/64
- **WHEN** the length of the image of an output step in the source crosses the minification threshold
- **THEN** the number of taps grows in a quantum of 1/32 px with a ceiling of 4×4, and a single Pan goes into the fused pass only above the threshold
- **TEST** t300 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: Point-wise ops inside a run are absorbed by tap ops
- **WHEN** Greenscreen/Noise or ColorGrade/Duotone/Posterize/Vignette stand between geo steps
- **THEN** the plan is one run; the key and sharpness pass through the series, the grain is deterministic, blocky and zoomed together with its stage; a vignette absorbed before the zoom darkens the stage (the zoom cuts the corners); leading/trailing point-wise ops remain barriers, and the bytes of K=1 chains are intact
- **TEST** t305, t330 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: A geo run between K× segments
- **WHEN** a single Mirror stands between two barriers with K=2 ([grid, vhs, mirror, blur, zoom ×2])
- **THEN** the plan is assembled without an assertion: the Legacy route only at equal input and output scales, a change of scale — the fused pass
- **TEST** t308b (`src/libs/kt-fx/tests/geo_fuse.rs`)

### Requirement: Geometry series — one pass of inverse mappings
Consecutive Pan/CamMotion/Mirror/EventGrid/Pan3d/CornerPin/Warp primitives SHALL
be executed in one pass of concatenated inverse maps with supersampling
over the Jacobian under minification. The plan SHALL compute Pan3d's inverse homography in f64
and hand it over in f32 rounded once; without a camera Pan3d is passthrough. CornerPin and Warp primitives
do not require a camera. Neutral parameters of a geo step SHALL be skipped
by the builder — the chain remains identity byte for byte.
Why: the owner's complaint — "a 2×2 grid → a ×2 zoom turned a checkerboard into grey":
each step resampled again; the net unit must return the detail.

#### Scenario: The net unit returns the detail
- **WHEN** a checkerboard passes through [grid 2×2 → zoom ×2] and the perspective variant [grid → pan3d → grid → pan3d ×4]
- **THEN** the contrast returns whole (255) and ≥ 150 for the perspective one; supersampling suppresses the noise variance under minification
- **TEST** t296 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: Pan3d — edges, behind the camera, without a camera
- **WHEN** Pan3d is computed with defaults, with rotation, with a point behind the camera, without a camera in the context
- **THEN** the defaults are identity byte for byte; behind the camera and outside the quad — transparency; the contour is anti-aliased by a fractional alpha; without a camera — passthrough
- **TEST** t298 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: CornerPin — perspective without a camera
- **WHEN** default corners; compression into the right half; a perspective quad; a degenerate quad; a series [grid, corner_pin, zoom]
- **THEN** the default is identity byte for byte without declaring alpha; the marker goes to the assigned corner ±4 px, outside the quad it is transparent; degeneration — a transparent matrix without NaN; the series — one run
- **TEST** t331 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: Warp primitives — nonlinear invertible maps
- **WHEN** LensDistort, Twirl, Ripple, Kaleidoscope, Cylinder3d one at a time and in a series [lens, twirl, zoom]
- **THEN** the neutrals are identity byte for byte; the centre of twirl is fixed, the marker travels along an arc; lens converges to the solution rs = r·(1+k1·r²) ±1.5 px; the first half of the kaleidoscope wedge is identical to ≤1 LSB; the centre column of the cylinder is in place; the series is one run with PerPixel supersampling
- **TEST** t333 (`src/libs/kt-fx/tests/geo_fuse.rs`)

### Requirement: K× barriers carry detail; the kernels are resolution-invariant
Barriers — every registered video kind of the barrier class, built-in or plugin, with no per-kind
list (the class is `VideoClass::Barrier` in each kind's declaration) — SHALL be executed at K× resolution under "compression
above + zoom below": K = quantum of min(net zoom of the tail, net compression from the start),
ceiling 4, ceiling of the buffer side `MAX_INTER_DIM = 4096` — a project constant,
not a device limit. The kernel MUST be invariant to K (pixel geometry ×K,
the look is the same); at K=1 — the former code verbatim. The stops of the layer's strength zero both
accumulators. The decode scale step of the input SHALL seed the compression accumulator, and the leading
barriers before the first geo run SHALL be forcibly executed in the step.
There are no switches for merge/K either in the UI or in the env.
K SHALL be decided by the host planner and handed to the kernel; a barrier kernel declares no K
rule of its own.
Why: a barrier in the middle of a series breaks it and earlier "killed" details that the series
could have returned; K is paid only where the detail is really squeezed. The rule is the host's so
that a barrier plugin unknown to the host is held to it by construction (plugin-api-barriers).

#### Scenario: A barrier does not kill the detail
- **WHEN** a checkerboard passes through [grid 2×2 → vhs(identity) → zoom ×2]
- **THEN** the contrast is ≥ 200 (before K was enabled — 0.0)
- **TEST** t302 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: The K rule and the byte anchor
- **WHEN** the tail is empty / does not zoom / compresses; squeeze-cap without a grid above; grid + zoom; neighbouring barriers; Mix between them
- **THEN** K = 1 / 1 / 1 / 1 / 2 / equal / broken; a K=1 chain with a barrier gives a fixed byte hash
- **TEST** t304 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: The decode scale step feeds the compression budget
- **WHEN** the frame arrives at S× the logical size
- **THEN** [vhs, zoom2] at S=2 gets K=2 (at S=1 — 1); the leading barrier is executed at S× by the physics of the frame; the former plans at S=1 stay intact
- **TEST** t308 (`src/libs/kt-fx/tests/geo_fuse.rs`)

### Requirement: The alpha rule applies to each step of the chain
Each video step SHALL relate to alpha in exactly one way: Produces
(creates transparency — Pan3d, Greenscreen, CornerPin), Destroys (guarantees
an opaque output — Edges) or Preserves (stays silent — all geometry, including
EventGrid). The folding is "the last declarer wins" among Produces and
Destroys; Preserves MUST NOT take part in the folding.
Why: EventGrid declared itself Destroys and erased the Produces of the neighbour above —
a title or the output of a greenscreen landed in the composite as an opaque rectangle.

#### Scenario: Folding and pixels
- **WHEN** the chain folds the declarations Produces/Destroys/Preserves; the grid tiles a transparent frame; blur is applied to an alpha frame; opaque frames go by the former path
- **THEN** the folding is correct, transparent pixels stay transparent, the blur has no dark halo, opaque frames are byte-identical to the former ones
- **TEST** t519, t520, t522, t523 (`src/libs/kt-fx/tests/geo_fuse.rs`); the composite — t521 (`src/libs/kt-engine/tests/transitions_video.rs`, capability `video-plan`)

### Requirement: Memoization of the composite does not break "preview == export"
A composed frame SHALL be memoized as capability `video-plan` states it ("Memoization of the
composite and its key", the rule's home); this requirement keeps the effects' scenario: a stale value
MUST NOT be read after a change of parameters, a shift of the clip, an edit or a move of the camera,
and the cold and the warm compose equal the export frame.
Why: a chain of four effects is tens of ms per frame, without memoization a warm loop does not play;
but a cache that sees a static hash and is blind to the per-frame camera gave out stale results.

#### Scenario: Cold, warm, after an edit, and export
- **WHEN** a repeated compose of an FX clip; a curve edit of the chain; the frame of the export
- **THEN** the repeat is byte-identical; the edit gives another frame, not a stale one; the cold and the warm compose equal the export frame
- **TEST** t191 (`src/libs/kt-engine/tests/fx_auto_render.rs`), t67 (`src/libs/kt-engine/tests/golden_export.rs`) — the frame-plan side is in capability `video-plan`

### Requirement: The effect thumbnail is "fit and apply", and no more
A cell of an event or a morpher (a variant, a strength-axis point, a library preset) SHALL be the
frame the preview composes after the click: the project the player plays at the cursor's moment,
the candidate at the tail of the event's chain (its track soloed) or of the morpher's video patch,
composed by `frame_plan` on the offline side engine at the REFERENCE size (320×180), then shrunk
into the cell. A second path that re-creates the chain around the effect in the UI MUST NOT be
introduced. Until the composite is complete the cell SHALL show Loading — never the sample, a
source still or a partial composite. The built-in sample (held by its stored reference, with a transparent
variant) is the base only where no chain exists: the sample job is "fit and apply" of the chain on
the offline engine with `in_scale = 1`; its icon of a kind with an identity default is the first
variant; the grain of noise SHALL be pinned to the tick.
Why: the picture in the picker must coincide with what results after a click; the owner
(2026-11-14): "IT IS NOT ALLOWED ANYWHERE for effects to be applied past the chain" — a still with
"chain + candidate" showed Datamosh's candidates over the un-moshed frame (found-defects 460).
Pixel parameters give a different strength at 96×54 and at 1080p — the reference size stays.

#### Scenario: The sample is frozen and deterministic
- **WHEN** the sample is generated twice in three sizes/modes
- **THEN** the two runs are equal byte for byte, each pattern is within `FrameTol::BILINEAR` of its stored reference (`t544_<name>`), the sizes and the alpha flag are correct
- **TEST** t544 (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: The sample feeds every class of effects
- **WHEN** a mirror on any axis, greenscreen, colour, blur/sharpen/edges/pixelate/raster are applied to the sample
- **THEN** each result differs from the input, and greenscreen produces pixels with zero alpha
- **TEST** t544b (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: Identity remains identity, the variant does not
- **WHEN** the thumbnail is computed for the identity default of a kind and for its variant with zoom
- **THEN** the default equals the fitted sample, the variant differs
- **TEST** t544c (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: A shadow requires an alpha sample
- **WHEN** DropShadow is computed on an opaque sample and on an alpha sample
- **THEN** on the opaque one — passthrough, on the alpha sample — not
- **TEST** t544d (`src/libs/kt-fx/tests/fx_thumb.rs`)

#### Scenario: The candidate goes where the click puts it
- **WHEN** a scene is made for an event on the second video track with a bypassed slot, for a missing event and for a missing morpher
- **THEN** the candidate stands at the tail of the event's chain unbypassed, only that event's track is soloed, and the missing places give no scene
- **TEST** t2554 (`src/apps/kt-app/src/fx_thumbs.rs`)

#### Scenario: A cell is the frame after the click
- **WHEN** a cell renders the candidate mirror for an event with posterize on a track with its own posterize stage
- **THEN** the cell equals, byte for byte, the offline composite of the project with mirror appended, fitted into a cell, and differs from the chain over the sample
- **TEST** t2555 (`src/apps/kt-app/src/fx_thumbs.rs`)
- **PATH** open an event's effects window, wait out the misclick guard: each cell of the gallery shows the event's frame as the preview will after that click

#### Scenario: A cell after Datamosh shows the candidate over the mosh
- **WHEN** a cell renders the candidate mirror for shot B of a cut mosh (datamosh on shot B), inside the mosh
- **THEN** the cell equals the composite after the click (the history pre-rolled) and differs from mirror over the un-moshed frame
- **TEST** t2556 (`src/apps/kt-app/src/fx_thumbs.rs`)
- **PATH** open the effects window of an event with Datamosh: the cells show "Loading" while the history is computed, then each candidate over the mosh

### Requirement: Built-in variants — a named configured state
Each video kind in the picker registry SHALL have 2–3 built-in variants —
instances of the same kind with parameters set BY NAME through
`set_param`; a variant MUST differ from the template, stay within the bounds of the spec,
and have a name in the five translation catalogs. The order is from weak to strong, the first
cell MUST NOT be identity. The check of bounds is strict: if you hit the f32
ceiling — move the value back, do not weaken the test.
Why: the thumbnail strip needs WHAT to show; library presets do not belong to the kind.
A typo in a parameter name silently makes a variant a copy of the template.

#### Scenario: The variants are distinguishable and within the spec
- **WHEN** the variants of all video kinds of the registry are enumerated
- **THEN** each differs from the template, all numeric values are within the specs after `set_param`, the names are translated into all languages
- **TEST** t543 (`src/apps/kt-app/src/fx_registry.rs`)

### Requirement: The thumbnail service is a service, not a task
Thumbnails SHALL be computed only by a dedicated service: its scheduler lane, a LIFO queue with
deduplication, cancellation by generation, a RAM LRU of 256 cells. A scene cell's sources SHALL be
the service's own, opened on its lane as the composite names them (invariant 5's offline path: not
shared, no promised pace, finite, cancellable by generation and by the lane's pause), with a cache,
a stream memo and a build memo of its own; the last cell window to close drops them. The cell key is
(base, recipe); a scene's base names the project's revision, the place and the moment, its recipe
the candidate. The 800 ms mis-click guard SHALL guard opening and decoding: before it a scene cell is
Loading and asks nothing. A cell that cannot complete SHALL NOT be asked again until the windows
close. The egui texture cache lives in the service.
Why: scrolling/zooming and opening the picker do not generate decode requests of the live path (the
cache invariant); a real frame needs the event's files and history, and at rest the service costs
nothing.

#### Scenario: Queue, LRU, recipe, delivery, guard
- **WHEN** requests are placed, the generation grows, the LRU overflows, the chain/moment/camera changes, a request is delivered
- **THEN** the latest request goes first, duplicates collapse, the old generation is cancelled, the oldest is evicted, the recipe distinguishes only what changes the picture, and the delivered cell has the cell's size
- **TEST** t546 (`src/apps/kt-app/src/fx_thumbs.rs`)

#### Scenario: Render path — request first, then texture
- **WHEN** the picker context asks for a cell's texture
- **THEN** first a request is placed and `None` is returned; after the worker finishes, the texture is returned
- **TEST** t546g (`src/apps/kt-app/src/fx_thumbs.rs`)

#### Scenario: A scene cell waits for the guard, a failed one is not retried
- **WHEN** a scene cell is asked before the guard, then after it while it is marked failed, then the windows close
- **THEN** nothing is queued before the guard, the failed cell is not queued again, and closing forgets the failure
- **TEST** t2557 (`src/apps/kt-app/src/fx_thumbs.rs`)
- **PATH** open an effects window: for the first 800 ms every cell reads "Loading" and no file is opened

#### Scenario: An open gallery of a heavy event costs nothing at rest
- **WHEN** the gallery of an event carrying Datamosh then VHS Tape is open, its cells composed, and the pointer moves over it for 60 frames
- **THEN** no cell is rendered or asked again
- **TEST** t2559 (`src/apps/kt-app/src/idle_tests.rs`)
- **PATH** open the effects window of an event with Datamosh and VHS Tape, click "+ effect…": the cells read "Loading", then show the candidates over the mosh; moving the mouse over them changes nothing

#### Scenario: A stopped scene cell publishes nothing
- **WHEN** a scene cell's job runs with its stop already asked (the picker moved on)
- **THEN** it comes out as stopped, with nothing composed
- **TEST** t2558 (`src/apps/kt-app/src/fx_thumbs.rs`)

### Requirement: Picker gallery — WYSIWYG, and the click reaches the model
The effect row SHALL show the category icon, the name and a strip of cells
(variants and the suitable single-effect presets); the audio picker stays
text-only. A cell SHALL be the frame after the click (the effect thumbnail requirement), at the
cursor tick inside the event (frozen only during playback); a morpher's cells at the cursor kept
inside its span. A cell without its composite reads "Loading". The popup MUST close only by a click
outside or by an explicit choice; a cell below the scroll fold MUST NOT be drawn or requested.
Categories are grouped once at draw time; the caption is truncated to one line;
the accessible name of a cell is compound ("Blur Heavy").
Why: the egui menu default is "close on any click" — the gallery would be stillborn;
an invisible cell published a rectangle to the timeline, and the
live scenario clicked past the popup.

#### Scenario: A click on a cell reaches the model
- **WHEN** a click on a variant cell inside the popup
- **THEN** an effect with the parameters of exactly this variant appears in the event's chain; input inside the popup does not close it
- **TEST** t547 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Layout is stable and truncated
- **WHEN** the gallery is laid out with long names, repeated categories, and in the audio picker
- **THEN** the caption is truncated and no wider than the cell, the category heading appears once, the width does not jump with the query, and audio cells have none
- **TEST** t548 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Moment and camera of the strip — by engine rules
- **WHEN** the strip computes the event tick for a reversed clip and resolves the camera for the Pan 3D variant
- **THEN** the map "event tick → source frame" is one and the same as for the filmstrip and waveform and knows about reverse; the camera rule is one: pinned → active → default
- **TEST** t549 (`src/apps/kt-app/src/thumbs.rs`), t545 (`src/libs/kt-engine/tests/cam_resolve.rs`, capability `video-plan`)

### Requirement: Strength axis — a mix of curated neighbours; a click gives a variant
Horizontal drag over a cell SHALL lead a blend of the two neighboring points of the row
[template, variant₀, variant₁, …] and put into the model exactly what is shown; a click without
movement MUST give exactly the named variant. The axis is quantized (8 steps per interval), the edges stop
the drag, and the count starts from the center of the cell by the absolute pointer position.
Blending two states of one kind: numbers linearly, non-numeric values from the nearest end, the ends byte-for-byte; different kinds are not blended; a blend
stays within the spec across the whole registry. "Main parameter" for a kind is NOT declared.
Why: VHS and Color Grade have four equal parameters, Mirror has no numeric ones, Corner Pin has eight coordinates — a main parameter cannot be declared;
the variants already define a useful range.

#### Scenario: Drag puts a blend, a click puts a variant
- **WHEN** a drag from "Heavy" by half a cell to the left; a click without movement
- **THEN** the model holds a radius between "Soft" and "Heavy"; the click gives exactly "Heavy"
- **TEST** t551 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Row arithmetic
- **WHEN** a shift by a fractional number of cells, past the left and right edges
- **THEN** the position is quantized to 8 steps and clamped to the edges
- **TEST** t551b (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Blending states of one kind
- **WHEN** two instances of one kind are blended at t = 0, 0.5, 1, and for each kind in the registry
- **THEN** the ends are byte-for-byte, non-numeric values come from the nearest end, different kinds are not blended, the result is within the spec
- **TEST** t550 (`src/libs/kt-model/tests/fx_lerp.rs`)

### Requirement: The "Geometry" node — leading, mandatory, movable
Each video event SHALL have exactly one LEADING "Geometry" node in the chain (the conform rule
"follow the project" or its own, crop in fractions of the source, position in fractions of the canvas,
zoom, rotation, anchor); only the leading node carries the rule. Deleting the leading node SHALL
be rejected with a reason; reordering along the chain SHALL be an ordinary operation; a "Geometry" node without
a rule SHALL be addable from the catalog any number of times. Effects BEFORE the leading node SHALL
run in source space (a buffer of decode size), AFTER it — on the canvas; Pan3d and
CamMotion remain effects and by default stand above the conformed frame. The kind `Pan` SHALL
be absent from the registry; a leading node with defaults SHALL be an identity and SHALL share the
identity hash with the earlier identity kinds. The order inside the node — crop, (place for the mask), placement — is fixed, so that a mask does not rewrite the node.
Why: in Vegas, Pan/Crop is the first node of the chain and draggable ("effects applied before
or after any event panning and cropping"), and the owner asked for "not worse, but cooler"; the dead
combo of three Pan modes is exactly the extra widget of rule 9.

#### Scenario: The leading node cannot be deleted, is moved, is added again
- **WHEN** the user deletes the leading node, moves it after Blur, adds a second "Geometry" node, and `FxInstance::all()` is read
- **THEN** the deletion is refused with a reason; the move and the second node succeed; the second node has no rule; `Pan` is absent from the registry; the node with defaults is the identity
- **TEST** t716 (`src/libs/kt-model/tests/fx_chain.rs`)

#### Scenario: Before the node — source space, after — canvas
- **WHEN** on a vertical source the chain is Blur → Geometry and Geometry → Blur; the vertical source is rotated 90° into 16:9
- **THEN** the frames differ (blurring the field versus blurring the material); the rotated source fills the canvas without margins
- **TEST** t717 (`src/libs/kt-fx/tests/video_fx.rs`)

### Requirement: The effect catalogue is measured against the market and grows in ranked waves
The video effect catalogue SHALL have one reconnaissance note (F-FX-007,
`docs/features/fx/catalogue/market-catalogue-and-waves.md`) that lists EVERY built-in kind by its
id exactly as the registry has it (video effects, audio effects, the layer marker, transitions,
generators), groups what other editors offer by what people use, and gives each group a verdict
from a closed vocabulary: `have`, `wave Wn`, `deferred (<dependency>)`, `rejected (<reason>)`. A
row whose market side could not be checked live SHALL carry `[NOT VERIFIED]`. New video kinds
SHALL arrive only through a wave of that list: each wave is its own change, built as plugin
family crates under `src/plugins/` (capability `plugins`), and it names the note ids it depends
on. A wave that brings back a kind or a mode listed under "Rejected and why" of the video-fx,
transitions or audio-fx design SHALL carry the line `Revision: <decision> — <reason>`. Every FX
item of the owner's claims files (ktprompts) SHALL have a row with a verdict.
Why: the owner — "we are slipping badly on effects and transitions, far behind CapCut and the
like" (2026-10-27). A catalogue that is not compared with the code drifts the day the next kind is
added; a wish list without a rank is how the "67 niche plugins" become 67 half-done kernels; and
two of the obvious names (a directional blur, sepia/invert kinds) were rejected earlier with
reasons that must be answered, not forgotten.

#### Scenario: The note lists exactly the built-in kinds
- **WHEN** the guard reads the five "Our catalogue" lists of F-FX-007 and the registries
  (`FxInstance::all()` split by class, the layer marker, `TransitionKind::ALL`, the generator
  tags — after `plugin-api-stage1`, the assembler's closed list plus the core-owned kinds); then a
  temporary copy of the note with one id removed and one id invented is checked
- **THEN** each list equals its registry as a set and the counts in the list headings (18, 1, 27,
  33, 15 today) equal the registry sizes; both broken copies are red and the message names the
  missing and the extra id
- **TEST** t978 (`src/apps/kt-cli/tests/fx_catalogue.rs`)

#### Scenario: The wave list names only existing notes and capabilities
- **WHEN** the guard reads the Verdict of F-FX-007 and the waves of the change design, and
  collects every `F-XXX-NNN` id and every `openspec/specs/<cap>/` path they name; then a copy with
  an invented id `F-FX-099` is checked
- **THEN** every id is the `id:` of an existing note under `docs/features/` and every capability
  directory exists with a `spec.md`; the copy is red and names `F-FX-099`
- **TEST** t979 (`src/apps/kt-cli/tests/fx_catalogue.rs`)

#### Scenario: Every catalogue row has a verdict from the closed vocabulary
- **WHEN** the guard reads the "What people use, against what we have" table of F-FX-007
- **THEN** every row's last cell starts with `have`, `wave W<n>`, `deferred (` or `rejected (`;
  every `wave W<n>` names a wave that exists in the Verdict list; a `rejected (` or `deferred (`
  cell carries a non-empty reason or dependency; a market cell either cites a numbered source of
  the note's Sources list that was opened live (`(src N)`, the source carrying no `[NOT VERIFIED]`)
  or carries `[NOT VERIFIED]` itself; copies with an unknown verdict, an unknown wave, an empty
  reason, an unmarked unchecked row and a cite of an unopened source are each red with the group
- **TEST** t980 (`src/apps/kt-cli/tests/fx_catalogue.rs`)

#### Scenario: Reviving a rejected idea is an explicit revision
- **WHEN** the guard reads the "Rejected and why" sections of `openspec/specs/{video-fx,transitions,audio-fx}/design.md`,
  takes the closed list of rejected names kept in the test (directional blur, sepia/invert as
  kinds, a node graph, a transition progress curve, stylised audio transitions, a gallery of live
  transition previews), and scans the waves of F-FX-007 and of the change design for them
- **THEN** every wave that names one of them carries a line `Revision: … — …` in the change
  design; a copy where W2's directional blur loses its revision line is red
- **TEST** t981 (`src/apps/kt-cli/tests/fx_catalogue.rs`)

#### Scenario: The owner's FX items all have a row
- **WHEN** the guard takes the closed list of FX items of `ktprompts_v26.10` recorded in the test
  (fisheye lens corners; dirt/drops/flares on the lens; letters as physical objects; inertia of
  letters under rate; the "67 niche plugins" reference; jag edit by time remap; parallax; text
  blending and shapes holding sources; homothety; bump mapping; buffer + blend levels; audio-driven
  zoom; blur on one word of a ticker; fisheye switched on by speed changes)
- **THEN** each item is found in the note's table or its "owner's items" list with a verdict; an
  item removed from the note makes the guard red with the item's name
- **TEST** t983 (`src/apps/kt-cli/tests/fx_catalogue.rs`)

### Requirement: The VHS tape simulation writes the signal onto a modelled tape and reads it back
The kind `vhs_tape` SHALL compute its picture by the physical chain of a VHS recorder and player
(`docs/features/fx/simulate/vhs-tape-simulation.md`), not by image operations:
- the frame is resampled onto the standard's signal grid at 4 fsc (PAL 1135×576, NTSC 910×480);
- the luma is pre-emphasised (τ 1.3 µs, ×5), clipped and frequency-modulated between the sync tip
  and white carriers (PAL 3.8–4.8 MHz, NTSC 3.4–4.4 MHz) by a phase accumulator;
- the chroma is band-limited and recorded as colour-under (626.953 / 629.371 kHz) with the per-track
  rotation (PAL 0 / −90° per line, NTSC −90 / +90°) under the FM, through tape saturation;
- each row is read by the head of its field through the channel of that head: spacing loss, gap loss
  and, for the strip of the neighbour track under the head, the azimuth loss of the ±6° gaps, with
  gains given by the head-to-track geometry (track pitch per speed, head widths of a two- or four-head
  drum, tracking offset, scan-angle mismatch, still), plus tape and amplifier noise and dropouts;
- the output switches heads at the switching point before the field's end;
- playback FM-demodulates, compensates dropouts, de-emphasises, demodulates the colour-under with the
  track's rotation undone, applies ACC and the 1 H (NTSC) / 2 H (PAL) comb, and reads the rows with
  the time-base error of the tape unless a TBC is on.
Its parameters SHALL be physical quantities in their units (µm of spacing, gap, tracking and skew;
µs of dropout length, switching skew and jitter; dB of head output and C/N; per head and per drum;
the standard, speed, deck count, head count, transport, TBC, DOC and comb). With one deck the same
drum records and plays; with two, the record drum's head defects are written into the tape and the
play drum adds its own. The output is opaque. The imitation `vhs` stays unchanged.
Why: kkt-26.11.01 V1, the owner: "really take a VHS tape, really write a magnetic signal onto it,
then really read it back"; answer 4: "you … completely ignore the complexity of the effects'
physical mechanics". The root rule: an imitation is not a simulation.

#### Scenario: Without impairments the FM round trip gives back the luma
- **WHEN** a luma ramp and a bar pattern pass through the chain with ideal heads (no spacing, a
  minimal gap, the head exactly on its track, no noise, no dropouts, no chroma, no saturation)
- **THEN** the demodulated, de-emphasised luma equals the record-side band-limited luma within 1.5 %
  of the white level away from the clipped edges, and the FM carrier measured on the written signal
  is the standard's sync-tip and white frequency within 1 %
- **TEST** t1180 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: Colour-under halves nothing of the luma and cuts the chroma
- **WHEN** a horizontal sinusoid sweep is put into the luma, then into U, and measured at the output
- **THEN** the luma passes 1.0 MHz within 3 dB of its 0.2 MHz level; the chroma at 1.0 MHz is at
  least 12 dB below its 0.2 MHz level (the colour-under bandwidth ~0.5 MHz)
- **TEST** t1181 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: A clogged head kills every other field
- **WHEN** the playback head A's spacing is 3 µm (head B clean)
- **THEN** the even rows (field A) are noise — their error against the clean run is at least 8×
  that of the odd rows — while the odd rows stay within the clean run's error
- **TEST** t1182 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: The tracking knob moves the noise bar
- **WHEN** two decks with a scan-angle mismatch (skew) play with the tracking offset at two values
- **THEN** the noise per row has a bar where the head leaves its track, and the bar's position moves
  in the direction and by the amount the geometry predicts (Δu = −Δtracking / skew, within 0.06 of a
  field); at a centred tracking with no skew there is no bar
- **TEST** t1183 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: Azimuth rejects the neighbour's FM and lets its chroma leak, which the comb cancels
- **WHEN** the neighbour-track kernel of a row with a strip w of the neighbour under the head is
  measured at the FM and colour-under frequencies, and a picture whose two fields differ is played
  with the head half on the neighbour, with the comb on and off
- **THEN** the kernel's transfer follows sinc(π·w·tan 12°·f/v) within 1.5 dB at both frequencies
  (≥ 20 dB more loss at 4.3 MHz than at 0.63 MHz); the neighbour's luma leaks less than its chroma;
  the comb reduces the chroma leak by at least 10 dB
- **TEST** t1184 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: Time is the only state
- **WHEN** the same frame is rendered twice at one timeline position, at two positions, and a sequence
  of positions in reverse order
- **THEN** one position gives identical bytes, two positions give different noise and dropouts, the
  reverse order gives the same bytes per position; the kernel calls no platform transcendental
- **TEST** t1185 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: The GPU graph is within its tolerance of the stored frames
- **WHEN** the kind runs on the GPU executor at its defaults and at each preset, PAL and NTSC, at K=1
  and K=2, on a frame with alpha
- **THEN** the result is within `FrameTol::SIGNAL` of the stored frames, and the graph is deterministic on
  the device
- **TEST** t1186 (`src/libs/kt-gpu/tests/vhs_tape.rs`)

#### Scenario: Still on two heads shows a bar, on four heads it does not
- **WHEN** the transport is still on a two-head and on a four-head drum
- **THEN** the two-head picture has a noise bar inside the field (the scan crosses one pitch); the
  four-head picture has none and its two fields carry the same lines
- **TEST** t1188 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: LP is noisier, not softer
- **WHEN** the same picture is played at SP and at LP on a two-head drum
- **THEN** the noise at LP is at least 2 dB higher, and the luma response at 1 MHz is the same within
  1 dB (the writing speed, hence the wavelength, is unchanged)
- **TEST** t1189 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: A defect of the recorder survives a clean player; a chipped head flickers
- **WHEN** two decks play, the RECORD drum's head A clogged and the play drum clean; and one deck with
  head B chipped (output −6 dB, a 0.6 µm gap)
- **THEN** field A is noise in the first case although the playing heads are clean; in the second the
  odd rows are noisier than the even rows by at least 6 dB
- **TEST** t1190 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: The TBC removes the line jitter and the switching skew, not the switching noise
- **WHEN** a picture with vertical edges is played with jitter and switching skew, with and without a
  TBC, and the switching point is moved
- **THEN** without the TBC the edge position varies between rows and the rows after the switching
  point are displaced by the skew; with the TBC both are gone; the rows affected follow the
  switching point
- **TEST** t1191 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: The dropout compensator hides dropouts with the line before
- **WHEN** a worn tape with many dropouts is played with the compensator on and off
- **THEN** the error of the rows with dropouts is at least 2× lower with the compensator on
- **TEST** t1192 (`src/plugins/fx-video-tape/tests/physics.rs`)

#### Scenario: The effect window shows the deck face
- **WHEN** the effects window of an event with the VHS tape simulation is opened, and the head
  selector picks head B and sets it to "chipped"
- **THEN** above the parameters a deck face shows the drum with its heads, the speed switch, the
  tracking knob and the deck count; the chosen head is drawn in the chipped colour and the passport
  values of that head changed to the chipped preset's
- **PATH** select an event → Effects (+ effect) → pick "VHS tape (simulation)" → the effects window
  shows a deck face (a drum with two heads A and B, SP/LP/EP, a tracking knob) over the parameter
  grid → click head B on the drum → the head selector names B → pick "Chipped" → head B turns the
  chipped colour, its output and gap fields change
- **TEST** t1193 (`src/apps/kt-app/src/vhs_tape_tests.rs`)

### Requirement: The datamosh is a motion-compensated codec run inside the effect and broken by its rows
The kind `datamosh` SHALL be a SIMULATION of a broken inter-frame stream, never an image
operation: it SHALL contain its own block codec — Y'CbCr 4:2:0 planes at its encoded height,
block-matching motion estimation within a search range, a closed prediction loop over a
reference buffer, a DCT residual quantised by QP and a GOP with I-frames at the stream start, at
the cut and every `gop` frames (0 — only at the stream start, the cut and the resets). Its breakages SHALL be rows of
its passport, and every quantity that may change from frame to frame SHALL take curves: the gates
`mosh` (I-frames dropped while on), `reset` (a key rising to on forces an intact I-frame), `bloom`
(the run's first P-frame repeats), `freeze` (the reference stops updating), the quantiser, the vector
scale and rotation, the residual kept and the macroblock-loss probability. Only the structural rows
take none: the GOP, the block, the search range, the encoded height, the frames from the event before,
the second input (the event on the track above or below), the vector swap and the seed. No range is
capped below what the quantity physically allows: GOP to 600, search to 64 px, 300 frames before the
cut, 144–1080 lines, vector scale ±16; the quantiser keeps the codec's own 0–51.

Why: the owner asked for "a real motion-compression path that we can break carefully with
parameters", not the glitch imitations we have (F-FX-011; root rule imitation ≠ simulation); on the
first build: "no curves … no way to reset the effect, at least by keys on the curves … on the beat …
the GOP is limited to 60 for some reason, and probably the other parameters too".

#### Scenario: An intact stream reproduces its input within the quantiser
- **WHEN** a moving picture goes through the codec with no breakage at QP 10 and at QP 30
- **THEN** every decoded plane differs from the source plane by no more than the quantiser's bound, the mean error grows with QP, and the error does not grow along the GOP (closed loop)
- **TEST** t1235 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: A dropped I-frame at the cut moves the previous shot with the new shot's motion
- **WHEN** the stream starts in the event before (shot A, a still texture) and the `mosh` gate is on at the cut into shot B (another texture moving right), so the cut's I-frame is dropped
- **THEN** after the cut the output keeps A's texture, displaced by B's motion, and does not show B; with the I-frame intact the output is B within the quantiser
- **TEST** t1236 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: Bloom repeats one vector field
- **WHEN** the `bloom` gate is on over frames b … b+N
- **THEN** each frame b+1 … b+N is the previous output predicted by packet b's vectors (plus its residual), so the moving region keeps travelling by the same displacement, and after b+N the stream continues with its own packets
- **TEST** t1237 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: A frame is the same bytes however it is reached
- **WHEN** frame N inside a mosh — constant gates, a bloom run, a freeze run, a beat of mosh on / reset key / mosh off drawn by curves — is rendered after rendering 0 … N−1 in order, after a seek with an empty memo, with a memo of 1 byte, and twice on two threads
- **THEN** the bytes are identical in every case
- **TEST** t1238 (`src/plugins/fx-video-codec/tests/codec.rs`), t1239 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: The other breakages change the stream they name
- **WHEN** the `freeze` gate is on over a run, the vectors are taken from a second input, the vectors are scaled by 0 or swapped, and macroblocks are lost with probability 0 and 1
- **THEN** a frozen run predicts every frame from its first picture and leaves its trace after it; transplanted vectors move the own picture by the second input's motion; scale 0 holds the picture; probability 0 equals the clean stream and probability 1 differs from it, deterministically per seed
- **TEST** t1243 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: The person resets the mosh on the beat with curve keys
- **WHEN** the `mosh` gate is on and a `reset` key rises to on at frame 10; and, in another stream, `mosh` turns off at frame 5 with a GOP of 12
- **THEN** frame 9 is the previous shot dragged, frame 10 is the new shot's intact keyframe and frame 14 is the new shot; in the other stream the cut's keyframe was dropped (frame 9 moshed) and the keyframe at 12 is intact; the curve values are part of the keys
- **TEST** t1245 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: A region of interest confines the mosh
- **WHEN** the host gives a region covering the left half of the frame (a stand-in for a mask or an object detector)
- **THEN** inside it the frame is the broken stream's, outside it the intact stream's, byte for byte; without a region the whole frame moshes; the region's identity is in the output key
- **TEST** t1244 (`src/plugins/fx-video-codec/tests/codec.rs`)

### Requirement: The engine runs a stream stage in the plan's common code with random access
A layer whose chain holds a `Stream` slot SHALL take as its pre-FX frame the stage's output,
computed in the plan's common code before the executor runs, fitted to the layer's decode size
and opaque; the slot SHALL be removed from the chain the executor sees. The order SHALL ask the
stream's frames at the stream's input size (the requirement "A stream's input follows the layer's
size") — the frame at N, and the history the memo does not cover — and no frame at the ordinary
decode quality. The layer's content key SHALL carry the decoded
frame's key. Export SHALL pre-roll the codec before a frame whose history the memo lacks, in
batches bounded by its cache budget. A stream slot on a reel instance or a track stage SHALL be
skipped.

Why: invariants 4, 7 and 11 — the order equals the read, one composition code, the same bytes
whatever the start (`datamosh-codec-path` design D3–D6); the input size since kkt-26.11.18b U2
(`mosh-sharp` design D2).

#### Scenario: A reset key on the event ends the mosh on the beat
- **WHEN** the event carries a `reset` curve rising to on at a frame, with the `mosh` gate on
- **THEN** the engine reads the slot's rows per frame with their curves: before the key the frame is far from the intact codec's, on and after it close to it; a seek to a frame after the key equals playing up to it
- **TEST** t1246 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: Seeking to a frame equals playing up to it
- **WHEN** a project with a cut-mosh is composed at frame N after composing 0 … N−1, and by a fresh renderer with a fresh memo directly at N
- **THEN** the frames are byte-identical, and differ from the same project without the slot
- **TEST** t1241 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: Export in chunks equals export in one go
- **WHEN** a range containing a mosh is exported in one go, and again as three range exports — each with a fresh renderer, memo and cache, one starting inside the mosh (harder than a chunk boundary, which keeps the memo)
- **THEN** the concatenated pieces are byte-identical to the whole
- **TEST** t1242 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: The order asks what the stage reads
- **WHEN** `layers_at` is asked at a frame inside a mosh with an empty memo, and again after that frame was composed
- **THEN** the first answer holds the history at the stream's input size — 144 lines in a 90-line layer are ordered at the layer's size — (the event before included) and no other size; the second holds only the next frame's own source
- **TEST** t1248 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: A person moshes a cut in the editor
- **PATH** add two clips back to back on one track → select the second → FX → pick Datamosh "Cut mosh" → play across the cut → the first clip's picture keeps moving with the second clip's motion after the cut
- **WHEN** the live scenario runs on our fixtures
- **THEN** the frames after the cut differ from the same frames without the effect, and the screenshots of each step are saved
- **TEST** live `datamosh.py` (`src/scripts/live/datamosh.py`, via `src/scripts/live-check.sh`)

### Requirement: The mask rasterizer — shapes, antialiasing, feather with falloff, expansion, modes
One kt-fx function SHALL turn an ordered mask list, an affine "reference-normalized → raster px" and a
raster size into an 8-bit coverage: a rectangle (with corner roundness), an ellipse and a closed cubic
Bézier path are flattened deterministically; the inside is the nonzero winding at pixel centres; a
signed distance to the contour is computed in a band around it; one mask's coverage is a one-pixel
ramp without feather and `falloff(clamp(0.5 + d/feather))` with it (centred on the contour; falloff
linear or smoothstep), where `d` includes the expansion; then invert and opacity. Masks SHALL combine
top to bottom by the soft Boolean forms: add `a+m−am`, subtract `a(1−m)`, intersect `am`, difference
`a+m−2am`, starting from empty — or from the full frame when the first mask subtracts or intersects.
Feather and expansion are in px of the reference frame and scale with the raster, so a mask covers the
same region at every preview quality. The coverage SHALL be the same bytes run to run on one machine and
within `FrameTol::BILINEAR` of its stored reference on every platform (determinism-relaxed); a bounded memo keyed by the
static masks, the affine and the size MUST be invisible to the bytes.
Why: F-MSK-001 — feather and expansion are the classic controls; resolution invariance is why the
coordinates are normalized; determinism is invariant 11.

#### Scenario: Shapes cover their area with antialiased edges
- **WHEN** a rectangle, a rotated rectangle, a rounded rectangle, an ellipse and a Bézier path approximating a circle are rasterized without feather
- **THEN** the coverage sum equals the analytic area within 0.5 %; edge pixels take intermediate values, pixels a pixel away from the contour are 0 or 255; the Bézier circle matches the ellipse within one LSB on 99 % of pixels
- **TEST** t1266 (`src/libs/kt-fx/tests/masks.rs`)

#### Scenario: Feather, falloff, expansion and resolution
- **WHEN** a disc is rasterized with feather 0/20/80 px, both falloffs, expansion −10/+10 px, and the same mask at 1/4 and at 1/1 of the raster
- **THEN** the profile across the edge is monotonic, the 50 % level stays on the contour (moved by the expansion exactly), a wider feather is wider, smooth is steeper in the middle than linear; the 1/4 raster equals the 1/1 raster box-downsampled within 3 LSB
- **TEST** t1267 (`src/libs/kt-fx/tests/masks.rs`)

#### Scenario: The coverage is deterministic and the memo is invisible
- **WHEN** a fixed scene of masks is rasterized twice, with and without the memo
- **THEN** the coverage is within `FrameTol::BILINEAR` of its stored reference `t1269_coverage`, and the bytes are equal with and without the memo
- **TEST** t1269 (`src/libs/kt-fx/tests/masks.rs`)

### Requirement: The camera effect simulates a sensor and an ISP, stage by stage
The built-in barrier plugin `camera_isp` (family `src/plugins/fx-video-camera`) SHALL take the
frame as a picture another camera DEVELOPED, SHALL unprocess it into a scene in linear light (the
source's transfer curve, saturation matrix and white balance undone), and SHALL produce the picture
a simulated camera records of that scene: the lens (defocus, distortion, lateral CA, cos⁴
vignetting, colour shading, the 4-spot OLPF); a colour filter array of the layouts RGGB, BGGR,
GRBG, GBRG, Quad Bayer, X-Trans, RGBW and RGB-IR, with spectral crosstalk, Gr/Gb imbalance and an
IR-cut filter whose absence lets the estimated near-infrared into every pixel through the dyes' NIR
transmission; a sensor in electrons (quantum efficiency per channel, full well, Poisson shot noise,
dark current with DSNU, PRNU, hot and dead pixels, blooming into the neighbours, row noise and a
column fixed pattern, read noise, analog gain, black pedestal, ADC depth and clipping); and an ISP.
EVERY defect of the lens and the sensor SHALL have the ISP block that real cameras use to remove
it, and each block SHALL be bypassable and mis-tunable: black-level subtraction (the pedestal and
the dark mean, with a tuning error), the optical-black row/column correction, defect-pixel
correction, green equalisation, raw noise reduction by the sensor's noise model, RGB-IR
subtraction, lens shading and colour lens shading correction, white balance and digital gain,
demosaic (bilinear, Malvar–He–Cutler or edge-directed) under an assumed CFA phase, dewarp and
lateral-CA correction, highlight handling, the colour correction matrix, a tone curve, YUV denoise,
false-colour and purple-fringe suppression, sharpening, BT.601/709 YUV with 4:4:4/4:2:2/4:2:0
chroma and a decoder matrix. A `view` row SHALL show the picture after any stage (the scene, the
light through the lens, the pixel charge, the raw, the raw after each correction, the demosaic,
the lens correction, luma, chroma). The picker SHALL offer the presets phone at night, cheap
webcam, security camera at night (IR), cinema raw, wrong CFA phase and no IR-cut filter, each only
a set of the passport's rows. The camera SHALL film only the scene it has and its ISP SHALL read
only the sensor: the lens's focal length is fitted so that every ray of the sensor's border, in
every channel, lands inside the recorded frame, and the ISP's lens correction crops its output to
the region the sensor covers — no stage repeats an edge texel into a band.
Why: the owner's request I1 of kkt-26.11.01 and his rule of 2026-11-01 — an imitation of a
physical effect is not a simulation of it; and his review of the same day: "you added the noise but
not the denoiser … the PAIRED block of optics compensation simply does not exist … what is hidden
in real ISPs, the distortions and the ways to remove them, you had to put into the fx" (F-FX-010).
The temporal stages (3DNR with its trails, rolling shutter, mains flicker) need the slot's previous
output and are the change `temporal-barrier-3dnr`, not part of this requirement. The field rule:
the README footage (2026-11-03) showed "Phone at night" with a 30 px smear along the edges — the
dewarp read past the sensor, and a barrel lens past the frame (camera-isp-edges).

#### Scenario: A clean chain reproduces the input
- **WHEN** a smooth colour frame passes `camera_isp` on every layout and demosaic, with no temporal
  noise, no fixed pattern, no defects, optics flat, exposure below clipping, the calibrated WB and
  CCM, the sRGB curve, no denoise or sharpening and 4:4:4
- **THEN** away from the frame border a 2×2 Bayer gives the input within 1 LSB on average and 3 on
  every pixel, the other mosaics (a generic interpolation) within 2 on average and 12 on every
  pixel; flat patches are within 1 LSB on every layout
- **TEST** t1211 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: Shot noise variance grows with the signal
- **WHEN** flat grey frames of four levels are filmed with read noise 0 and no fixed pattern, tone,
  WB and CCM bypassed, and the raw DN of the G pixels is read
- **THEN** the DN variance divided by the mean signal in DN equals the conversion gain within 10 %
  at every level (variance ∝ signal), and with read noise σ the variance at a dark level is the
  shot variance plus σ²·g²
- **TEST** t1212 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: A wrong CFA phase swaps colours as predicted
- **WHEN** a red, a green and a blue patch are filmed by an RGGB sensor without noise, and the ISP
  assumes the phase shifted by one pixel in x and y (BGGR), then in x only (GRBG)
- **THEN** with the x-and-y shift red comes out blue and blue red while green stays green; with
  the x shift green comes out magenta (R and B high, G low) and red and blue come out green
- **TEST** t1213 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: An infrared leak tints as predicted
- **WHEN** a mid-grey frame is filmed with scene NIR, the IR-cut filter out and the visible WB
  calibration, on an RGGB sensor; then on an RGB-IR sensor with the ISP's IR subtraction on
- **THEN** the RGGB output's linear R, G and B are grey plus `qe_ir·T_c·IR/qe_c` each — R and B
  above G, the magenta cast — within 3 %; with the IR-cut filter in it is grey; the RGB-IR output
  with subtraction is neutral (its channels within 3 LSB of each other)
- **TEST** t1214 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The demosaic zipper on a known edge
- **WHEN** a vertical black/white edge is filmed by an RGGB sensor without noise and developed by
  the bilinear, Malvar–He–Cutler and edge-directed demosaics
- **THEN** the bilinear output alternates colour along the edge with a two-row period (the zipper)
  by more than 20 LSB between neighbouring rows, and the edge-directed output (green by gradients,
  red and blue by colour differences) alternates at most half as much
- **TEST** t1215 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The noise is deterministic, the fixed pattern is fixed
- **WHEN** a preset is rendered twice at the same timeline position, once at another, and once at
  K=2
- **THEN** the same position gives the same bytes; another position changes the
  temporal noise but not the hot pixels; the K=2 frame is the K=1 frame magnified by 2
- **TEST** t1216 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The GPU graph agrees with the stored frames
- **WHEN** every preset and the defaults run on the GPU executor, on a frame with and without alpha
- **THEN** each frame is within `FrameTol::THRESHOLD` of its stored frame and the alpha is the source's
- **TEST** t1217 (`src/libs/kt-gpu/tests/camera_isp.rs`), t1052

#### Scenario: Each layout is the camera's mosaic
- **WHEN** the layout tables are read
- **THEN** each has its period and colour fractions (Bayer ½ G, ¼ R, ¼ B; Quad Bayer the same in
  2×2 blocks; X-Trans 20/36 G, 8/36 R, 8/36 B; RGBW ½ W; RGB-IR ¼ IR, ½ G), and every preset sets
  only passport rows within their ranges
- **TEST** t1218 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The effect window is the pipeline
- **WHEN** the person adds the camera effect to a clip and opens its window
- **THEN** the window shows the blocks in the order of the chain, each stage with its bypass and
  its rows; every passport row has its place; switching a stage's bypass reaches the model and
  is one undo step of its own (kkt-26.11.29 F6)
- **PATH** select a clip → the effect picker "+ effect…" → type "camera" → click "Camera ISP" (the
  window shows the blocks Source, Lens, Sensor, ISP: raw, ISP: demosaic, ISP: lens correction,
  ISP: colour, ISP: YUV; each correcting stage says which defect it removes) → turn the wheel down
  over the window to the ISP: raw block → untick "White balance" (the preview turns green)
- **TEST** t1219 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Every defect has its correcting block
- **WHEN** a smooth pattern is filmed by a camera with an ideal lens, then with one defect at a time
  — distortion, lateral CA, vignetting, colour shading, Gr/Gb imbalance, a column fixed pattern, hot
  pixels — once with its ISP block calibrated and once with the block off
- **THEN** without the block the picture differs visibly from the ideal camera's; with the block the
  difference falls below half (for hot pixels: at most a quarter of the lit pixels remain); a
  geometric pair is compared with the ideal camera at the output's own paraxial magnification
  (crop/fit with the block, 1/fit without), since correcting distortion on a sensor no larger than
  the output costs field
- **TEST** t1220 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The view shows any stage
- **WHEN** a grey frame is shown at every value of `view`
- **THEN** the scene of an sRGB source is the input within 1 LSB; the raw is a mosaic in its filter
  colours (a red site red only, a green green only, a blue blue only); every raw-domain view
  differs from the output
- **TEST** t1221 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The frame is unprocessed into the scene
- **WHEN** a frame developed with a saturation of 1.4 and a warm white balance is unprocessed with
  exactly those settings, and once without unprocessing
- **THEN** the unprocessed scene is the plain frame's scene within 2.5 LSB on average; without
  unprocessing it keeps the source's look (at least three times further)
- **TEST** t1222 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: Raw NR follows the noise model; blooming spills
- **WHEN** a noisy two-level frame is developed with raw NR off and on; and one overexposed spot is
  filmed with blooming 0 and 1
- **THEN** raw NR at least halves the noise variance of the flat part and keeps the edge step within
  12 LSB; with blooming the raw of the spot's neighbour rises by more than 200 DN
- **TEST** t1223 (`src/plugins/fx-video-camera/tests/consequences.rs`)

#### Scenario: The frame's edges are picture, not smears
- **WHEN** a frame whose brightness is a sawtooth along each axis (rising from every edge inward)
  is filmed by every preset, the defaults and strong distortion and lateral CA with corrections
  off, weak, calibrated and doubled
- **THEN** the mean along the middle third of each edge changes by at least 1.5 LSB within every
  4 px of depth from 1 to 28 px — no band repeats the edge texel; with distortion and CA 0 the
  bytes are the old ones
- **TEST** t1430 (`src/libs/kt-gpu/tests/camera_isp.rs`)

### Requirement: A simulation of a device that records sound names its audio half
Every simulation video kind whose device records sound (`vhs_tape`, `datamosh`, `camera_isp`) SHALL
declare its audio pair, and its sound rows SHALL stand at the end of the passport, never read by the
picture: the picture keeps its bytes and a file without them keeps its text. A new simulation effect
of such a device is not done until its pair exists, or its note says why the device has no sound.
Why: kkt-26.11.03b D1 — "again the agents did not think that VHS Tape must have a paired audio filter,
Datamosh too"; the root AGENTS.md rule written with it.

#### Scenario: Every built-in simulation of a sound-recording device is paired
- **WHEN** the built-in set is assembled
- **THEN** `vhs_tape` names `vhs_tape_sound`, `datamosh` names `datamosh_sound`, `camera_isp` names `camera_isp_sound`, and no declared pair is missing (the assembler refuses otherwise)
- **TEST** t1484 (`src/libs/kt-plugin-api/tests/pairs.rs`), the assembler's check in `kt_plugins_builtin::builtin`

### Requirement: A geometry series that ends in an event grid computes one cell
When the event grid is the LAST geometry step of a fused series, and no point-wise tap that
takes its coordinate after the grid is absorbed into it, the series SHALL compute ONE tile.
The tile is computed with the same inverse map and the same supersampling rule (`ss_taps`,
cap 4×4). The pass then SHALL replicate the tile into every cell and compute fully only the pixels
whose sub-samples cross the grid's outer edge. The field outside the grid stays as before.
The replicated frame SHALL stay within the existing tolerance class of the stored frames, which
the full pass gave. Any series that
does not meet the condition (a geo step after the grid, a tap whose stage follows the grid, a
perspective program) SHALL keep the full pass. There is no switch and no quality mode.
The sample cost of a series SHALL be a pure function of the program: the number of
sub-samples the executor will take for one frame. Tests and the cost counters read it.
Why: ktprompts v26.10.18 item 8: "an event grid … drops fps; it is basically a simple pixel
shader — so do we have extra computations?" There was no per-cell work, but there was
per-cell REPETITION. Every output pixel of a 12×30 grid at 960×540 averaged 16 sub-samples,
so 8.3 M sub-samples were taken per frame for 360 copies of one tile of 80×18 pixels. The owner's rule
"no switches" (R.44) holds because the bytes do not change.

#### Scenario: The GPU replicates the same tile
- **WHEN** the grids 2×2, 3×3, 12×10 and 12×30 are executed
- **THEN** the frames are within the tolerance class of t296 of their stored frames, and the GPU runs one tile pass plus one replicate pass for the series instead of one full pass
- **TEST** t944 (`src/libs/kt-gpu/tests/parity.rs`, `src/libs/kt-fx/src/geom.rs`, `src/libs/kt-gpu/src/shaders/geom_fused.wgsl`)

### Requirement: The rules of the kernels hold on the GPU path
A barrier SHALL keep its look at K (the view moves by a mean of at most 2.5). The second-wave barriers
SHALL keep their meaning (a flat pixelate cell, a shadow in a keyed zone, a two-level halftone). A
thumbnail SHALL be the fit plus the chain plus the fit to the cell, and its grain SHALL follow the tick.
A grid's cost SHALL be what its program states, and a tile SHALL be refused where it would not be exact.
Mask modes SHALL combine by their table, with invert and opacity.
Why: the owner allowed changing references, not leaving rules unchecked.

#### Scenario: A barrier at K keeps its look
- **WHEN** a barrier runs on a frame 2× and 4× the logical size, the plan confirming K
- **THEN** the picture lies within the thresholds of the 1× one
- **TEST** t303 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: The second-wave barriers mean what they say
- **WHEN** sharpen, pixelate, chromatic aberration, radial blur, drop shadow and halftone run
- **THEN** each shows its own consequence
- **TEST** t332 (`src/libs/kt-fx/tests/geo_fuse.rs`)

#### Scenario: A thumbnail is fit plus chain
- **WHEN** a thumbnail job renders
- **THEN** its cell equals fit + chain + fit, on every run
- **TEST** t544e (`src/apps/kt-app/src/fx_thumbs.rs`)

#### Scenario: A thumbnail's grain follows the tick
- **WHEN** a noise thumbnail renders twice at one tick and once at another
- **THEN** the first two are equal and the third differs
- **TEST** t544f (`src/apps/kt-app/src/fx_thumbs.rs`)

#### Scenario: A grid's cost is counted
- **WHEN** grids of 1×1, 2×2, 12×10 and 12×30 run
- **THEN** the program states the sub-samples and the executor reports the same
- **TEST** t942 (`src/libs/kt-fx/tests/grid_cost.rs`)

#### Scenario: A tile is refused where it would not be exact
- **WHEN** a geometry step or a point-wise op follows the grid, or a cell takes exactly 3 taps
- **THEN** the program is not marked; a marked one costs less than the full pass
- **TEST** t943 (`src/libs/kt-fx/tests/grid_cost.rs`)

#### Scenario: Mask modes
- **WHEN** two masks combine in each mode, with invert and opacity
- **THEN** the coverage follows the table
- **TEST** t1268 (`src/libs/kt-fx/tests/masks.rs`)

### Requirement: No frame is on the device when the process exits
The thumbnail service SHALL wait for its worker when dropped, and closing the program SHALL wait for
the offline engine and start no frame on it.
Why: a frame on llvmpipe at exit kills the process under LLVM's destructors: a crash on close.

#### Scenario: The service goes with its worker
- **WHEN** a request is queued and the service is dropped
- **THEN** the worker has ended when the drop returns
- **TEST** t1644 (`src/apps/kt-app/src/fx_thumbs.rs`)

### Requirement: A fused pass of one program shape runs as written out
A fused geometry pass with no Fold and no absorbed taps SHALL run a shader written for its program
shape, and give the interpreter's bytes.
Why: the interpreter's run-time loop and varying table cost a software rasterizer up to half the pass,
and a camera puts the pass on nearly every frame.

#### Scenario: A shape against the interpreter
- **WHEN** affine, supersampled, clamped, perspective and warp programs run both ways, with and
  without alpha
- **THEN** the frames are byte for byte equal
- **TEST** t1766 (`src/libs/kt-gpu/tests/parity.rs`)

### Requirement: The tape's convolving passes hold no loop
The VHS passes that convolve SHALL be written out tap by tap, once per standard, and keep their words in
one channel.
Why: a loop whose bound the compiler cannot see, or past its unroll limit, cost a software rasterizer
twice the pass.

#### Scenario: The passes
- **WHEN** the plugin's shaders are assembled
- **THEN** no convolving pass has a loop or a tap line left, and each standard has its own
- **TEST** t1764 (`src/plugins/fx-video-tape/src/lib.rs`)

### Requirement: A pass computes per pixel only what varies per pixel
A video effect's pass SHALL take once, at its entry, what is the same for every pixel of the pass (the
input textures' sizes, scales, periods), and once per window row or column what varies only by row or
column (an optical-black row term, a mosaic phase, a wrapped coordinate), and SHALL read a neighbourhood
it filters several times only once. A compute kernel SHALL spread its work over invocations (a workgroup
per block, an invocation per output) rather than loop over a block in one invocation with large private
arrays. Such a rewrite keeps the same operations on the same values in the same order: the effect's
tolerances against its stored frames and its pinned bytes hold.
Why: gpu-pass-cost, measured with the GPU record: Camera ISP's raw-front evaluated two hashed row/column
terms for each of up to 29 window reads (37 ms a 1080p frame on llvmpipe, 15 after); Datamosh's residual
ran a thread per 8×8 block with three 64-float arrays, which a card spills to scratch.

#### Scenario: The Camera ISP keeps its picture
- **WHEN** the ISP's GPU graph runs after the rewrite of its helpers, raw-front, raw NR and YUV
- **THEN** it agrees with its stored frame within its tolerance and its consequences hold
- **TEST** t1217 (`src/libs/kt-gpu/tests/camera_isp.rs`)

#### Scenario: Datamosh keeps its bytes
- **WHEN** the residual runs a workgroup per block and the planes go up four samples to a word
- **THEN** the pinned digest of sixteen moshed frames is unchanged
- **TEST** t1239 (`src/plugins/fx-video-codec/tests/codec.rs`)

### Requirement: The datamosh's schedule is compiled once per build and its jobs move packed planes
The datamosh SHALL compile its stream's schedule once per layout — the rows with their curves per
position, the decoder's node and dependency, the intra-refresh grid and the content keys of the clean
encoder and of the broken decoder — and every later question of the host (what is still needed, what
is held, the frame's key, the frame itself) SHALL read it, with exactly the values a walk of the
dependency chain per question gave. The host SHALL keep one compiled schedule per stage, build and
stream size, made fresh with every build. The codec's compute jobs SHALL upload and read back 8-bit
planes four samples to a word and the residual two 16-bit samples to a word; the conversion of the
source frame into Y'CbCr 4:2:0 SHALL be a step of the encoder's job on the compute device, to the bytes
of the CPU reference, and an advance of the history (the prefetch, the export's pre-roll) SHALL
produce no picture. A dependency chain longer than 8192 frames keeps the intra-refresh
grid counted from its anchor (the walk cut such a chain at an anchor that moved with every frame).

Why: found-defects 135, 144 and the engine audit's row 8 (mechanisms M2, M7): every question built a
schedule and two maps and walked up to 600 nodes reading the curves at each; the prefetch asked it for
every frame of its 2 s window; a 1080-line encoder job read 25 MB back, a word per 8-bit sample.

#### Scenario: The compiled schedule is the walk
- **WHEN** a cut mosh, a stream with mosh/reset/bloom/freeze gates, per-frame rotation, loss and quantiser and a second input of two events, and a held mosh over 1400 frames past the refresh grid are asked the key, the needs with an empty memo and with a memo holding every 7th picture, and the held position, at every position
- **THEN** the answers equal the values pinned from the per-call walk
- **TEST** t2270 (`src/plugins/fx-video-codec/tests/schedule.rs`)

#### Scenario: A layout with the host's cell compiles each position once
- **WHEN** the same questions are asked in a scrambled order (a seek ahead, back, the rest) of a layout with a cell and of one without
- **THEN** the answers are equal, and with the cell each position's rows are read at most once
- **TEST** t2271 (`src/plugins/fx-video-codec/tests/schedule.rs`)

#### Scenario: The jobs move packed planes and the conversion is the reference
- **WHEN** frames of 100×60, 64×48 and 37×21 are encoded from RGBA on the device and from the CPU-converted planes, and a 1280×720 encoder job and decoder job are counted
- **THEN** packets and reconstructions are byte-equal; the encoder reads back the vectors, 2 bytes a residual sample and 1 a reconstruction sample, and uploads the RGBA and the 8-bit reference; the decoder reads back 1 byte a sample
- **TEST** t2273, t2274 (`src/plugins/fx-video-codec/tests/packed.rs`), t1239 (`src/plugins/fx-video-codec/tests/codec.rs`)

#### Scenario: An advance produces no picture
- **WHEN** the prefetch advances a mosh's history to a frame, then the frame is rendered
- **THEN** the frame then needs nothing, and its render runs no job and gives the bytes of a cold render
- **TEST** t2278 (`src/plugins/fx-video-codec/tests/packed.rs`)

### Requirement: Camera ISP computes a sensor pixel once at any K
At K > 1 (the frame K× the sensor's grid) Camera ISP SHALL render every pass that works on the sensor's
grid at the sensor's size, and only the graph's last pass (or a pass on the frame's own grid: the
unprocessing, the scene view) at the frame's size, reading the sensor-sized input at the pixel's sensor
position. The output SHALL be the same bytes as the form that rendered every pass at the frame's size, on
the same device, for every preset, layout and demosaic, on opaque and alpha frames, at K 1 to 4; at K = 1
the graph does not change.
Why: found-defects row 136 (gpu-pass-cost): behind a K× barrier every sensor pixel was computed K² times
(16× at K = 4) in up to ten passes.

#### Scenario: The sensor-grid form is the frame-grid form's bytes
- **WHEN** the defaults, every preset and every layout × demosaic run on opaque and alpha frames behind a zoom that gives K = 2, 3 and 4, in the sensor-grid form and in the frame-grid form, on one device
- **THEN** the two frames are equal byte for byte, and the sensor-grid graph renders its sensor passes at ⌈frame/K⌉
- **TEST** t2310 (`src/libs/kt-gpu/tests/camera_isp.rs`)

#### Scenario: The sensor-grid form costs less on the device
- **WHEN** the defaults run at K = 2 at 960×540 logical (1920×1080 frame) on a software device, both forms interleaved, minima of the pass timer
- **THEN** the camera's passes together take at most 60 % of the frame-grid form's device time (measured 0.33–0.34 in the test profile, 388.8 → 120.7 ms at release through `kt-cli pass-cost`)
- **TEST** t2311 (`src/libs/kt-gpu/tests/camera_isp.rs`)

### Requirement: The datamosh walks its history on the device in batches
A datamosh history walk SHALL encode its positions in batches of several positions per submission to
the compute device: the source conversion, the clean encoder (search, residual, reconstruction), the
vector edits (swap, scale and rotation through a table computed on the CPU for every vector the search
can give, exact; macroblock loss by the same integer hash), the residual dropped for a lost block and
the broken decoder SHALL be device steps whose inputs stay on the device between positions. No
position SHALL wait for the device on its own: a walk waits once per batch. Only these pictures SHALL
come back to the CPU: the frame asked for; every position at or after the host's view (the loop region
when the playhead is in it, else the playhead; an export or a host without a view keeps every
position); every checkpoint position; the clean encoder's state where a later walk continues from it;
the clean picture of a frame with a region of interest. The pictures and keys SHALL be the bytes of the
per-position walk (invariant 11), for every row, gate and curve; a stopped or starved walk keeps every
position it computed before the stop.
Why: found-defects 391 — the walk ran position by position as two jobs, each a submit, a blocking wait
and a readback: 46 ms of round trip for 0.2 ms of device work, 7.5 positions/s while playing, the
device busy 12 % of a 720-line walk (his trace, kkt-26.11.10 J2/J3).

#### Scenario: The batched walk is the per-position walk
- **WHEN** a cut mosh, a stream with mosh/reset/bloom/freeze gates, per-frame scale, rotation, swap, loss and quantiser, a second input of two events and a held mosh past the refresh grid are rendered at every position by the batched walk and by the per-position reference walk, cold and from a memo holding every 7th picture
- **THEN** every picture and key is byte-equal
- **TEST** t2350 (`src/plugins/fx-video-codec/tests/walk.rs`)

#### Scenario: The vector edit on the device is the CPU's
- **WHEN** every vector of the search range (±64) goes through swap, scales of −16…16 and rotations of −180…180°, and loss of 0, 0.05, 0.5 and 1 with several seeds, on the device and on the CPU
- **THEN** the edited vectors, the lost blocks and the dropped residual are equal
- **TEST** t2352 (`src/plugins/fx-video-codec/tests/walk.rs`)

#### Scenario: A walk waits once per batch and reads back what is kept
- **WHEN** a 64-position cut mosh is walked cold with a view at position 48
- **THEN** the walk submits at most ⌈64 / batch⌉ + 1 jobs, reads back the pictures of positions 48–63 and of the checkpoints only, and its frame 63 is the reference's
- **TEST** t2351 (`src/plugins/fx-video-codec/tests/walk.rs`)

### Requirement: The datamosh keeps sparse checkpoints of its walk
A walk SHALL keep the broken decoder's reference and the clean encoder's state at every N-th position
(N fixed by the effect, counted from position 0) in the memo's pinned tier, outside the LRU. A later walk
of the same chain SHALL start at the latest checkpoint (or held picture) before its frame, so after an
eviction or a jump within an already walked chain it computes at most N positions before the first it
needs. When the pinned tier is over its bound, it SHALL drop checkpoints evenly (odd multiples of N
first, then of 2N), never the newest. The first visit of a chain still computes every position since its
anchor: the chain's length is the person's look decision (`gop`, `mosh`, `reset`).
Why: found-defects 394, 395 — the walk from the anchor was evicted and recomputed (1413 positions
computed, 618 distinct per lap in his trace); after a jump the coverage strip crept from the anchor.

#### Scenario: A re-walk is bounded by the checkpoint stride
- **WHEN** a 300-position mosh chain is walked, the memo's LRU entries are dropped (the pinned tier kept), and a frame at position 297 is asked
- **THEN** it needs at most N positions' source frames and computes at most N positions; the picture equals the cold walk's
- **TEST** t2353 (`src/plugins/fx-video-codec/tests/walk.rs`)

#### Scenario: The pinned tier thins evenly
- **WHEN** the pinned tier holding checkpoints at every N of 0…32N is bounded to half of what it holds
- **THEN** the checkpoints at even multiples of N remain and the newest stays
- **TEST** t2354 (`src/libs/kt-plugin-api/src/stream.rs`)

### Requirement: A stream stage reads the output of the slots in front of it
The slots of a chain in front of a `Stream` slot that change the picture SHALL run on every frame of
the main stream (the event's own source and its history in the event before) before the stage's
kernel reads it, with their curves at the position's material time, their masks and the camera the
layer would resolve for them, at the stream's size; the chain after the stage SHALL NOT run them
again. The leading Geometry node stays after the stage (it places the event's picture on the
canvas). The second input (the event on the track above/below) SHALL be read through that event's
slots in front of its own stream slot (its whole chain without one), with their curves, masks and
camera, never as decoded. The stream's addresses SHALL name what feeds it: an edit of a slot in
front, of its mask, of a camera it reads, or of the second input's chain SHALL invalidate the
history, an edit of a slot after the stage SHALL NOT. With no device for the inputs' slots, the
frame SHALL be missing, never the decoded picture in its place.
Why: found-defects 484 — the order the person built (camera_isp → datamosh → vhs_tape) was not the
order run (`stream-input-order`); found-defects 541 and 540 — a masked slot in front acted on the
whole frame, a Pan3d there was skipped, another track was read without its effects (the owner,
2026-11-14: "IT IS NOT ALLOWED ANYWHERE for effects to be applied past the chain", `chain-everywhere`).

#### Scenario: A slot in front feeds the stream
- **WHEN** shot B's chain is posterize → datamosh, composed at a frame inside the mosh
- **THEN** the frame equals the mosh of sources posterized before decoding (both shots, the history in the event before included), the slot ran on the stream's frames, and the frame differs from the chain datamosh → posterize
- **TEST** t2470 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: An edit in front invalidates the history, one after does not
- **WHEN** a frame inside the mosh was composed with the chain posterize(3) → datamosh → posterize(5) on a shared memo, and the order is asked again by renderers of posterize(3) → datamosh → posterize(4) and of posterize(4) → datamosh → posterize(5)
- **THEN** the first asks no frame of shot B, the second the whole history (7 or more)
- **TEST** t2471 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: An export runs the slot in front
- **WHEN** a range with posterize → datamosh is exported in one go and in two pieces, each with a fresh renderer, memo and cache
- **THEN** the pieces equal the whole, and the whole differs from the export of datamosh → posterize
- **TEST** t2472 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: A masked slot in front keeps its mask
- **WHEN** posterize in front of datamosh carries a left-half mask; the mask is then moved, on a shared memo
- **THEN** the frame is neither the unmasked slot's nor the no-slot's, and the moved mask makes the order ask the whole history again
- **TEST** t2550 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: A Pan3d in front has its camera
- **WHEN** Pan3d stands in front of datamosh under a camera turned +35° and −35°
- **THEN** the frame differs from the chain without it, and the two cameras give two frames
- **TEST** t2551 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: The second input runs its chain
- **WHEN** datamosh takes its vectors from the track below, where the event carries a mirror
- **THEN** the mirror runs on the second input's frames, and the frame equals the mosh of a source mirrored before decoding
- **TEST** t2552 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: An edit of the second input's chain invalidates the history
- **WHEN** a frame was composed with posterize(3) on the event below, and the order is asked by a renderer with posterize(4) there, on a shared memo
- **THEN** the second asks frames of the event below the first already held
- **TEST** t2553 (`src/libs/kt-engine/tests/stream_stage.rs`)

### Requirement: The front of a stream stage reaches its codec on the compute device
The slots in front of a stream stage SHALL run on the compute host's device when the compute host is
kt-gpu's, and their complete output SHALL reach the stage's codec as a buffer on that device, with no
readback and no upload; the bytes the codec reads SHALL be the ones the read-back front gives. An
incomplete front frame SHALL be missing, never kept. A buffer of another device SHALL be refused by
the job (an error, never a panic). Without a compute host of kt-gpu the front SHALL run on the offline
device as bytes. `KT_FRONT_HELD=off` runs the bytes form (an A/B).
Why: found-defects 543 — each history position's front was read back from the offline device and
uploaded to the compute device, ≈ 16 ms of the advancing thread at 1080 lines (`stream-front-on-device`).

#### Scenario: The codec reads the front where it lies
- **WHEN** shot B's chain is posterize → datamosh, composed at a frame inside the mosh with fresh memos, once held and once with the front read back
- **THEN** the codec's jobs copied held frames on the device, and the two frames are equal
- **TEST** t2620 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: A held frame is the read-back frame
- **WHEN** an engine on the compute device runs a posterize plan at 64×24 and at 100×30 (rows not a multiple of the copy alignment) by `execute_once` and by `execute_held`, and a compute job copies the held buffer
- **THEN** the held frame is tightly packed and its bytes equal `execute_once`'s
- **TEST** t2621 (`src/libs/kt-gpu/tests/held.rs`)

#### Scenario: Another device's buffer is refused
- **WHEN** an engine on another device holds a frame and a compute job names it
- **THEN** the job returns an error naming another device
- **TEST** t2622 (`src/libs/kt-gpu/tests/held.rs`)

### Requirement: A pass does not repeat per fragment what is one value for the frame, where the device keeps the bytes
A pass SHALL take once per fragment a value it asked per tap (the composite's side sizes), and SHALL
compute on the device, once per frame, a per-pixel function of a byte that a pixel asks many times
(Camera ISP's source transfer under defocus: a 256-texel table made by the same `decode`), where the
frame stays the former bytes on the same device. Per-pixel math of per-frame constants that would move
bytes if moved to the CPU stays where a measurement shows no cost (the transitions' `sin(π·k)`, spin's
rotation, Camera ISP's per-frame scalars).
Why: found-defects rows 361, 362, 363 (per-sample-costs).

#### Scenario: The curve table is the per-tap form's bytes
- **WHEN** Camera ISP runs with defocus for every source curve, two radii, opaque and alpha, at K 1 and 2, with the table and under `cpu::with_general` (the per-tap form)
- **THEN** the frames are equal byte for byte, and the graph holds the table pass only with defocus
- **TEST** t2683 (`src/libs/kt-gpu/tests/camera_isp.rs`)

### Requirement: A stream stage's walk keeps its state on the compute device
A history walk of a stream stage SHALL keep the decoder's picture and the clean encoder's state on the
compute device between its batches and leave them in the stream memo's live tier at its end; a later
walk SHALL continue from them with no upload. What comes back to the processor SHALL be only the frame
the host shows, the checkpoints and a region's clean picture, as 8-bit planes. A refresh I-frame the walk
encodes SHALL be kept beside it, and a region of interest at a held position SHALL be encoded in the
walk's own batch. The pictures SHALL be the per-position walk's.
Why: found-defects 401, 621, 402, 405, 135 — each batch read its state back and the next uploaded it,
and at 1080 lines the memo full of pictures evicted the encoder's state so every frame encoded its GOP
again (795 encodes for 196 positions, 104.6 MB uploaded a frame).

#### Scenario: A walk goes on from the device
- **WHEN** a cut mosh is played frame by frame from a memo that holds two pictures
- **THEN** the walk uploads nothing but its source frames, encodes each position once, reads back no more than the shown frame and the checkpoints as 8-bit planes, keeps buffers on the device, and every picture is the per-position walk's
- **TEST** t2700, t2706 (`src/plugins/fx-video-codec/tests/walk.rs`)

#### Scenario: A refresh is kept beside the walk
- **WHEN** a walk past an intra refresh is followed by a loss of the LRU and a re-walk to the refresh
- **THEN** the re-walk encodes nothing and gives the same picture
- **TEST** t2703 (`src/plugins/fx-video-codec/tests/walk.rs`)

#### Scenario: A region at a held position is one job
- **WHEN** a frame at a dropped I-frame is rendered with a region of interest after its predecessor
- **THEN** it takes one compute job and is the per-position walk's picture
- **TEST** t2704 (`src/plugins/fx-video-codec/tests/walk.rs`)

### Requirement: The shown stream frame costs one pass on the processor
The conversion of a stream stage's picture back to RGBA SHALL run row by row with the bytes of the
per-pixel conversion, and at the decode size the stage's RGBA SHALL be the layer itself: `fit_into` at a
frame's own size is a copy to the byte.
Why: found-defects 620 — 6–15 ms a 1080-line stage on the composite's thread for a conversion and a
same-size bilinear.

#### Scenario: The conversion back is the reference
- **WHEN** random planes are converted at full size and at several crops
- **THEN** the row-by-row and the per-pixel conversions give the same bytes
- **TEST** t2701 (`src/plugins/fx-video-codec/tests/walk.rs`)

#### Scenario: fit_into at its own size is the bilinear
- **WHEN** random frames from 1×1 to 1920×1080 are fitted to their own size
- **THEN** the result is the general bilinear's and the frame itself
- **TEST** t2702 (`src/libs/kt-fx/tests/fx_thumb.rs`)

### Requirement: A sharp datamosh carries the codec's decisions at the layer's size
The kind `datamosh` SHALL have a structural flag row `sharp`: ON for a Datamosh added from now on
(`Decl::fresh`, every way a new instance is made), OFF where a saved slot lacks the row — its passport
default — so a project saved before keeps its look. With it on, the codec SHALL
still encode at `lines` and decide there the stream's schedule and breakages, its block grid, its motion
vectors and which blocks are coded; a carrier decoder SHALL execute the same dependency chain at the
stream's input size instead of the broken decoder at `lines`: an intra or refresh node is the source frame;
a hold node the reference; an inter node predicts every carrier pixel from the reference by the applied
vector of the codec block covering it, scaled by the ratio of the visible sizes, and, where that block's
residual is not empty in the plane, adds `gain ×` the source's own difference (the frame minus the previous
frame moved by the packet's own vector, scaled likewise). The carrier SHALL be computed by the batched walk
on the device with the bytes of the per-position reference. The paired sound SHALL not read the row.

Why: kkt-26.11.18b U1 — "at 144p you get nice fractures but they are soapy … not to switch pixelation on but
so that the computation itself is that cunning, that it turns into the project's resolution if I want". The look is
the codec's decisions; the softness is only its picture's size (F-FX-015, design D1). On for new instances: kkt-26.11.18b U7
("Sharp by default for new Datamosh? — On for new instances").

#### Scenario: An intact sharp stream is the source
- **WHEN** a moving picture goes through the codec at 144 lines with `sharp` on and no breakage, the input at 4× the codec's size
- **THEN** every frame of the stream equals the source frame at the input size (converted to the codec's planes and back)
- **TEST** t2971 (`src/plugins/fx-video-codec/tests/sharp.rs`)

#### Scenario: The sharp break is the soft break in detail
- **WHEN** a cut mosh (shot A still, shot B moving) is rendered at 144 lines soft and sharp with the input at 4× the codec's size
- **THEN** the sharp frames after the cut keep A's texture moved by B's motion — the sharp frame shrunk to the codec's size is closer to the soft frame than to B's source — and the sharp frame carries more fine detail than the soft frame enlarged
- **TEST** t2972 (`src/plugins/fx-video-codec/tests/sharp.rs`)

#### Scenario: The batched walk carries the reference's bytes
- **WHEN** frames inside a cut mosh with bloom, a vector edit and macroblock loss are rendered with `sharp` on by the batched walk and by the per-position reference, and soft with the input above the codec's size
- **THEN** the bytes and keys are identical
- **TEST** t2970 (`src/plugins/fx-video-codec/tests/sharp.rs`)

#### Scenario: The stream's sound does not read the carrier
- **WHEN** the stream's sound is rendered over a mosh with `sharp` off and on
- **THEN** the samples are identical
- **TEST** t2975 (`src/plugins/fx-video-codec/tests/sound.rs`)

#### Scenario: A person sharpens a 144-line mosh in the editor
- **PATH** add two clips back to back → select the second → FX → Datamosh "Cut mosh" → set the encoded height to 144 → the preview shows the break with the clips' detail (a new Datamosh is sharp) → untick "Sharp" → the same break, soft → tick it again → the window open, the program at rest
- **WHEN** the live scenario runs on our fixtures
- **THEN** the new Datamosh's file names `sharp`; the soft frame differs from the sharp one and has less fine detail, and its file leaves the row out; with the window open the program runs nothing at rest once its poster and status clocks ran out; the screenshots of each step are saved
- **TEST** live `datamosh_sharp.py` (`src/scripts/live/datamosh_sharp.py`, via `src/scripts/live-check.sh`) — t2976

#### Scenario: A new Datamosh is sharp, a saved one keeps its look
- **WHEN** a slot `{"kind":"datamosh","lines":"144","before":12,"mosh":1.0}` saved before is read, and a new Datamosh (and its sound half) is made
- **THEN** the saved slot reads `sharp` off and writes back the same text; the new one is sharp and its file names `"sharp":true`
- **TEST** t2977 (`src/libs/kt-model/tests/plugin_format.rs`)

### Requirement: A stream's input follows the layer's size
The host SHALL order a stream stage's frames, and run the slots in front of it, at the stream's INPUT size:
the layer's base size when the kernel carries its picture (`StreamKernel::carried`); otherwise the codec's
size (`lines` high, the layer's aspect, `stream::coded_size`), but the layer's base size when `lines` is
above the layer's height AND slots run in front of the stage (with nothing in front the decoder gives the
codec's size and nothing is resampled). The kernel SHALL resample an input of another size to its codec's size, by the
same integer rule on the device and on the processor, and with the input at the codec's size SHALL read it
as before. In the preview the layer's size is the preview quality's, in an export the project's.

Why: kkt-26.11.18b U2 — "here one would of course somehow take the project's preview settings into account so there is less
work"; row 734: Camera ISP in front of a 720-line Datamosh cost 59 ms a history position on his iGPU
against ~14 ms at the 360p preview (design D2). Only a front gains: with nothing in front the resample
cost a software device's walk a quarter more and t2044 missed its frames under load (found-defects 762).

#### Scenario: The input size follows the layer
- **WHEN** a Datamosh event's stream size is asked at a 640×360 preview and at 1920×1080 with `lines` 144, 720 and 1080, soft and sharp
- **THEN** soft with slots in front: 256×144 at both; 640×360 and 1280×720 for 720 lines; 640×360 and 1920×1080 for 1080 lines; soft with nothing in front: the codec's size (1280×720 for 720 lines in the preview); sharp: 640×360 and 1920×1080 at every `lines`
- **TEST** t2974 (`src/libs/kt-engine/src/video_stream.rs`)

#### Scenario: The resample is an identity at the codec's size
- **WHEN** a frame is resampled to its own size, shrunk 4× and grown 2×
- **THEN** the identity returns the bytes, a flat colour stays the colour, and a shrink of a one-pixel checker gives its mean grey
- **TEST** t2973 (`src/plugins/fx-video-codec/tests/sharp.rs`)

### Requirement: An effect's centre is dragged on the preview
When the selected slot of an open effects window has a centre pair (`center_x`/`center_y`), the paused
preview SHALL show a crosshair at that centre in the frame the slot works on (the source placed by the
Geometry node before it, the canvas after it). Dragging it SHALL write the pair in one history step —
the base, or the key at the playhead when the pair has a curve. There SHALL be no crosshair during
playback or for an effect without a centre. The parameters grid SHALL keep every `_x`/`_y` pair on
one row. The hover text SHALL exist in all five catalogs.
Why: `v26.10` line 52 (T10): "Radial Blur has centre X Y parameters, and these parameters sit on
different rows. On top of that I cannot, as in Vegas itself, set the centre on the preview itself".

#### Scenario: The centre is dragged
- **WHEN** a Radial Blur slot is selected and its crosshair is dragged a quarter of the picture right and up
- **THEN** the crosshair started at the picture's middle; the centre is (0.5, −0.5) as one history step; the crosshair stands where it was dropped
- **PATH** double click a clip → + effect… → Radial Blur → a crosshair at the middle of the preview → drag it up and right → the rays spread from there, Center X/Y read 0.5 and −0.5
- **TEST** t3123 (`src/apps/kt-app/src/input_work_tests.rs`), live scenario `src/scripts/live/fx_center.py` (`./scripts/live-check.sh`)

#### Scenario: A curve gets its key
- **WHEN** the centre's X has a curve and the crosshair is dragged
- **THEN** a key at the playhead's material moment holds the new X; the base is unchanged
- **PATH** a centre with a curve → drag the crosshair → a key appears on the graph at the cursor
- **TEST** t3124 (`src/apps/kt-app/src/input_work_tests.rs`)

#### Scenario: Only where a centre is
- **WHEN** a Blur slot is selected; then Radial Blur during playback; the catalogs are read
- **THEN** no crosshair for the blur, none during playback; the hover text exists in all five catalogs
- **PATH** select Blur → no crosshair → select Radial Blur, press Play → the crosshair hides until the pause
- **TEST** t3125 (`src/apps/kt-app/src/input_work_tests.rs`)

#### Scenario: X and Y on one row
- **WHEN** Radial Blur's parameters are drawn
- **THEN** Center X and Center Y stand on one row, Amount on the row before
- **PATH** select Radial Blur → Parameters: Amount; Center X and Center Y side by side
- **TEST** t3126 (`src/apps/kt-app/src/input_work_tests.rs`)

### Requirement: A wand mask outlines a region of the source picture per frame
A wand mask SHALL compute closed contours on every frame from the event's decoded source picture at that frame, its seeds
at that frame and its numbers: the region contiguous to the add seeds within the tolerance (or every pixel within it),
minus the subtract seeds' regions, with holes joined when asked, cut where the colour crosses the tolerance between
pixels. The contours SHALL be drawn by the one mask rasterizer with the mask's feather, falloff, expansion, opacity, invert
and mode. The same inputs SHALL give the same bytes on one machine and SHALL agree within the mask class of `FrameTol` across machines. The colour of a seed SHALL be read from the frame.
Why: invariants 7 and 11 — one rasterizer; F-MSK-008; the owner, kkt-26.11.20 A20 — "the most convenient and exact".

#### Scenario: Contiguous against every matching pixel
- **WHEN** a synthetic frame has two blue discs, one with a hole, and a blue-green gradient; a seed is put in the left disc, then "every matching pixel" is turned on, a subtract seed put in the right disc, "fill holes" turned on
- **THEN** in turn: the left disc alone; both discs; the left one; the hole joins; the contour's radius is within a quarter of an analysis pixel of the disc's
- **TEST** t3535 (`src/libs/kt-fx/tests/wand.rs`)

#### Scenario: A keyed seed follows the object
- **WHEN** a red ball moves across a grey wall whose light dims, a seed has a key at the ball's centre at frames 0, 30 and 60, and the three frames are composed; a track carries a still seed where the ball passes, composed at frames 25, 30 and 35
- **THEN** the coverage covers the ball at each frame within one analysis pixel of its disc, and the wall is uncovered, on the event and on the track
- **TEST** t3536 (`src/libs/kt-engine/tests/wand_mask.rs`)

#### Scenario: Exact bytes and the memo
- **WHEN** the contours of one frame are computed twice, here and through the Windows test build; a paused frame with a wand is composed, and the mouse moves over the preview
- **THEN** the bits are equal and equal the stored ones; the second composite's contours are a memo hit, and nothing is computed while only the mouse moves
- **TEST** t3537 (`src/libs/kt-fx/tests/wand.rs`)

#### Scenario: A list of shapes and a wand, at two decode steps
- **WHEN** a wand on the wall is intersected by a feathered, expanded ellipse over the ball, composed at one size and at twice it (each size decodes and analyses its own frame); and on a uniform picture a wand is intersected by an ellipse alone
- **THEN** the two sizes agree within two code values away from the contours, the ball is cut and the wall inside the ellipse kept; where the wand covers, the list is the ellipse's own coverage; the old shapes' bytes are those of t1269
- **TEST** t3542 (`src/libs/kt-engine/tests/wand_mask.rs`), t3541 (`src/libs/kt-fx/tests/wand.rs`)

### Requirement: A wand reads the picture of whatever owns it
A wand SHALL work on every owner of a mask list: on an event it SHALL read the event's decoded source frame (on an event
with a stream stage that frame, ordered as part of the moment, the moment incomplete until it is there); on a track or a
composition instance, whose picture exists only on the device, the executor SHALL read that sub-composite back reduced to
the analysis size, and only when the contours of its key are not already known: a held or looped range SHALL read nothing
back after its first lap, and nothing SHALL be read at rest. The key of a moment SHALL name the source's frame, not the
process's serials.
Why: the owner's choice, kkt-26.11.20 A20 (Q35) — the source picture; his rule of 29.11 — no behaviour refused by the
kind of its owner; the orchestrator's condition on the readback (2026-12-01); invariant 4.

#### Scenario: Datamosh under a wand
- **WHEN** a Datamosh event has a wand on its picture and is composed with every frame of its order but its own source frame, then with it, and warm
- **THEN** the source frame is in the moment's order; without it the moment is incomplete; with it the moment is complete and equals the warm one, the wand cutting part of the frame
- **TEST** t3543 (`src/libs/kt-engine/tests/stream_stage.rs`)

#### Scenario: A track's wand reads back only a changed picture
- **WHEN** a track carries a wand and four frames are composed twice in a row, then one frame three times; then an event carries a wand
- **THEN** the sub-composite is read back four times in all; the held frame reads nothing; the event's wand reads no sub-composite
- **TEST** t3544 (`src/libs/kt-engine/tests/wand_mask.rs`)

### Requirement: The greenscreen keys by colour difference with a screen balance
Every greenscreen SHALL key by the excess of the key colour's leading channel over the balance-weighted mix of the
other two, relative to the key colour's own excess; `tolerance` and `softness` SHALL be measured in code values along
that excess, so that a pixel differing from the key colour in the leading channel alone keys as `tolerance` and
`softness` say. A key colour with no excess SHALL key by closeness in luma and chroma under the same numbers. The
formula SHALL be one text in the fused geometry pass and at a barrier position; the RGB distance SHALL NOT exist.
Balance SHALL be 0.95 for a blue screen and 0.5 for a green one unless a person sets it.
Why: F-MSK-004; the owner, kkt-26.11.20 A22 — "All keys onto the new model".

#### Scenario: Green and blue screens key equally
- **WHEN** a synthetic subject (skin, white shirt, light hair strands) over a green and over a blue screen with noise is keyed with the automatic balance
- **THEN** both mattes are within 2 % of the known alpha over the subject and the screen, and neither is dirtier than the other by more than 1 %
- **TEST** t3558 (`src/libs/kt-gpu/tests/chroma_key.rs`)

#### Scenario: Old numbers keep their cut on the key axis
- **WHEN** a ramp from the key colour down the leading channel is keyed with tolerance 70 and softness 25, inside a fused geometry series and at a barrier position; a key colour of mid grey is used on a grey wall
- **THEN** alpha is 0 up to 45 code values from the key colour, 1 from 70 on and linear between, the same in both positions within the class's tolerance; the grey wall keys and the coloured subject stays
- **TEST** t3567 (`src/libs/kt-gpu/tests/chroma_key.rs`)

### Requirement: The despill keeps the luma and runs on the whole frame
The despill SHALL take the excess by its strength from the leading channel of every pixel and, by its mode, restore the
luma that went, add a chosen colour for it, or neither; restoring SHALL be the default.
Why: F-MSK-004 — a despill by subtraction greys light hair.

#### Scenario: Restored despill keeps light hair light
- **WHEN** light hair strands lit by green spill are despilled in the subtract and in the restore mode, with the matte choked by −3 px
- **THEN** with restore their luma equals the original's within one code value and no green excess is left, in the grown edge too; with subtract they are darker by the removed green's luma
- **TEST** t3559 (`src/libs/kt-gpu/tests/chroma_key.rs`)

### Requirement: The matte is choked and softened in pixels of the picture
`choke` SHALL move the matte's edge inward (positive) or outward by its pixels and `soften` SHALL blur the alpha alone by
its radius, both scaled with the resolution step; a key with either SHALL leave a fused geometry series and run as a
pass of its own, and a key with neither SHALL stay a tap inside it.
Why: one plan (invariant 7); a neighbourhood is not point-wise.

#### Scenario: Choke and soften at K 1 and K 2
- **WHEN** a keyed disc is choked by 5 and by −5 px and softened by 1, 2, 4 and 6 px, at K 1 and K 2
- **THEN** the half-alpha radius moves by 5 px inward and outward within half a pixel at both K, the softened edge's deviation is half the radius within a fifth at both K with no plateau in its ramp, the colour channels equal the unsoftened frame's, and the edges of the two K lie within 1.5 output pixels
- **TEST** t3560 (`src/libs/kt-gpu/tests/chroma_key.rs`)

#### Scenario: A key inside a geometry series
- **WHEN** [event grid, greenscreen, zoom] is planned with choke 0 and soften 0, then with choke 2
- **THEN** the first plan is one fused run, the second is run, barrier, run; t305 is unchanged
- **TEST** t3565 (`src/libs/kt-fx/tests/geo_fuse.rs`)

### Requirement: Analyze sets the key from the picture in one step
Analyze SHALL compose the key's input at five moments across its owner's span, find the screen as the fullest saturated
green or blue cluster, and set the key colour, tolerance, softness, balance and despill in one undo step, saying what it
set; a row with a curve SHALL keep its curve and be named. When no screen is found, or the project changed while it
ran, nothing SHALL change and the reason SHALL be said.
Why: the owner's B3 — "an auto-analysis button … so as not to pick everything by hand".

#### Scenario: A plausible key from one click
- **WHEN** the analysis runs on frames of a subject over an uneven green screen, over a blue one, and on frames with no screen
- **THEN** the key colour lies within 6 code values of the screen's mean, the matte made from the numbers is within 3 % of the known alpha; the last answers "no screen" and gives no numbers
- **TEST** t3562 (`src/libs/kt-fx/tests/key_analyze.rs`)

### Requirement: A matte is drawn as a picture by a stage of the program's own
The stage `matte_view` SHALL draw the alpha it is given as an opaque picture: as grey, as a status (the last black and
the last white pure, what lies between them tinted), or as the complement. It SHALL be an internal kind: offered by
nothing, held by no project.
Why: F-MSK-004 trick 1 — the eye does not see alpha 6 on black; the status is an instrument, not the result.

#### Scenario: The matte, its status and the screen of a ramp
- **WHEN** a ramp keyed from 0 to 255 of alpha is drawn in each mode, and a key asked for its whole excess in the screen mode
- **THEN** grey equals the alpha, the screen its complement, the status is black at 0, white at 255, red below the middle and green above it; the whole excess gives the screen-ness before the clips
- **TEST** t3568 (`src/libs/kt-gpu/tests/chroma_key.rs`)

### Requirement: A chain's wiring runs wherever the chain runs
The picture of a chain whose effects branch SHALL be that of its graph on every carrier: an event, a
composition instance, a layer over its target, a baked layer and a video track. The wiring SHALL be part of
every key that names the picture; a chain that is a line SHALL keep the key it had.

Why: found-defects 1067 — a track's branches rendered as the line of its slots, and moving a wire changed
nothing.

#### Scenario: A track's branches
- **PATH** Open the window of a video track → add Blur and Duotone → start an arm from the Source → a Merge of the two → the preview shows the arms merged, as on an event → move the wire of an arm to the other effect → the preview changes
- **WHEN** a video track's chain branches and a wire is moved
- **THEN** the picture is the graph's, byte for byte the same graph's on the track's one event, and the composite's key follows the wire
- **TEST** t3396 (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: Every carrier
- **WHEN** one branched chain stands on an event, an instance, a layer, a baked layer and a track
- **THEN** the five pictures are equal and none is the line's
- **TEST** t3254 (`src/libs/kt-engine/tests/fx_graph_render.rs`)

### Requirement: Color Curves bend the tones and select by attribute
The video effect `color_curves` (the family crate `src/plugins/fx-video-color`, wave W9 of F-FX-007) SHALL
have nine curve rows: `luma`, `red`, `green`, `blue` — tone curves whose two ends stand at `y` 0 and 1 and
slide along `x`; `hue_hue` — cyclic; and `hue_sat`, `hue_lum`, `lum_sat`, `sat_sat` — the neutral line
`y = 0.5`, a factor `2y`. The kernel SHALL evaluate the curves in f64 into ONE table of 768 rows — the four
tone maps at rows 0–255 read by the input code, the three hue functions at rows 256–511 read by the hue, the
luma and the saturation factors read by the luma and by the saturation — and SHALL give the GPU ONE pass
that reads the picture and the table. The tone stage SHALL be lookups and integer arithmetic only: the three
channels by their maps, then the scale by the luma curve in integers, the program's integer luma. The
attribute stage SHALL run in `f32` and SHALL be skipped while the five curves are at their defaults. The
order inside the pass SHALL be the tone curves, then the attribute curves. At the defaults the table SHALL be
the identity, and the effect SHALL change no byte. The hue domain SHALL be closed: a selection at red is one
bump across the seam, not two. In a 16-bit plan (hdr-sources-to-sdr section 5) the plugin SHALL be declared
`Decl.extended` and its tone maps SHALL cover the encoded extended range.
Why: the second half of the primary correction; the table is one pass and exact where it can be — the
hue's seam is the defect the card quotes in Resolve ("the curve stops at 0.00 instead of wrapping").

#### Scenario: The neutral is the identity
- **WHEN** a chain holds a `color_curves` slot whose nine curves are at their defaults
- **THEN** rows 0–255 are the identity, the attribute stage is off, every frame's bytes equal the frame without the effect; GOLDEN_VIDEO does not move
- **TEST** t4917 (`src/libs/kt-fx/tests/video_fx.rs`), t4919 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: A known curve gives its rows
- **WHEN** `luma` is set to `(0, 0), (0.25, 0.2), (0.75, 0.8), (1, 1)` and the table is built twice
- **THEN** row 64's fourth channel is 51 within one code, row 191's is 204 within one code, the three other tone maps are the identity; the two builds are equal
- **TEST** t4917 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: The attribute stage selects by hue and is off at rest
- **WHEN** `hue_sat` carries a triple at the hue of a red patch; and then the five curves are returned to their defaults
- **THEN** with the triple only the red patch's saturation falls, with the falloff of the two boundaries; at the defaults the stage is skipped and the frame equals the tone stage's alone
- **TEST** t4918 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: The seam is closed
- **WHEN** `hue_hue` carries a bump whose centre is at `x = 0.99` and whose boundaries are at 0.89 and 0.09
- **THEN** the hue rows 227..=255 and 0..=23 form one bump: continuous at the seam, and monotone on each side of the centre
- **TEST** t4924 (`src/libs/kt-fx/tests/video_fx.rs`)

#### Scenario: A value beyond white in a 16-bit plan
- **WHEN** a deep plan holds the slot with a tone curve that lifts the top and a source above 1.0
- **THEN** the plugin is declared `Decl.extended`, it is not an island, and the values above 1.0 follow the curve — within `FrameTol::DEEP`
- **TEST** t4923 (`src/libs/kt-fx/tests/video_fx.rs`)
