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
- **PATH** effects window of an audio event → "+ effect…" → "Band split" → the node's main dot is the Low band, two hollow dots under it are named Mid and High on hover, two Sum nodes join the bands before Out → drag from Mid to empty space → the picker opens there → click "Compressor" → a compressor node on the Mid wire, the Sum after it reading it → play → only the mids are compressed
- **TEST** t4308 (`src/apps/kt-app/src/node_editor_tests.rs`), live scenario `node_graph_outputs`
