# Design: geometry-curves

## D1. One list

`ClipEvent::curves()`: slots, generator, Geometry node, masks. Walked places and what each held before:

| Rule | Held | Now |
|---|---|---|
| `check_links` (a link out of the reel, a cycle) | slots, generator, masks | + Geometry |
| `resolve_derived`, its order | slots, generator, masks | all |
| `slot_addr` (a slot moved) | all | all, by the one list |
| `clip_slice` (a warped piece's anchor) | slots, generator, masks | all |
| a layer's other source (the anchor's delta) | slots | all |
| `stretch_auto_span` | slots | all |
| `check_curve_source` at validation | slots, generator, masks | + Geometry |
| OTIO version by content (v10, v13) | two and three of the four | all |
| public parameters of an instance (`put_curves`) | per owner, exhaustive | as it was |
| the engine (the lead's slot) | reads the resolved event | as it was |

## D2. Old files

Until now nothing refused a Geometry curve whose leader was deleted. Refusing it at the reading would close
a project that opened yesterday, so `normalize` takes the source off: the curve plays its keys, which is
what it played. The node leads nothing (`LinkPath::parse` has no `geometry`): offering it as a leader is a
feature.

## D3. The frame over the picture

`links::derived_at`: one sample of `resolve_span`, the body `resolve_curve` runs over the event. A drag of
the frame on a row led by a formula writes a key under the formula, as the number field does; one led by a
link writes nothing the eye sees (found-defects 914).

## D4. An export's end (915)

`sched::when_down(why, f)`: a thread of its own that looks at `paused()` and parks on its own condition is told
when the last vote of a reason goes down. The jobs of the scheduler hear it already (`wait_gate`, the workers'
condvar). Walked: who reads `sched::paused()` — `render_cache` and `copies` (parked on their own `Wake`: told now),
`bg.rs` and `fx_thumbs` (checkpoints at the gate: told before). A player's own Play and Pause notify both already.

## D5. 912

The records of the trace carry no player, and the counters the tests read are the process's. kt-app has the
mechanism (`alone::own_process!`: outside nextest the test runs again in a child, alone); `render_cache.rs`
takes the same file by its path.

## D6. The carriers with a time of their own (838's class, walked 2026-11-25)

Where the widget with the formula field is drawn (`automation::draw`): an event's slots and Geometry, its generator,
its masks (D1); an instance's overrides (`apply_overrides` resolves them in the reel's domain, R.67); a
transition, a camera, a morpher layer: none of the three was resolved. `links::resolve_layers` is the one body over the owner's own
time; `resolve_reel` calls it for transitions and cameras; a layer's formula is laid out where its patch is put on a piece, over that piece's part of the block (`resolve_layer_over`, t3276: over the block it cost block × events keys a build, spec-engine's review G1). A segment formula needs no
resolving there (`curve_value` evaluates it). The speed of a layer keeps its own reader (`rate_profile_keys`).
A track's slots have no curves (`TrackCurvesUnsupported`). Links: those three offer none; one pasted from an event plays
its keys.

`Player::update_gen` set the edited values into the live source with the RAW curves; the builder's resync put the
resolved ones after it. A curve that needs resolving now waits for the resync alone.

Known and left: a camera's formula is a key a frame over its event and `cams_key` prints them once per reel and build (G2); the
interface's camera and transition graphs read the raw keys (G3).
