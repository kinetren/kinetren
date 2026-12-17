## ADDED Requirements

### Requirement: An effect gives its parts to the graph as outputs
A plugin SHALL declare its outputs beyond the first, each with a name and a kind (picture, matte or sound); the graph SHALL
let a wire start from any declared output; an output SHALL be computed only when a wire reads it, in the same pass as the
node's main output, so a graph without such wires plans and renders as before. A sound node's outputs SHALL share its one
state and its latency. The crossover `band_split` SHALL give two to four bands that, merged by Sum with nothing between,
equal the input within its class (flat magnitude for the minimum-phase split, within the audio tolerance class for the linear-phase one).
Why: the owner, `kkt-26.11.29.txt` line 20 — "filter частот так, чтобы у него было несколько выходных компонент, которые
можно дальше чейнить.. это только пример того как вообще разные фильтры должны быть устроены".

#### Scenario: A declaration is checked
- **WHEN** plugins register with a picture output on a sound kind, nine outputs, and a matte output on a sound kind
- **THEN** each is refused with its reason, and the built-in kinds register
- **TEST** t4304 (`src/libs/kt-plugin-api/tests/outputs.rs`)

#### Scenario: An output nobody reads costs nothing
- **WHEN** a chain with a greenscreen is planned with no wire from its matte, then with the matte wired into a Merge
- **THEN** the first plan equals today's; the second computes the matte in the key's own pass
- **TEST** t4305 (`src/libs/kt-fx/tests/graph_outputs.rs`)

#### Scenario: Three bands, the lows compressed
- **WHEN** a sound is split into three bands and merged by Sum, then the low band passes a compressor before the merge, then the linear-phase split is merged
- **THEN** the first is the input within 0.01 dB of magnitude at every frequency; in the second only the low band's level changes; the third equals the input within the audio tolerance class after the reported latency
- **TEST** t4306 (`src/libs/kt-engine/tests/band_split.rs`)

#### Scenario: A key's matte and a picture's channels as outputs
- **WHEN** a greenscreen's matte output is drawn by `matte_view`, and a picture is split into R, G, B and joined back
- **THEN** the matte equals the keyed picture's alpha; the joined picture equals the input byte for byte
- **TEST** t4307 (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: An output wire through the OTIO door
- **WHEN** a project whose Merge takes its Matte from a greenscreen's matte output is exported to `.otio` and imported
- **THEN** the wire is in the effect's `kt` envelope as `{"out": [n, k]}`, the envelope is v21, and the graph comes back equal; the same graph without that wire stays v18
- **TEST** t4309 (`src/libs/kt-otio/tests/fx_graph.rs`)

#### Scenario: A band wired on by mouse
- **WHEN** the person adds a Band split to a sound chain, drags its Mid output to empty space and picks a compressor
- **THEN** the compressor stands on the Mid band and Out still gets the sum of all bands
- **PATH** effects window of an audio event → "+ effect…" → "Band split" → the node's main dot is the Low band, two hollow dots under it are named Mid and High on hover, one Sum node joins the bands before Out → drag from Mid to empty space → the picker opens there → click "Compressor" → a compressor node on the Mid wire, the Sum after it reading it → play → only the mids are compressed
- **TEST** t4308 (`src/apps/kt-app/src/node_editor_tests.rs`), live scenario `node_graph_outputs`

### Requirement: A Sum takes more than two inputs
A sound Sum SHALL take up to three inputs past its Foreground, summed in their order and aligned to the latest path's
look-ahead; no other kind SHALL take them. A file without one SHALL keep its text. A kind SHALL be joined back by a Sum
when picked only if its line and its outputs are parts of its input (a crossover).
Why: the owner's line on chained parts (`kkt-26.11.29.txt` line 20) — four bands joined by a cascade of three Sums made
every band a node of its own to join; and a join of a reverb's or a filter's parts undid or doubled the effect.

#### Scenario: Further inputs are checked and written
- **WHEN** a Sum is wired from four values, and a crossfade and a plain effect are given a further input
- **THEN** the Sum is accepted and written with a `"more"` list at the outputs' version, read back equal, renumbered with its slots; the others are refused with `SocketOnPlain`
- **TEST** t4304b (`src/libs/kt-model/tests/fx_graph.rs`)

#### Scenario: One Sum of four bands
- **WHEN** a four-band crossover with a limiter on its top band is joined by one Sum, and by a cascade of three
- **THEN** the two renders are equal sample for sample at every tested frequency
- **TEST** t4306d (`src/libs/kt-engine/tests/band_split.rs`)

#### Scenario: A Sum grows its inputs by mouse
- **WHEN** the person picks a filter, an echo and a compressor, then wires a value onto a Sum's free socket and drags a further input off
- **THEN** no Sum joins the picked kinds; the wire becomes the next input and the next free socket appears; the later inputs move up
- **PATH** effects window of an audio event → "+ effect…" → "Filter" → a Filter node, no Sum → a Sum of three bands of a four-band split → the Sum shows a free "Input 4" socket → drag the Compressor's output onto it → "Input 5" appears → drag the wire off "Input 3" → the Sum reads the low, the mid and the compressed top band
- **TEST** t4308b (`src/apps/kt-app/src/node_editor_tests.rs`)

### Requirement: The crossover's phase is a choice
The crossover SHALL offer a minimum phase (no delay) and a linear phase; the linear phase's bands SHALL sum to the input
within the audio tolerance class, its delay SHALL be reported as the node's look-ahead and stay under the pre-roll, and
a file of a minimum-phase crossover SHALL keep its text.
Why: D4's row "linear phase sums exact with latency" — a band processed apart must not shift the others' phase.

#### Scenario: Linear-phase bands sum to the input
- **WHEN** a sound is split into three and four linear-phase bands and joined by one Sum, and its top band is lowered by 60 dB
- **THEN** the sum is the input within 1e-4 at every tested frequency; the line output alone is the low band; the lows keep their level
- **TEST** t4306e (`src/libs/kt-engine/tests/band_split.rs`)

#### Scenario: The phase is picked in the window
- **WHEN** the person opens a Band split's parameters and picks the linear phase
- **THEN** the slot's phase row is linear and the chain reports the crossover's delay
- **PATH** effects window of an audio event with a Band split → click the Band split node → "Phase:" shows "Minimum (no delay)", its hint names the trade in the status line → click it → click "Linear (85 ms delay)" → the row shows it
- **TEST** t4308c (`src/apps/kt-app/src/node_editor_tests.rs`), live scenario `node_graph_outputs` step `phase`

### Requirement: A picture node takes named inputs
A barrier kind SHALL be able to declare named picture inputs past its main one; its graph SHALL read only the wired ones;
a channel split SHALL give red, green, blue and alpha as outputs and a channel join SHALL put them back.
Why: D4's row "a channel join puts them back" — processing one channel apart needs a node with more than two inputs.

#### Scenario: A split joined back
- **WHEN** a picture is split into its channels and joined back with and without its alpha wire, and without its blue
- **THEN** the joined picture equals the picture byte for byte (an opaque one also without the alpha wire); without blue it differs
- **TEST** t4307b (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: A key's spill as an output
- **WHEN** a greenscreen's spill output is read by a channel join's red over a picture with green in it
- **THEN** the frame's red is the key colour's excess of the picture as it came into the key, pixel by pixel, within one code value
- **TEST** t4307c (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: An edge map and a bloom as outputs
- **WHEN** an edge detector's map is read by a channel join's red, and a glow's bloom is added back to the picture by an Add merge, at the glow's strength and at 0
- **THEN** the map is the line strength the detector draws in white; the picture plus the bloom is the glow within one code value; at strength 0 the bloom is black
- **TEST** t4307e, t4307f (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: A tape's luma and chroma as outputs
- **WHEN** a VHS tape's luma and chroma outputs are read
- **THEN** the luma is a grey picture, the line output's BT.601 luma within two code values where the line did not clip; the chroma's luma stands near mid grey and it carries colour
- **TEST** t4307g (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: A tap's output from a barrier that runs only for it
- **WHEN** a vignette's mask output is read, and when it is not
- **THEN** with the mask read, the vignette's line is its tap's line byte for byte and the mask is `255·(1 − strength·smoothstep)` within one code value; with nothing read the slot is the fused tap it always was, and the stored-frame cycles leave the kind
- **TEST** t4307h (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: Reading a tap's output inside a geometry window changes nothing
- **WHEN** a vignette between two geometry nodes has its mask read by a merge at mix 0, with both zooms cropping or with the shrunk picture's edge in the frame
- **THEN** the frame is the unwired chain's byte for byte, and the mask stands where the vignette darkens
- **TEST** t4307i (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: The plan makes a read output beside its window
- **WHEN** a vignette whose mask is read stands after a geometry node, or in a point-wise run
- **THEN** the window or the run is the unwired chain's, and a side program in front of it holds its input, runs the slot as its own op, holds the mask and loads the input back
- **TEST** t4307j (`src/libs/kt-fx/tests/graph_outputs.rs`)

#### Scenario: A camera's stages as outputs
- **WHEN** a Camera ISP's stage outputs (scene light, sensor well, readout, raw, demosaiced RGB, luma, chroma) are read, with the View row on Output and on an earlier stage; and luma and chroma with the `yuv` row off and on
- **THEN** each stage output is the View row's picture of that stage byte for byte; reading any of them leaves the line byte for byte as it was, the View's picture included; luma and chroma with the `yuv` row off agree with those with it on within one code value of Y' and of Cb Cr where the line's RGB did not clip, and reading them turns no YUV on in the line
- **TEST** t4307k, t4307l (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: Datamosh's vectors as an output
- **WHEN** a Datamosh event's vectors output is read: a texture panned by a known motion, the codec clean; a keyframe; a history at half the layer under `mv_scale` 16; a Merge reading the vectors at mix 0 and at mix 1; a memo filled by wired frames
- **THEN** the picture is the decoder's applied vectors per block at the layer's size (R = 128 + dx, G = 128 + dy, the decoder's sense: where the block is taken from), B = 0 exact, 128 clamped past 127 layer pels, 255 intra; the keyframe is intra everywhere; reading it at mix 0 leaves the frame byte for byte; the probe's key and the built plan's agree for the wired event; the memo stays within its bound with the vectors counted in it
- **TEST** t4307m, t4307q (`src/plugins/fx-video-codec/tests/walk.rs`), t4307n (`src/libs/kt-engine/tests/fx_graph_render.rs`), t4307o (`src/libs/kt-gpu/tests/stream_outputs.rs`), t4307p (`src/libs/kt-engine/tests/moment_key.rs`)

#### Scenario: An output's dot says when reading it runs the effect twice
- **WHEN** an extra output's dot is hovered, of a Vignette between two Geometry nodes and of a Greenscreen alone
- **THEN** the plan answers whether reading it makes the output beside the line (a window, a run, a K× stretch); the Vignette's mask dot says reading it runs the Vignette a second time with the picture kept, the Greenscreen's matte dot names the output only
- **PATH** open an event's effects with a Vignette between two Geometry nodes → hover the Vignette's mask dot → the status line names the mask and says reading it runs the Vignette a second time, the picture kept → open an event with a Greenscreen alone → hover its matte dot → the status line names the matte and nothing more
- **TEST** t4307r (`src/libs/kt-fx/tests/graph_outputs.rs`), t4609 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: A Y/Cb/Cr split joined back
- **WHEN** a picture is split into Y, Cb and Cr and joined back, and joined with only its luma wired
- **THEN** the joined picture equals the picture within two code values; with only luma it is the picture's BT.709 grey
- **TEST** t4307d (`src/libs/kt-engine/tests/fx_graph_render.rs`)

#### Scenario: A channel join wired by mouse
- **WHEN** the person wires a split's green and blue dots onto a join whose red is wired
- **THEN** the sockets are named Green and Blue, Blue appears once Green is wired, and the join reads the three
- **PATH** an event with a Channel split and a Channel join → hover the join's second socket → "Green" in the status line → drag the split's green dot onto it → a "Blue" socket appears → drag the split's blue dot onto it → the join reads red, green and blue
- **TEST** t4308d (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: The crossover is dragged on its band view
- **WHEN** a Band split's form is open and its first crossover line is dragged right, then on past the second line
- **THEN** the band view shows a line per crossover the bands count has; the first drag raises the low crossover in the model and leaves the others; the second stops before its neighbour
- **PATH** effects window of an audio event with a Band split → a strip of three tinted bands over the spectrum with two lines → drag the first line to the right → the low band grows and the number field shows the new frequency → drag it on past the second line → it stops just before it
- **TEST** t4308e (`src/apps/kt-app/src/node_editor_tests.rs`), live scenario `node_graph_outputs`
