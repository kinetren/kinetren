# Audio render

## Purpose

The timeline's audio engine: assembling the mix from events (transition and overlap weights, gain, track summing, reverse and warp) into f32 48 kHz/2ch, owning the state of the FX chains, the price of the place, look-ahead, loudness measurement, and offline audio analysis (loudness, sync). Ducking is the live sidechain (R.65), not an analysis.

## Requirements

### Requirement: The path — f32 48 kHz/2ch from decode to output
Audio inside the engine SHALL be f32 48 kHz stereo interleaved right after decoding and up to the output itself; FX and the mix MUST NOT see the sample rate or channel count of the source file. Event boundaries live in ticks and SHALL be converted to 48 kHz frames with floor exactly once; after that the arithmetic is integer.
Why: the warp path, which computed at the source's frequency, produced periodic clicks at 44.1 kHz (defect a of the old engine); two roundings of the boundaries give a seam of one sample.

#### Scenario: The warp does not know the source frequency
- **WHEN** an event is slowed by half (rate 0.5) on a source of any frequency
- **THEN** the FFT peak moves 440 → 220 Hz, artifacts outside ±16 bins are below −60 dB, and exactly rate·duration of the source is consumed with no accumulated drift
- **TEST** t4 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Back-to-back events sound sample-exact
- **WHEN** two audio events stand back to back and each reads its own window of the source
- **THEN** the output is a continuous ramp, exact to f32, with no duplicates or gaps at the junction
- **TEST** t1 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: Determinism and the golden reference
- **WHEN** the project is rendered twice, with a cold start and after random jumps
- **THEN** the audio bytes are identical between runs and equal the committed `GOLDEN_AUDIO`; preview == export at the same Quality
- **TEST** t7 (`src/libs/kt-engine/tests/audio_engine.rs`), t11 (`src/libs/kt-engine/tests/golden_export.rs`)

### Requirement: FX state is owned only by the audio render thread
The state of the FX chains (`FxStateStore`) SHALL belong to the audio render thread; prefetch, meters, and UI MUST NOT touch it and MUST NOT place mutexes around it. Prefetch fills only the PRE-FX cache of the decoded source. The meters' probe keeps a SEPARATE `FxStateStore` of its own (the builder syncs it, the UI reads it under its own lock; transport, "the probe"): it never touches the render thread's store. The FINAL MIX the render thread produced (after the effects, the track stages and the nested reels, before the master gain) MAY be kept by that same thread and handed out again for a covered range instead of running the effects (requirement "A covered range keeps its final mix"); nothing else produces or reads it, and the bars see it only as that thread publishes it. The sub-mix of a nested reel MUST NOT enter the `BurstCache`, and its state is keyed by the INSTANCE, not by the reel.
Why: four threads without locks over a shared delay line poisoned the reverb (defect b). Keeping the effects' output was rejected while it meant "the bytes depend on the read history"; the owner chose to keep it as a prerender does (kkt-26.11.07b, "variant A"): a covered range keeps the sound it was first heard with, and plays almost for free.

#### Scenario: A warm cache gives the same sound as the cold reference
- **WHEN** a seek into a slowed event is performed from a cache warmed by prefetch
- **THEN** the output is byte-for-byte equal to the cold reference, and there are no cache misses — prefetch warmed the pre-FX source, not the result
- **TEST** t17 (`src/libs/kt-engine/tests/warp_prefetch.rs`)

#### Scenario: Two instances of one reel do not share the reverb
- **WHEN** one nested reel with a reverb stands in two places and sounds at the same time (capability `compositions`)
- **THEN** each instance has its own sub-mix stream and its own chains; the output does not depend on which one read first
- **TEST** t564 (`src/libs/kt-engine/tests/nest_render.rs`)

### Requirement: A model edit does not destroy FX state
On any rebuild of the audio renderer, the chain state SHALL be matched by a composite key (clip id or track id) and a fingerprint of the chain's STRUCTURE (slot kinds — each slot's effect kind, a plugin slot by its id, never by the enum variant all plugin slots share): the same structure → the same processor; parameters arrive smoothed (one-pole ~20 ms); curves and GEOMETRY (entry point, length, handles) arrive as well; buffers are zeroed only on a real seek (`reset`). Structural changes (look-ahead window, pitch engine, geometry of reverb lines) SHALL rebuild the processor without touching the fingerprint. Muting a track (mute, not solo) MUST NOT remove its chains from the graph.
Why: any UI hiccup recreated the FX nodes and tore the reverb tails (defect f); the fingerprint knows only the slot kinds, and without conveying the geometry a trim left the processor with the old anchor — "sound from another event"; a key by track number would die when a neighbor was inserted.

#### Scenario: Rebuilding the graph in the middle of a tail
- **WHEN** during the sounding of a reverb tail another event is edited and the graph is rebuilt
- **THEN** the tail rings on past the event's boundary and decays by −60 dB within `tail()`, and the output after the rebuild is byte-identical to the continuous one
- **TEST** t6 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: A parameter step does not click
- **WHEN** a chain parameter changes in a jump during playback
- **THEN** the sample-to-sample jump does not exceed 1.5× the natural slope of a sine — the parameter arrived through smoothing, and the buffers were not zeroed
- **TEST** t5 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Changing the entry point with the same chain is audible
- **WHEN** the event's `source_in` is shifted (trim, cut, punch-out, re-anchoring of a morph piece) with the same id and the same chain structure
- **THEN** the sounding material shifts by exactly that amount; the anchor is reassigned by a SEAM, the output is continuous, and the reverb rings on
- **TEST** t283 (`src/libs/kt-engine/tests/reverse.rs`)

#### Scenario: A structural change rebuilds the processor
- **WHEN** the look-ahead window of a node changes, the pitch neutral becomes an asset, or the project's pitch engine is switched
- **THEN** the processor is rebuilt (audible as a mini-seek), and the static tail and look-ahead formulas agree with the node for each kind in the registry
- **TEST** t340 (`src/libs/kt-engine/tests/audio_pitch.rs`), t322 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

#### Scenario: Mute does not kill the state
- **WHEN** a track with a reverb on an event is muted and unmuted in the middle of the tail
- **THEN** the chain is not recreated, and the tail continues from the same place
- **TEST** t732 (`src/libs/kt-engine/tests/track_mix.rs`)

#### Scenario: Another plugin kind in the same slot is another structure
- **WHEN** an EQ in a slot is replaced by a filter, two plugin kinds are swapped in order, and separately a filter's cutoff is edited
- **THEN** the first two give another fingerprint (the processor is rebuilt with the new kind's node), the value edit keeps it (the state survives)
- **TEST** t1057 (`src/libs/kt-fx/tests/chain_kind.rs`)

### Requirement: There are two breaks — seek and splice — and they must not be confused
A real seek (a change of generation, a sign flip of rate, a loop flip) SHALL go through `reset` and `hard_seek` with a pre-roll of `max(tail, 100 ms)` into the void; a break of the clip-local position during CONTINUOUS output (a loop-region wrap-around, an event shifted with the mouse during playback) SHALL be a SEAM: the source is reassigned, and the reverb and the resampler live on. Misses of the pre-roll SHALL be counted separately (`warmup_misses`) and MUST NOT enter the underruns.
Why: a wrap-around taken for a seek warmed the processor ≈1.25 s on every lap — "the computer is noisy", the underruns grow, the picture freezes.

#### Scenario: A loop-region wrap-around — a seam
- **WHEN** an FX event is played in a loop three times
- **THEN** not a single new warm-up after the first, the reverb tail survives the wrap-around, and warm-up misses are not in `underruns`
- **TEST** t166 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: A region shorter than a burst
- **WHEN** a loop region of 700 frames is played through several wrap-arounds within one burst
- **THEN** there are no repeated warm-ups and no avalanche of source reads, and the output does not degenerate into silence
- **TEST** t167 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: The wrap-around is sample-continuous and consistent with the transport
- **WHEN** the transport plays the region in a loop (the wrap's rules and this test's home: capability `transport`, "Loop region wraps by transport rules")
- **THEN** the render side holds what that scenario checks: no warm-up and no seek at the wrap, so the stream equals the looped offline reference
- **TEST** t14 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: reset zeroes everything, including the predelay
- **WHEN** a processor with a reverb and a predelay receives `reset`
- **THEN** the buffers, including the predelay line, are empty — old material does not ring on after the seek
- **TEST** t319 (`src/libs/kt-fx/tests/audio_nodes.rs`)

### Requirement: Underruns are counted in 48 kHz FRAMES on both paths
The starvation counter SHALL have a single unit — the output frames replaced by silence — and it SHALL apply on both the path without FX and the path with FX. A render with a source that is certainly available MUST NOT produce underruns: any underrun in such a pairing means that the render asked for material outside its own window.
Why: the path without FX counted frames, the path with FX counted burst misses; a single starvation gave numbers differing by a factor of 1024, and the user correctly read the counter as broken.

#### Scenario: One starvation — numbers of one order
- **WHEN** two identical events, one with FX and one without, are played on a completely cold source
- **THEN** both counters are in frames: comparable to the length of the body and differing by a few times, not by a thousand
- **TEST** t280 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: A complex edit without a single underrun
- **WHEN** 12 events on two tracks with overlaps, FX, reverse, fades, and different gains are played linearly and in a three-lap loop across the junction with the source available
- **THEN** `underruns == 0`
- **TEST** t168 (`src/libs/kt-engine/tests/loop_fx.rs`)

### Requirement: Mix — transition weights, fades, overlaps, gain, track sum
A transition at a junction SHALL give a crossfade over the window with a curve chosen by the user; equal-power (`√(1−t)` / `√t`) SHALL remain the previous formula byte for byte. A fade is a transition with one live end, using the same weights against emptiness. The overlap of events on one track without a transition (`overlap_layers`) SHALL sound equal-power for two and 1/N for three or more; an overlapping transition mutes this weight and applies its own curve — there MUST NOT be double fading. Tracks without a stage are summed without weights in the previous order; for a track with a stage, the sum of its events passes the chain, the track's level and mute, and then is added to the output. The gain of an event (dB → linear) is applied after the weights; the FX tail beyond the material is not weighted. The transition "handles" read the source beyond the body's edges; material beyond the file's edges is silence WITHOUT an underrun.
Why: `GOLDEN_AUDIO` rests on these formulas, and the conversion of old overlaps MUST be byte-exact; the absence of a handle is a fact of the model, not starvation; a track's stage appears only where it is needed, so that the summation order of older projects does not move.

#### Scenario: A converted overlap sounds like the old one
- **WHEN** a legacy overlap is brought to a junction with a transition of the same window
- **THEN** the render is byte-for-byte equal to the analytical formula of the old crossfade; the weights and the handle material are exact by frame; the FX path without warp reads the handles as plain; the reverse neighbor continues the mirror formula; prefetch warms the handles
- **TEST** t136 (`src/libs/kt-engine/tests/transitions_audio.rs`), t2 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: A handle longer than the material
- **WHEN** the incoming event starts with `source_in = 0`, and the transition window asks for material to the left of zero
- **THEN** there is silence there, and `underruns == 0`
- **TEST** t136 (`src/libs/kt-engine/tests/transitions_audio.rs`)

#### Scenario: A fade at the edge
- **WHEN** an event has a transition with one live end
- **THEN** the sound rises from silence (or fades into silence) along the same equal-power ramp, half of it at the middle of the window, and silence at the edge
- **TEST** t156 (`src/libs/kt-engine/tests/transitions_audio.rs`)

#### Scenario: The crossfade curve reaches the samples
- **WHEN** the transition has Linear / SCurve / Exponential / EqualPower selected (capability `transitions`)
- **THEN** each is computed by its own formula and is audibly distinct, and EqualPower is bit-for-bit equal to the previous one
- **TEST** t226 (`src/libs/kt-engine/tests/transitions_audio.rs`)

#### Scenario: An overlapping transition applies its own curve
- **WHEN** two events in a "staircase" with an explicit transition over the overlap zone
- **THEN** Linear gives the half-sum at the middle versus the √ law, equal-power equals the bare overlap byte for byte, and without a transition the path is as before
- **TEST** t463 (`src/libs/kt-engine/tests/transitions_audio.rs`)

#### Scenario: An overlap without a transition
- **WHEN** events of one track overlap while `overlap_layers` is enabled
- **THEN** two — equal-power over the zone of overlap, three or more — 1/N; with the option disabled, the overlap is rejected by validation
- **TEST** t162 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: Tracks and gain
- **WHEN** events lie on different tracks, and one has a gain of ±6 dB
- **THEN** the tracks are summed without weights, and the gain is applied exactly
- **TEST** t2, t3 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: Track level after the event's gain
- **WHEN** a track has a level of −6 dB, and an event on it has a gain of +6 dB
- **THEN** the result equals the original within f32 rounding, and the track's stage is enabled only for that track
- **TEST** t732 (`src/libs/kt-engine/tests/track_mix.rs`)

### Requirement: Reverse — a mirror AFTER the warp; the axis is the consumed amount
A reversed event without FX SHALL sound as an exact mirror slice of the source (signed speed, −1 against the flag and the hold at zero: capability `transport`, "Audio at signed speed"); trims and cuts MUST NOT shift the surviving content. With warp, the order is "warp, then mirror": the mirror axis SHALL equal the material actually consumed (`chain_source_used`), not the end of the source window with the resampler's margin; the same axis MUST stand in the mirror branch of the burst order. The chain sees an ordinary forward stream and knows nothing about direction.
Why: an axis with a margin of 8192 frames shifted the material by 170.7 ms (63 % of the user's event length), while the video was anchored without a margin — A and V showed different things.

#### Scenario: Reverse without FX — an exact mirror
- **WHEN** an event is reversed
- **THEN** the audio equals the mirror slice of the source exactly; with warp — deterministic and not silence
- **TEST** t24 (`src/libs/kt-engine/tests/reverse.rs`)

#### Scenario: A trim of a reversed event does not move the content
- **WHEN** the right/left edge of a reversed event is edited, or it is cut
- **THEN** the surviving frames and samples sound with the same material; trims are applied to the whole link group
- **TEST** t29 (`src/libs/kt-engine/tests/reverse.rs`, `src/libs/kt-model/tests/parity_ops.rs`)

#### Scenario: Reversed + warp reads its own material
- **WHEN** an event with a reverb-warp is reversed
- **THEN** the first frame of the output reads the last frame of the CONSUMED span, not one 8192 frames further
- **TEST** t282 (`src/libs/kt-engine/tests/reverse.rs`)

### Requirement: Warp and automation domain — event time
The consumption of the source SHALL equal the integral of the speed curve over the event's OUTPUT time; the curves of all parameters live in the same time, and an early speed bump does not shift the firing moment of later keyframes, but it does shift the material under them. The warp map SHALL be a single one for audio, video, and preview (kt-model); how the signed speed reaches the resampler and the address map is capability `transport`'s ("Audio at signed speed"), and the map's two axes are its "Event speed with sign".
Why: indexing the curves by the consumed material desynchronized the parameters from the picture; three independent clamps of the speed silently turned 0.05 into 0.25.

#### Scenario: Consumption — the integral
- **WHEN** the speed grows linearly from 1 → 2 over the event
- **THEN** by the half of the event 0.625 of the length has been consumed (a parabola); the output reads the material by the integral; a volume curve with its peak in the middle of the event fires in the middle and under the slowdown
- **TEST** t246, t246b (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Keyframes are anchored to the event's time
- **WHEN** an early speed bump is inserted before the later speed keyframes
- **THEN** the firing moment of the later keyframes is not shifted, while the material under them is shifted (the probe in the tail τ=0.90); the volume follows its own curve
- **TEST** t31, t213 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: The warp map with a sign
- **WHEN** the speed curve goes negative, stands at zero, or is reversed
- **THEN** reverse does not drive the curve backwards and the profile starts at zero (the map's sign, axes and oracle: capability `transport`, t603a–t603g)
- **TEST** t269, t271 (`src/libs/kt-model/src/warp.rs`)

### Requirement: Burst order == read — one function of the source window
The source window of an event SHALL be computed by ONE function for the render and for the prefetch (`chain_source_window_ext` and its relatives): an extension only for the render MUST NOT be permitted — beyond the window the source returns silence without an underrun, and the miss would be permanent and silent. The raw reverse-transport path plays all events linearly and without warp, and SHALL have ITS OWN burst order.
Why: the prefetch, which warmed "the wrong" bursts, produced endless growth of underruns on reverses.

#### Scenario: The order covers the consumption under random jumps
- **WHEN** a slowed event is played with seeks to random places
- **THEN** wanted ⊇ consumed, and the end of the event does not drop into silence
- **TEST** t17 (`src/libs/kt-engine/tests/warp_prefetch.rs`)

#### Scenario: The raw reverse path warms what it reads
- **WHEN** the transport goes backward over a slowed event
- **THEN** every burst read by the raw render enters `wanted_audio_bursts_raw`, and the warp window does not cover it — otherwise the test guards nothing
- **TEST** t285 (`src/libs/kt-engine/tests/warp_prefetch.rs`)

#### Scenario: Look-ahead extends the window forward for both
- **WHEN** the chain has a node with an analysis window
- **THEN** the source window is extended forward by La both for the render and for the prefetch; there are no misses
- **TEST** t336 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

### Requirement: Chain lookahead (PDC) — input runs ahead of output
An effect with an analysis window SHALL read the source FORWARD of the output position and deliver the output aligned — for the rest of the engine there is no delay, the playhead and crossfades do not move. The look-ahead is included in the seek warm-up and in the source window, but MUST NOT enter the tail (`chain_tail`) — otherwise the event would sound after its end. The look-ahead formula of a kind lives in one home and matches between the node and the static function; La < 4800 frames.
When La = 0 the arithmetic SHALL be identical to the path without look-ahead (`GOLDEN_AUDIO`).
The loop region's wrap SHALL fold the look-ahead window as it folds the output: the chain input of
an event that covers the region end continues from the region start `La` frames before the output
wraps, and the source window and the prefetch request fold the same way (one function for both).
An event whose chain reads across edges (audio-fx) and which starts INSIDE the region is not what
sounds after the wrap: it SHALL NOT fold — its input continues into its own material, and the event at
the region start enters fresh (pitch-event-edges D5).
A track's chain with look-ahead SHALL obey the same rule on the summed input of the track.
Why: an output delay would shift the sound away from the picture, and a tail that included the analysis window would extend the event. A folded input that lands before the event's material is silence, and a pitch node fed silence past the region end dips exactly as at an edge.

#### Scenario: Look-ahead does not shift the output
- **WHEN** a limiter in linear mode (threshold and ceiling at 0 dB, window 5 ms) stands in the chain
- **THEN** the output equals the chain without it, sample for sample
- **TEST** t334 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

#### Scenario: The window works, the event does not sound longer
- **WHEN** a limiter with a threshold of −6 dB
- **THEN** the peak is exactly at the ceiling, the reduction completes before the peak, and `ext_end` has not grown
- **TEST** t335 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

#### Scenario: Neutral is byte-for-byte and independent of slicing
- **WHEN** a pitch shifter at zero parameters without curves; a pitch shifter that is active, with the render requested in one piece and in pieces
- **THEN** the neutral does not touch the buffer and requires no look-ahead; one piece == pieces for both engines (the grids are absolute from the event position); the pitch shift is audible on both engines
- **TEST** t337, t338, t339 (`src/libs/kt-engine/tests/audio_pitch.rs`)

#### Scenario: A look-ahead limiter at a loop wrap plays the region head, not what lies past the end
- **WHEN** a limiter with a 5 ms window and a −6 dB threshold stands on an event whose source is a 220 Hz tone up to the region end and a 1 kHz tone after it; the loop region plays three laps
- **THEN** after each wrap the output carries no 1 kHz component (below −60 dB relative to the tone) and equals, from the first frame after the wrap, the limited head of the region within the limiter's smoothing; the same render today plays 240 frames of the 1 kHz tone after each wrap (the red proof)
- **TEST** t909 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

#### Scenario: A track chain with look-ahead at a loop wrap
- **WHEN** a pitch shift and a look-ahead limiter stand on a TRACK of three events, the loop region covers the joint of two events and plays three laps
- **THEN** there is no silent run of 64 frames or more and no material from past the region end after any wrap; the output is aligned with the same track without a chain (shift 0)
- **TEST** t911 (`src/libs/kt-engine/tests/track_fx.rs`)

### Requirement: The chain is processed in slot order; the tail is honest
The chain nodes SHALL execute in slot order; the warp is not a node (it holds the monopoly on consuming the source). An effect with memory MUST live in both tail formulas — the node's and the static one; the tail extends the event's audio window, and the reverb rings on under its neighbors with a weight of 1.0.
Why: the fixed pipeline "volume always after reverb" choked the tail with the same fade that muted the input.

#### Scenario: Gain before the reverb — an input fade
- **WHEN** an automated Gain stands BEFORE the reverb and goes to zero
- **THEN** the reverb tail rings on after the input has gone to zero; on a nonlinearity ("quiet → overdrive" versus "overdrive → quiet") the order is audible on constants
- **TEST** t320, t323 (`src/libs/kt-engine/tests/fx.rs`)

### Requirement: The cost of space does not grow with project size and does not read the source in the tail
Nothing on the hot path MUST be O(the whole edit): the set of covering events is computed once by a sweep of the track, and per frame only a binary search remains; the index order in the set is ascending (f32 addition is not associative). Beyond the end of the material the dry signal is zeroed by the gate, so a chunk lying entirely beyond `gate_end` SHALL be skipped without the resampler and without reading the source — byte-identical by construction.
Why: iterating over all events for every frame gave 92 ms/s with 2000 distant events against 3.6 with seven; in the tail the warp honestly computed frames that were then overwritten with zeros.

#### Scenario: Distant events do not change the sound
- **WHEN** 2000 events are added to seven events from a minute away
- **THEN** the output is the same byte for byte
- **TEST** t292 (`src/libs/kt-engine/tests/cost.rs`)

#### Scenario: The cost does not grow with the size of the project
- **WHEN** the same two projects are rendered with measurement
- **THEN** the large one costs no more than three times the small one (on the old code — 25 times); the cost of a dense chain is printed for the measurement
- **TEST** t293 (`src/libs/kt-engine/tests/cost.rs`), t327 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

#### Scenario: The tail does not read the source
- **WHEN** the render continuously runs through the reverb tail beyond the end of the body (after the legitimate pre-roll)
- **THEN** there are zero accesses to the source, and the tail sounds
- **TEST** t294 (`src/libs/kt-engine/tests/cost.rs`)

#### Scenario: A region entirely in tails on repeat
- **WHEN** a loop region contains no body at all — only the tails of seven chains
- **THEN** the laps are deterministic, the source is not read, and there are no underruns
- **TEST** t295 (`src/libs/kt-engine/tests/cost.rs`)

### Requirement: Submix of a nested reel — a virtual media under the fetcher
A nested reel SHALL be a virtual source beneath the fetcher, not a branch in the mixer: the weights, the windows, and the f32 summation order know nothing about reels. The sub-mix is rendered ONLY FORWARD along the reel's time; reverse and stretching of the instance act on the samples of the finished mix.
The pre-roll of a move is a function of the project (the longest tail plus look-ahead over the event chains, the track stages and the nested reels, at least `MIN_PREROLL_FRAMES`), the block = 4× the pre-roll in bursts, clamped to 32…256; the value of a burst is a pure function of its index. The order of bursts goes down to the real sources, and the raw path over an embedding MUST sound.
Why: playing a reel backward means computing a third result that belongs to no one; a ring size dependent on the memory budget would make the bytes depend on the budget (capability `compositions`).

#### Scenario: Law E for audio
- **WHEN** a reel with an empty chain is nested in place of its expanded content
- **THEN** the sound is the same byte for byte; the burst order contains no address of the reel, only the addresses of its content; one reverb on a reel of ten lines — not a chain on each one
- **TEST** t447, t449 (`src/libs/kt-engine/tests/nest_render.rs`)

#### Scenario: The sub-mix in one piece == in pieces, and under reverse too
- **WHEN** an instance of a reel is rendered entirely and in arbitrary pieces, forward and reversed
- **THEN** the bytes are equal; the raw reverse transport over an embedding is not silence
- **TEST** t448, t563, t565 (`src/libs/kt-engine/tests/nest_render.rs`)

### Requirement: Loudness — BS.1770 / EBU R 128 in f64, in a pass, without master gain
The measurement SHALL give integrated loudness (LUFS), LRA, and true peak (dBTP) per BS.1770-4: a K-filter with the coefficients for 48 kHz as printed, 400 ms blocks with 75 % overlap, gates at −70 LUFS and −10 LU, ×4 oversampling for the peak. The accumulators SHALL be f64. Silence means "no number", not −70. The meter is fed the finished buffer wherever a pass already runs (export, building the peak pyramid); the player's master gain MUST NOT enter the measurement. The result does not depend on the slicing of the buffers.
Why: accumulating squares in f32 over ten minutes drifts by 0.37 LU against a tolerance of 0.1; a second pass for LUFS is a second full decode; the master gain is the loudness of the control, and the preview's number MUST match the file's number by construction.

#### Scenario: Calibration of the scale
- **WHEN** a full-scale 1 kHz sine is fed into both channels; then −20 dBFS and another 10 dB quieter
- **THEN** 0.0 LUFS ±0.1; −20.0 ±0.1; the difference is exactly 10 LU; the LRA of a steady tone ≈ 0; silence → `None`
- **TEST** t403 (`src/libs/kt-fx/tests/loudness.rs`)

#### Scenario: The reason for f64 — sums, not coefficients
- **WHEN** the squares of ten minutes of tone are accumulated in f32 and in f64
- **THEN** the f32 drift exceeds the EBU tolerance of 0.1 LU, the f64 meter is exact — moving the accumulators to f32 "for the sake of speed" is a regression
- **TEST** t403b (`src/libs/kt-fx/tests/loudness.rs`)

#### Scenario: Inter-sample overshoot and slicing
- **WHEN** a sine at a quarter of the sampling frequency with a phase of 45° (samples at −3 dBFS, the wave at 0); material with pauses is fed whole and in pieces of 1/1024/4096/7919 frames
- **THEN** the true peak sees the overshoot (> −1.5 dBTP, ≤ 0.5); LUFS/LRA/dBTP do not depend on the slicing; the gates did not pull the pauses down
- **TEST** t404, t405 (`src/libs/kt-fx/tests/loudness.rs`)

#### Scenario: Loudness on the export pass
- **WHEN** the project is exported (capability `export`)
- **THEN** the summary contains the loudness of the mix: an event 10 dB quieter gives 10 LU less, and dBTP lies at the source's amplitude; the master gain is neither in the project nor in the measurement, and a repeat gives the same number
- **TEST** t406, t407 (`src/libs/kt-engine/tests/export_loudness.rs`)

#### Scenario: The source's loudness on the pyramid pass
- **WHEN** the index service builds the peak pyramid of a file; the bin's card shows a hint
- **THEN** the LUFS/dBTP of the source are computed on the same pass and lie in the media index (the second run — without decoding); the display does not place a request, "not measured" is said in words, not shown as zero
- **TEST** t411 (`src/apps/kt-app/src/util.rs`), t412 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Offline analysis does not take the disk away from playback
- **WHEN** several analysis tasks are queued in a row; one is cancelled
- **THEN** one task runs at a time, the queue is deduplicated, cancellation clears everything, and "running" means a live task
- **TEST** t408, t410 (`src/apps/kt-app/src/analysis.rs`)

### Requirement: Sync by sound — by peak pyramid, with an honest refusal
The offset between two recordings SHALL be computed as capability `media-index` states it ("Sync by sound — by peak pyramid, sign is correct, refusal instead of a guess", the rule's home; below a confidence of 0.30 there is no answer). The command SHALL only move (without trim and link), convert "material → timeline" by the single rule of the chunk, and MUST NOT pin the event to zero.
Why: a shift "by eye" is worse than a refusal — the editor will hear a flanger and look for the cause anywhere; a value pinned to zero looks synchronized while the materials are out of step.

#### Scenario: Different microphones, sign, refusal
- **WHEN** two takes of one scene with different frequency response and noise; the arguments are swapped; two unrelated recordings
- **THEN** the offset is found to within 480 ticks; swapping changes the sign; the unrelated ones are refused, not given zero
- **TEST** t413, t414, t415 (`src/libs/kt-media/tests/sync.rs`)

#### Scenario: The command aligns the material, not the edges
- **WHEN** the beginnings of events are trimmed, and one of them is reversed; the alignment would take it beyond the start of the project
- **THEN** the offset accounts for the entry point and the reverse, and only moves; beyond the start — `OutOfRange`, not a clamp
- **TEST** t416, t417, t417b (`src/libs/kt-model/tests/sync_ops.rs`), t418 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Track stage — sum, chain, level, mute/solo; without need, the path stays the same
An audio track with a non-empty chain, a level ≠ 0 dB, or a mute (mute / not in the solo set) SHALL have a stage: the sum of its events with the same weights (fade × overlap × event gain) → the track's chain (a streaming processor without a clip shape: no source, no length, no warp) → × level → × 0 when muted → into the output. A track without a stage SHALL be summed into the output in the previous summation order — byte for byte. Muting is a multiplier, not a removal from the graph: the FX state of the events on a muted track stays alive. Solo SHALL be a set of tracks within a kind; removing solo restores the previous mutes. The key of the FX state SHALL be composite: an event or a track; inserting, deleting, and reordering tracks MUST NOT touch the state of the neighbors.
A track's chain SHALL receive look-ahead like an event's chain (the summation window is extended forward, the output is aligned with the input) and ring on as a tail past the last event (the input is silence). Mute/solo are project content and apply to the export.
A stage SHALL be allowed to depend on ANOTHER stage — through a sidechain key: then the order of computation is set by the dependency, not only by the row rank, and the key branch has its own state.
Stages have no dependencies other than the sidechain key: a track does not read a neighbor's output in any other way.
Why: reordering the f32 summations would shift GOLDEN_AUDIO; removing from the graph would wipe the state (invariant 3, defects b/f of the old engine); a key "(kind, number)" would die when a track was inserted; the owner's decision R.62 — mute and solo in the project; R.65 — a live sidechain, whose detector source is a neighboring stage.

#### Scenario: Without a stage — the bytes are as before; level, mute, and solo are exact
- **WHEN** a project without track properties is rendered; then a track's level is −6 dB; then a track with a reverb on an event is muted and unmuted in the middle of the tail; then solo on two of three tracks
- **THEN** t2/t3/`GOLDEN_AUDIO` are byte-for-byte equal; −6 dB is applied exactly after the weights and the event gain; under mute the track is silent, and after unmuting the reverb tail continues without a cold start; in solo exactly two sound, and removing solo restores the previous mutes
- **TEST** t732 (`src/libs/kt-engine/tests/track_mix.rs`)

#### Scenario: A track's chain on the sum, look-ahead, and tail
- **WHEN** a reverb stands on a track of ten lines; a limiter with look-ahead is on the track; the last event has ended
- **THEN** the tail extends across the seams (as t449), the output is aligned with the input (shift 0 relative to a track without a chain), and the tail rings on past the last event; the price of the window is measured and does not grow with the size of the project
- **TEST** t733 (`src/libs/kt-engine/tests/track_fx.rs`)

#### Scenario: The track's state key survives reorderings
- **WHEN** in the middle of a track chain's tail a track is inserted above it, then the tracks are reordered, then a track is deleted
- **THEN** the state of the chain below is untouched (the output is continuous); after the deletion the state is discarded
- **TEST** t734 (`src/libs/kt-engine/tests/track_fx.rs`)

#### Scenario: A stage depends on a stage
- **WHEN** the target track has a compressor with a key on the neighboring track, and both have their own chains
- **THEN** the key stage is computed earlier, its own output in the mix is not doubled, and the state of the key branch does not interfere with the state of its output stage (the tails of both are continuous)
- **TEST** t770 (`src/libs/kt-engine/tests/sidechain.rs`)

### Requirement: Live sidechain — stage order by key, key window, no cycles allowed
A compressor in an audio track's chain SHALL accept a KEY — another audio track of the same reel. The key signal SHALL be that track AS IT SOUNDS: the sum of its events with their weights, FX and gains, its own chain, its level, and its muting (mute / not in solo). A muted key SHALL give silence in the detector, that is, there will be no ducking — and this is exactly what a person hears.
The key SHALL be computed AT THE POSITION OF THE SAME SAMPLES that the device's slot processes: nodes with an analysis window standing BEFORE it deliver their output through their rings, and the signal at the slot is older than the chain's input by exactly their sum. The detector and the compressed signal MUST be aligned in time, otherwise the ducking fires earlier or later than the speech (on a chain of "limiter + compressor with a key" — 5 ms earlier). The key branch SHALL have ITS OWN state (its own stream through the key's chain), separate from the output stage of this same track: one and the same processor cannot be run twice per frame without losing continuity (invariant 3).
The order of stages SHALL be determined by the key dependency: the key track is computed before the target track; with equal dependencies the previous order (row rank) applies, so that the summation order of the f32 does not change. A CYCLE (A listens to B, B listens to A, of any length) MUST NOT exist: the model rejects a write that creates a cycle with a named error; the render additionally breaks the recursion — inside the key branch a compressor with a key works as an ordinary one (the detector on its own input). A key pointing to a vanished or non-audio track SHALL be considered absent (the device works as an ordinary compressor), not as a render error.
A track without keys SHALL render in the previous order with the previous code — byte for byte.
The sidechain MUST NOT add look-ahead: the ducking has no output delay, and `chain_lookahead` does not depend on the key.
Why: the owner's decision R.63/R.65 — a live device instead of a snapshot; alignment to the window of the target is the only way not to drift from PDC (R.48); the ban on cycles — because otherwise the frame would be undefined, and "fixing" a cycle silently would mean passing silence off as music.

#### Scenario: Music dips under speech live
- **WHEN** a speech track has two lines, a music track has a steady tone with a compressor whose key points to the speech track; a window covering both lines is rendered
- **THEN** the music is quieter exactly in the intervals of speech (taking attack and release into account) and returns to its previous level between them; a project without keys in the same run is byte-for-byte equal to the previous one
- **TEST** t769 (`src/libs/kt-engine/tests/sidechain.rs`)

#### Scenario: Stage order, alignment, and determinism
- **WHEN** the key track stands BELOW the target by rank; the target's chain has a node with look-ahead; the same render is run twice, and the second time in pieces with different chunk boundaries
- **THEN** the key is computed before the target regardless of rank, the ducking coincides in time with the speech (there is no shift for the look-ahead), and both runs are byte-for-byte equal
- **TEST** t770 (`src/libs/kt-engine/tests/sidechain.rs`)

#### Scenario: A cycle, a dead key, muting the key
- **WHEN** an attempt is made to assign keys in a circle; then the key track is deleted; then the key is muted
- **THEN** the cycle command is rejected with a named error and the model is untouched; with a dead key the device sounds like an ordinary compressor (no panic and no silence); with a muted key there is no ducking
- **TEST** t771 (`src/libs/kt-engine/tests/sidechain.rs`), t772 (`src/libs/kt-model/tests/sidechain.rs`)

### Requirement: A chain's cost does not depend on the process run
The render of the same chain over the same input SHALL cost the same class of time in every process run of the same build: no effect's cost, and no source's cost, may depend on where the allocator placed its buffers, on floating-point state the engine does not set, or on bytes a value does not use (the payload a dataless enum variant leaves from its stack frame). When the cost depends on the machine (for example, the core type the render thread lands on), the engine does not pin threads; the requirement then records it as a property of the machine, with the experiment that reproduces it. The fix of a placement, number-format or unused-bytes cause SHALL keep the sound byte for byte.
Why: one Slowed+Reverb slot cost ~104 ms or ~415 ms per 10 s at random from one run to the next on identical code and input. That is a 4× cost a person pays by chance, and on a loop it decides whether the audio render keeps ahead of the callback (invariant 6). The investigation found it in the synthetic source the measurement read: matched per sample, its `Sine` arm's `sin()` was hoisted out of the match and ran for `Clicks` on leftover payload bytes, a subnormal in the slow runs (design, Finding).

#### Scenario: The cause of the slow mode is gone and stays gone
- **WHEN** a `Clicks` synthetic source is built with a subnormal (6.77e-310, the value observed in the slow runs) in its pattern's unused bytes, and 2000 bursts are read from it and from the same source with clean bytes, interleaved, best of 5
- **THEN** both give the same bytes, and the dirty source costs less than 2× the clean one (before the fix: 6.8× in release, 5.5× in the dev profile). A release measurement printed by the test's `--ignored` twin shows the lone Slowed+Reverb slot at one cost with a clean and with a dirty payload, and one mode over repeated process runs
- **TEST** t991 (`src/libs/kt-engine/tests/cost.rs`)

#### Scenario: Removing the slow mode does not move the sound
- **WHEN** the fix is in, and the audio references and the per-kind sound table run
- **THEN** `GOLDEN_AUDIO`, every row of the per-kind table and the reverb tail formula are unchanged
- **TEST** t11 (`src/libs/kt-engine/tests/golden_export.rs`), t973c (`src/libs/kt-engine/tests/plugin_sound.rs`), t6 (`src/libs/kt-engine/tests/fx.rs`)

### Requirement: A split of a pitched event is one stream
An event SHALL know its run predecessor: the event on the same track that ends exactly where it
starts, plays the same media from the frame right after (`prev.source_in + prev.len == source_in`),
has the same chain structure and look-ahead, both chains read across edges (audio-fx), neither is
reversed or overlapped, no transition window lies at the join and the predecessor has no tail. When
such an event is entered fresh at its first frame while the predecessor's processor has just played to
its own end, the render thread SHALL hand the predecessor's processor on to it (a move in the store,
rebased by the predecessor's length) instead of starting it cold, and give the predecessor a reset
processor. A tail-less chain that reads across edges, entered again at its first frame after it
stopped, SHALL start fresh (the hand-off or a seek with the context pre-roll), not continue through a
seam. The decision depends on the model and on the play order only, never on slicing or timing.
Why: two pitch streams have independent grain grids, WSOLA offsets and vocoder phases, so a cut
between them steps even with full rings; a split of one material is one stream, and so it sounds
as the uncut event. A seam keeps a ring only when the output was continuous; an event that was silent
since it stopped holds a ring of where it stopped.

#### Scenario: Fifteen pieces of one event sound as the event
- **WHEN** a 1.5 s pitched event (+7 and −7 semitones, each engine) is cut into fifteen 100 ms events in place, and both are rendered from the timeline start in one piece, in bursts of 1 024 and in pieces of 333 frames
- **THEN** the fifteen events give the uncut event's output byte for byte, in every slicing, twice in a row; the same render before this change had 320 frames of silence at every join (WSOLA +7)
- **TEST** t1105 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: No hand-off where the run breaks
- **WHEN** the run of t1105 has an 8-frame gap on the timeline at join 3, a source that skips 8 frames on the 7th event (joins 6 and 7), a different chain structure on the 10th event (joins 9 and 10) and an echo with a tail on the 13th (joins 12 and 13)
- **THEN** exactly those joins start the next event fresh (its own context pre-roll), every other join hands the processor on; no join dips below half the steady level; the render is the same in one piece and in pieces
- **TEST** t1111 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: A seek into the run equals a cold start there
- **WHEN** the fifteen-event run is sought to the middle of its eighth event and to the exact start of its eighth event
- **THEN** each equals a cold render of that position (a fresh processor and its context pre-roll); continuous play through the same join equals the uncut event (the hand-off), which a seek does not have to
- **TEST** t1110 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: A loop over the run
- **WHEN** a loop region covers events 3–9 of the run exactly (its ends on their edges) and plays four laps, and another region starts in the middle of event 3 and ends in the middle of event 9
- **THEN** there is no 64-frame window below half the steady level anywhere after the first frame (the wrap is a cut between two events, without silence on either side); the laps after the first are byte-for-byte equal to each other; one piece == pieces
- **TEST** t1112 (`src/libs/kt-engine/tests/pitch_edges.rs`)

### Requirement: A split under "rings on" rings only at its end
With the pitch's echo choice at "rings on", an event whose material the next event on its track
continues frame for frame (the run relation of "a split is one stream", except that the predecessor
may ring) SHALL NOT ring its echo past its out-point: the next piece's context already carries that
echo, as the uncut event would. A split under "rings on" therefore sounds as under "cut" up to its last
piece's end, and the last piece rings on. A predecessor that rings hands nothing on. The render and
the prefetch SHALL read and order the same frames in both choices.
Why: one stream across a split is possible only for a chain whose state at the join is the next
piece's state; a ringing left piece and the right piece's context would sound the echo of the join's
material twice.

#### Scenario: A split rings only at its end
- **WHEN** a 1.5 s event with an echo before a pitch (±7, each engine) is cut into fifteen 100 ms pieces in place, rendered with "rings on" and with "cut"
- **THEN** up to the last piece's end the two are byte for byte equal; past it "cut" is silent and "rings on" rings
- **TEST** t1332 (`src/libs/kt-engine/tests/pitch_tail.rs`)

#### Scenario: A split under "rings on" — hand-off, prefetch, loop
- **WHEN** the fifteen pieces with "rings on" are rendered from the start with a recording fetcher, in pieces of 1 024 and 333 frames, and a loop region over pieces 3–9 plays four laps in pieces of 1 024 and 333
- **THEN** no join hands the processor on; no join dips below half the steady level; one piece == pieces; every source frame read is inside the prefetch request; the loop is the same in both slicings and its last lap sounds
- **TEST** t1335 (`src/libs/kt-engine/tests/pitch_tail.rs`)

#### Scenario: The ringing echo through a seam and a seek
- **WHEN** a "rings on" event with an echo before the pitch is looped by a region holding it and 200 ms past it for four laps, over a source loud and silent past its out-point; a seek lands in its echo
- **THEN** on every lap the echo rings past the out-point and is the same over both sources; the loop is the same in pieces of 1 024 and 333; the seek equals a cold render of that position
- **TEST** t1339 (`src/libs/kt-engine/tests/pitch_tail.rs`)

### Requirement: A loop lap of a chain with a tail before the pitch starts as playing from there
An event whose chain reads across its edges (audio-fx) and has a tail, entered again at its first
frame or after its out-point by a loop wrap (not as the expected input-first wrap of an event covering
the region end), SHALL start the lap as a seek to that point does: a reset and the context pre-roll.
What the previous lap still rings past its out-point SHALL go on in the processor that played it,
summed over the new lap at the tail zone's weight, until its tail ends; at most four earlier laps ring
at once (the oldest is dropped), and a seek drops them. Without a loop the output SHALL be unchanged.
Why: a seam kept the pitch's look-ahead ring of where the previous lap stopped — ≈ 75 ms of silence
with "rings on", half the level and sound from past the out-point with "cut" — while a seek reads what
will sound; the previous lap's echo rings on as two copies of the event one after another do.

#### Scenario: Every lap starts as the play from there
- **WHEN** an event with an echo (100 ms) before a pitch (±7, each engine, "cut" and "rings on") is looped by a region starting at its first frame or 50 ms inside it and ending 200 ms past its out-point (the echo has rung out by the wrap), four laps in pieces of 1 024 and 333 frames
- **THEN** every lap is byte for byte the play from the region start; both slicings are equal; before the change the deepest 64-frame window of a lap's first 1 024 frames was 0.000 of it with "rings on" and about 0.45 with "cut"
- **TEST** t1440 (`src/libs/kt-engine/tests/pitch_tail.rs`)

#### Scenario: Earlier laps ring on over a new lap
- **WHEN** the region ends 50 ms past the out-point (the echo, without and with 0.6 feedback, still rings at the wrap), seven laps, each engine, both choices, in pieces of 1 024 and 333
- **THEN** every lap is the play from the region start plus the play continued past the region end of each of the last four laps, summed oldest first, byte for byte; with "cut" the lap is the play from there alone; no lap starts below half of the play from there; both slicings are equal
- **TEST** t1441 (`src/libs/kt-engine/tests/pitch_tail.rs`)

#### Scenario: Live — loop and play over such an event
- **WHEN** the real program opens our fixture (a 440 Hz event at 1.0 s with an echo and a +7 pitch at "rings on"), a region is dragged on the ruler from the event's start to 0.4 s past its end, L turns the loop on and Space plays three laps; then the same region is played on repeat by the engine (`kt-cli probe --time`)
- **THEN** a screenshot per step; the cursor wraps three times to the event's start and stays in the region, the program still plays; the engine's four looped laps have no miss
- **PATH** open the project → drag on the ruler 1.0 s → 2.0 s: the region → L: the loop button lights → Space: the cursor runs to the region end and back to the event's start, three times → Space stops
- **TEST** t1442 (`src/scripts/live/looptail.py`)

### Requirement: An event gain at the floor is exact silence
An event's gain at the floor of its range SHALL multiply the event's samples by exactly zero. "Almost
silence" is not allowed. Every gain above the floor SHALL keep today's dB-to-linear mapping, byte for
byte (invariant 11).
Why: the owner asked for "gain down to mute" (`ktprompts_v26.10` USABILITY 6). A floor at −60 dB is
audible on loud material and is not what "mute" means.

#### Scenario: The floor renders zeros, the rest is unchanged
- **WHEN** an event with a 0 dBFS sine is rendered at the gain floor, at −6 dB and at 0 dB
- **THEN** the floor gives all-zero samples; −6 dB and 0 dB are byte-equal to the render before this change
- **TEST** t1631 (`src/libs/kt-engine/tests/clip_gain_floor.rs`)

### Requirement: A covered range keeps its final mix
The audio render thread SHALL keep the final mix of what it rendered forward, per timeline burst, in the mix store (`kt_engine::mix`), and SHALL hand out a chunk the store holds whole with no source read and no effect run (`mix_replays`). A burst SHALL be held with the scene hash of its frames (`AudioRenderer::scene_hash`: the fingerprints of every event active there — body, handles, tail — widened by the track stages' tail and look-ahead, and what the reel shares); after an edit the store SHALL drop exactly the bursts whose scene changed. Linear play (and a loop's first lap) and the later laps of a loop region SHALL be kept apart; later laps replay the second lap. A frame held is not overwritten. The store is bounded by 64 MB plus what the memory ledger grants the loop region it plays (every burst of the region and an eighth, asked by the player's prefetch thread when the region changes, never by the render thread, which reads the bound at use and evicts when a grant is taken back); without a loop it is least recently heard first. A loop longer than the bound SHALL keep a stable prefix of its lap: bursts of other contexts go first, then the lap's latest; a lap burst later than every kept one SHALL NOT be admitted (a trace record `mix_chunk` aux `passed`), an earlier one takes the latest's place. The store is cleared when a source comes, goes or is replaced (a file that came back, a changed path: the same media id). Offline paths (export, render, probe) MUST NOT read it.
A kept chunk SHALL be what a continuous play gives (kept-mix-settle). Before the first live chunk after a replayed run the effects SHALL be brought back: when the replayed frames are within the settle length of the chains heard in the chunk (`AudioRenderer::settle_frames`: an event chain's `max(tail, 100 ms) + look-ahead`, a track stage's tail and look-ahead, asked at the timeline frames the folded head plays), the effects go on from where they stopped through those frames, rendered and discarded — the continuous play itself; further, the effects are reset and a play of the settle length before the chunk is rendered and discarded through the same path, a loop's wrap included. A chunk with an underrun or a pre-roll miss SHALL NOT be kept, nor any chunk within the settle length after it, nor after a discarded warm-up that missed; after a seek, no chunk within a track stage's reach SHALL be kept while its lane's events still ring in it (`AudioRenderer::cold_after_seek`: the stage has no pre-roll). The warm-up and the chunk not kept for settling SHALL each leave a trace record (`mix_chunk` aux `warm` with the frames and how, aux `unsettled`).
Why: his 400 ms covered range ran every effect on every lap (kkt-26.11.07b, line 3–4): "three problems - performance, a rasping sound, a cache that does not work". Then (kkt-26.11.10 J1, found-defects 390) "again the glitch with the hollow sound at the beginning appeared": the live chunk after a replayed run reset the effects and was kept, so a loop's lap was recorded with the timeline before the region as its past instead of the lap before it, and replayed on every lap. A byte-exact hand-over of the FX state needs a copy of the resampler, which rubato cannot give; playing the replayed frames again (short) or the settle length (long) reconstructs it with the engine's own render.

loop-keeps-its-lap (row 550): a fixed 64 MB LRU kept nothing of a loop longer than 2.9 minutes — every lap rendered every burst.
#### Scenario: A replaced source is heard through a covered loop
- **WHEN** a covered loop of a DC source plays from the kept mix and the source is replaced by another level while it plays
- **THEN** the last half second plays the new level, not the former file's kept mix
- **TEST** t2540 (`src/libs/kt-engine/tests/player_dynamic.rs`)

#### Scenario: A covered range plays again without work
- **WHEN** a range with a reverb is played once, then played again from the same point
- **THEN** every chunk of the second play comes from the store, no source is read, and the samples equal the first play and a live render byte for byte
- **TEST** t1930 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: An edit drops only what it determines
- **WHEN** two events far apart are covered and one's parameter changes
- **THEN** the store drops the bursts of the changed event's body and tail and keeps the other's; a second play renders only that part live
- **TEST** t1931 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: From the store to live is a seek
- **WHEN** the store holds the first 40 chunks (longer than the chains' settle length) and the play goes on past them
- **THEN** the chunks after them equal a live render after a seek to the settle length before them, on the chunk grid, byte for byte, and the junction's step is within the material's own
- **TEST** t1932 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: Loop laps
- **WHEN** a region off the burst grid loops six times
- **THEN** the first lap is kept as linear play and the second as the lap, every later lap comes from the store and equals the second
- **TEST** t1933 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: The player's loop and edits during it
- **WHEN** the player loops a short range of a large project (a reel placed 400 times) for 8 s while edits arrive, each rebuild longer than the ring
- **THEN** no more than two laps render live, the rest comes from the kept mix, with no callback or render underrun
- **TEST** t1935 (`src/libs/kt-engine/tests/mix_player.rs`)

#### Scenario: A partly kept loop keeps the continuous laps
- **WHEN** the first 7 chunks of his 163 ms loop over a reverb are kept from an earlier play from the region start, and the loop then replays them and goes live 634 frames before the wrap
- **THEN** the effects go on through the 7 replayed chunks (7168 frames warmed, no reset); the first two laps heard equal the continuous play from the seek byte for byte — the second rings the first — and every later frame is the kept second lap's
- **TEST** t2370 (`src/libs/kt-engine/tests/mix_settle.rs`)

#### Scenario: Nothing is kept within the settle length after a hole
- **WHEN** a source burst is missing once during a linear play over a reverb
- **THEN** the store holds the play up to the starved chunk and again only from the first chunk at least the settle length past its end
- **TEST** t2371 (`src/libs/kt-engine/tests/mix_settle.rs`)

#### Scenario: A long replay warms the lap through its settle length
- **WHEN** an edit drops the kept mix around one event of a 3 s loop and the next play goes live in the second lap after a long replayed run
- **THEN** the chunk is warmed by a reset and the settle length before it on the chunk grid, through the loop; the live chunks equal that play byte for byte and are kept under the lap
- **TEST** t2372 (`src/libs/kt-engine/tests/mix_settle.rs`)

#### Scenario: A track stage after a seek is kept once it settled
- **WHEN** a seek lands where a track's reverb stage still rings from its lane's event
- **THEN** no chunk within the stage's reach after the seek is kept, the first kept chunk starts there; a seek where nothing rings is kept from its head
- **TEST** t2373 (`src/libs/kt-engine/tests/mix_settle.rs`)

#### Scenario: The short loop's start as the device hears it
- **WHEN** the player loops 230 ms over a reverb whose first part is kept from an earlier play, and an output device with no clock of its own takes whole quanta
- **THEN** the second lap the device plays equals the continuous play's second lap byte for byte, every lap from the fourth equals the third, no lap starts quieter than half the second's head, and nothing underruns
- **TEST** t2374 (`src/libs/kt-engine/tests/mix_settle_player.rs`)

#### Scenario: A loop longer than the store keeps its prefix
- **WHEN** a store of four bursts holding two linear ones is told a loop of ten and the laps are written lap after lap, an edit drops a kept burst, and separately a store with no loop is written ten bursts
- **THEN** the linear bursts go first and the lap keeps bursts 0–3, the later ones not admitted, the same every lap; a linear burst finds no room; the dropped burst's room takes the next lap burst and the dropped one takes the latest's place again; with no loop the last four stay
- **TEST** t2601 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: The kept mix grows by the ledger for its loop
- **WHEN** a store asks the ledger for a loop of 256 bursts over a 128-burst base, keeps the whole loop, then a claim is taken and the store fits, then the claim ends
- **THEN** its bound is the loop's bursts and an eighth rounded to 16 MB, another store that never asked keeps its base; the bytes are reported; under the claim the store keeps the first 128 bursts; the claim's end gives the growth back
- **TEST** t2602 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: A long loop replays its prefix every lap
- **WHEN** a loop of 30.5 bursts over a reverb plays six laps through a store of 12 bursts, plain and told of the loop
- **THEN** the plain store replays nothing; told, it keeps a prefix of the lap of at least 9 bursts, every lap from the third replays at least 8 chunks, and those chunks equal the kept second lap's byte for byte
- **TEST** t2603 (`src/libs/kt-engine/tests/mix_store.rs`)

#### Scenario: The player asks for its loop's mix
- **WHEN** the player's loop region is set to 400 s with memory to spare, then cleared
- **THEN** the ledger's kept-mix want becomes the region's bursts and an eighth past the 64 MB base, the store's bound that want; with no region, no want and the base
- **TEST** t2607 (`src/libs/kt-engine/tests/memory_ledger.rs`)

### Requirement: An audio build's work grows linearly with the project
`AudioRenderer::new` SHALL do work linear in the project (up to sorting): a transition's ends, its
engine events by original id and edge, a link's leader, a reel's revision and a speed curve's
profile are each found or computed once, never by a scan or a rebuild per element of another
structure. The guard counts, never times (t1671): the elements whole-structure walks touched
(`kt_time::cost`) and the bytes allocated on the building thread, at a generated project ×1, ×4 and
×16 along each axis; ×16 may cost at most 32× the ×1 work.
Why: the class of found-defects row 151 (the engine audit of 2026-11-08 M2) — an O(whole) helper in a loop
over its parts — is invisible on hand-made projects, and every edit pays every build (2 audio and
2–3 video builds per edit, rows 110, 111, 117, 150).

#### Scenario: Events with transitions
- **WHEN** 24, 96 and 384 linked A/V pairs with shaped speed curves stand butted with a crossfade at every joint
- **THEN** the audio build's walked elements and allocated bytes grow at most 8× and 32×
- **TEST** t2062 (`src/libs/kt-engine/tests/build_cost.rs`)

#### Scenario: A long shaped signed speed curve
- **WHEN** one pair carries a shaped speed curve crossing zero over 8, 32 and 128 seconds
- **THEN** the build's work grows at most 8× and 32× (the former code: 16× and 256× in segments laid out)
- **TEST** t2063 (`src/libs/kt-engine/tests/build_cost.rs`)

#### Scenario: A chain of linked curves
- **WHEN** 12, 48 and 192 events each link their gain curve to the previous event's
- **THEN** the build's work grows at most 8× and 32×: the leaders resolve first, each found once
- **TEST** t2067 (`src/libs/kt-engine/tests/build_cost.rs`)

### Requirement: An edit derives what it touched
The player's builder SHALL keep each event's derived audio state (the clip's curves in the source
domain, its tail, its address map, its context flag) and video layer from one build to the next, keyed
by a hash of everything it is derived from: the model event's text (the input of its fingerprint) and
its reel context (the source address, the track's level, the instance; for a layer the source facts,
the cameras, the raster and the frame rate). A rebuild SHALL derive again only the events whose key
changed; the memo SHALL hold the last build's events only.
Why: found-defects row 110 — every edit, and every step of a slider drag, rebuilt the derived state of
every event of the project.

#### Scenario: Slider steps on one event of 2000
- **WHEN** a project of 1000 A/V pairs (reverbs, shaped speed curves, crossfades, a reel placed twice, a morpher layer) is built, built again unchanged, then one event's gain changes five times and one layer's opacity once; and the same five gain steps go through a player
- **THEN** the first build derives every event, the unchanged one none, each step one, and each of the player's builds reports one
- **TEST** t2003 (`src/libs/kt-engine/tests/shared_build.rs`)

### Requirement: An incremental build is a fresh build
A build that reuses the last build's events SHALL equal a fresh build of the same project: every derived
audio event and video layer, the index, the stages, the nested reels, the scene hash of every burst and
the sound, byte for byte (invariant 11). The kept final mix and the FX states keep their keys: the
fingerprint `fp` of an event is unchanged by the memo.
Why: a memo whose key misses an input replays a stale event; the comparison is the only proof that
the key is whole.

#### Scenario: A sequence of edits and an undo
- **WHEN** a gain, a curve key, a trim, an event inside the reel, a removed transition, a muted track, an opacity and an undo to the start are applied in turn
- **THEN** after each the incremental build's state text equals the fresh build's, and their sound at three places and their scene hashes are equal
- **TEST** t2004 (`src/libs/kt-engine/tests/shared_build.rs`)

### Requirement: The mixdown weighs a constant run once
The mixdown of an event, with and without effects, SHALL split its frames into runs of one weight regime
— bounded by the fade windows, the overlaid windows, the lane's overlap boundaries and the FX tail edge —
and take a constant regime's weight (`fade_weight · overlap_at · gain`) once per run by the same
expression, keeping the per-frame expression in ramp runs. Each path SHALL repeat its bytes, and the paths SHALL be within `CLOSE` of each other and of the stored mix.
Why: engine-audit §3.2 "Mixdown weights": branches, a `sqrt` and a binary search per sample also where the
weight is exactly 1; invariant 11 (relaxed by determinism-relaxed to a class across paths and machines).

#### Scenario: The runs keep the mix's bytes
- **WHEN** an edit with gains, crossfades with handles in all four curves, a fade from and to nothing, two and three overlapping events, an overlaid transition, a reversed event, effects and a ringing tail renders in bursts and in slices of 777 frames, specialized, inside `cpu::with_general` and inside `cpu::with_baseline`
- **THEN** within a path the bursts and the slices are the same bytes and a second run repeats them; the general and the baseline mixes are within `CLOSE` of the specialized one, and the specialized one within `CLOSE` of its stored reference (`t2173_plain`, `t2173_with_effects`)
- **TEST** t2173 (`src/libs/kt-engine/tests/kernel_specialization.rs`)

### Requirement: The loudness meter runs at the CPU's level and keeps its bits
`LoudnessMeter::feed` SHALL run through `fast!`, its true peak SHALL read a doubled ring (no rotate of the
tail per sample) and fetch its interpolator table once per feed. LUFS, LRA and dBTP SHALL be the same bits whole, in
slices and on the baseline path, and within 2.5e-8 of the stored reference `t2174_meter` (determinism-relaxed: twice
what `std` against the former frozen math moved).
Why: engine-audit §3.2 "Analysis": the meter runs in every export and on every first opening of a file;
it took 50 ms per minute of audio, 25 after.

#### Scenario: The meter keeps its bits on both paths
- **WHEN** music-like material, a pause, a quiet stretch and an inter-sample-peak sine are measured whole and in slices of 1, 777 and 4 096 frames, and on the baseline path
- **THEN** the bits of LUFS, LRA and dBTP are the same in every slicing and on both paths, and within 2.5e-8 of the stored reference
- **TEST** t2174 (`src/libs/kt-fx/tests/kernel_specialization.rs`)

### Requirement: A restart's restored mix reaches the store while paused
The render thread SHALL drain the kept mix restored from disk into its store until the restore ring is empty, paused
as well as playing: a drain that leaves bursts asks the thread for another pass before it parks.

#### Scenario: A long kept loop shows whole after a restart while paused
- **WHEN** a three-second loop played until kept is written at rest, and a restart's player over the same folder stays paused at the loop's start
- **THEN** its bars show the whole loop restored, not the first drain's 64 bursts (found-defects 1153, the owner's H11)
- **TEST** t3648 (`src/libs/kt-engine/tests/mix_durable.rs`)

### Requirement: A reset reaches every stream, and every stream it reaches warms
A seek, a change of direction or a loop flip (`FxStateStore::reset_all`) SHALL reset every stream through an effect chain the render thread keeps: the events' processors, their ringing laps, the track stages, the nested reels' sub-mix streams AND the sidechain key branches. A nested reel's move SHALL pre-roll the tail and look-ahead of its own track stages as well as its events' chains.
Why: the class walk of kept-mix-settle. The key branch was left out of the reset: its chains went on across the jump as a seam and rang the old place into the new place's detector, so two seeks to one place ducked differently. A reel whose events were dry but whose track carried a delay or a reverb had a zero pre-roll, so a move inside it started the stage cold — silence where continuous play rings.

#### Scenario: A seek resets the key branch
- **WHEN** a ducked music track's key (the speech track) carries a delay, and the same place is reached by a seek after playing through the speech and after playing a silent place
- **THEN** both seeks sound the same, byte for byte
- **TEST** t2375 (`src/libs/kt-engine/tests/sidechain.rs`)

#### Scenario: A reel's move pre-rolls its track stage
- **WHEN** a reel's only event is dry and its track has a 600 ms delay with no feedback, and a seek lands on the echo past a block boundary of the reel's stream
- **THEN** the seek plays the continuous play's bytes; without the stage in the pre-roll it played silence
- **TEST** t2376 (`src/libs/kt-engine/tests/nest_render.rs`)

### Requirement: A warm audio render allocates nothing
Once its rings, pools and the sub-mix rings have reached their size, the audio render of a burst SHALL
allocate nothing: an event's chain output, the earlier laps' sum, a track stage's sum and key signals
and the active-event lists come from a pool the render thread's `FxStateStore` keeps; the reel maps are
made once per build; a sub-mix burst the ring let go is filled again; the warp map's reading at a seam
is memoized. The pool holds no state between calls (each buffer is cleared when taken), so the bytes
do not move.
Why: found-defects row 352 and what t2684 found beside it (per-sample-costs).

#### Scenario: Four warm seconds without an allocation
- **WHEN** a project with a warped event under a moving speed and a strength, a plain event, a track stage keyed by another track and a nested reel renders 4 s of bursts after warming, linearly and around a loop region, the source bursts already cached
- **THEN** the render thread allocates nothing in either
- **TEST** t2684 (`src/libs/kt-engine/tests/mixdown_alloc.rs`)

### Requirement: The project's program stage normalizes the mix and holds the true-peak ceiling
A document MAY have a program stage — a gain and a true-peak limiter at the project's ceiling; with none, the output
SHALL be byte for byte what it was. The stage SHALL stand at the OUTPUT of the mix: after the kept mix and the nested
reels, before the player's monitoring gain, in the forward play and in the export alike; its parameters SHALL NOT enter
the scene hash or drop a kept burst. It SHALL be fed the mix its look-ahead early, primed after a seek, through the
loop's wrap. A reel opened for editing, a reel's envelope, the golden stream, the analysis jobs and the probe SHALL run
no stage; a reverse play and a paused level SHALL apply the gain and a clamp at the ceiling. Its detector SHALL be the
meter's own interpolator. The monitoring volume SHALL stay outside the project and every measurement.
Why: the owner, kkt-26.11.20b B6 — "this should be normalization at the project level … the professional way". A stage
inside the renderer would drop every kept burst at each change of its gain.

#### Scenario: Match the program, then edit
- **WHEN** a mix measured at −19.5 LUFS with peaks at +1 dBTP is matched to −14 LUFS with a −1 dBTP ceiling, exported, then an event is made 6 dB louder and later a title on a video track is moved
- **THEN** the export measures −14.0 LUFS (±0.2) with the true peak ≤ −1 dBTP and the gain is at least +5.5 dB; after the louder event the stage reports "changed since measured" with its gain unchanged; moving a title alone reports nothing; the forward play and the export from the same start are byte-equal
- **TEST** t3919 (`src/libs/kt-engine/tests/program_loudness.rs`), t3919b (`src/libs/kt-engine/tests/program_player.rs`: the play against the export)

#### Scenario: No stage, no change
- **WHEN** the golden audio project is rendered with no program stage, with one at 0 dB over a mix whose true peak is below the inner ceiling, and the latter cut in pieces of 1/1024/7919 frames
- **THEN** the first equals the golden bytes; the second equals the first sample for sample; the slicing changes nothing
- **TEST** t4200 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: The ceiling holds for peaks between samples
- **WHEN** a sine at a quarter of the sampling frequency with a 45° phase, a full-scale square, isolated clicks, a burst out of silence and noise at +12 dB run through the stage at a −1 dBTP ceiling, in pieces of 1/1024/7919 frames and on the baseline path
- **THEN** the meter reads at most −1.0 dBTP for each and the pieces and the path change no bit; a signal under the inner ceiling passes unchanged, and after a held peak the release ends on exactly the signal; a gain change makes no step
- **TEST** t4201 (`src/libs/kt-fx/tests/program.rs`)

#### Scenario: A gain change keeps the kept mix and the loop
- **WHEN** a covered loop plays from the kept mix through a stage and the stage's gain is changed by 3 dB, the stage taken away and given back while it plays
- **THEN** no burst is dropped, no chunk renders live, the output rises by 3 dB over the smoothing time with no step at the wrap above the material's own
- **TEST** t4202 (`src/libs/kt-engine/tests/program_player.rs`)

### Requirement: Clips are matched to a target, short clips measured together
"Match loudness" SHALL set each chosen event's gain so that its own integrated loudness through its chain reaches the
chosen target; events shorter than 3 s on one track from one source SHALL be measured as one material and get one
correction; an event with no loudness SHALL be left and named; one whose level ends at its largest (+6.02 dB) short of the target SHALL be named; the whole match SHALL be one undo step of ordinary gains.
Why: Premiere's Auto-Match and Resolve's Normalize Audio Levels; Premiere's flaw with short clips.

#### Scenario: Dialogue lines of different loudness and a short one
- **WHEN** five dialogue events of different loudness, two 1 s lines 10 dB apart of one track and source and an event of silence are matched to −14, and a music event to −22
- **THEN** each long line measures −14.0 (±0.3), the music −22.0 (±0.3); the two short lines take one correction, neither its own; the silence is left and named; one Undo restores every gain
- **TEST** t3920 (`src/libs/kt-engine/tests/program_loudness.rs`)

#### Scenario: The measuring jobs yield to playback and to edits
- **WHEN** "Match the program" runs, Play starts and stops, then an event's level changes before the job ends
- **THEN** the job stands while playing and goes on after; its result is dropped with the notice that the sound changed; no gain is written
- **TEST** t4203 (`src/apps/kt-app/src/program_tests.rs`)

### Requirement: Audio is held across machines and builds by tolerance classes
Audio SHALL be byte for byte between runs of one build on one machine. Across machines, operating systems, processors and
builds, it SHALL be held against stored references, only through `assert_audio_close` with an `AudioTol` class:

- **`EXACT`:** bytes. Unprocessed mix, gain, pan, the crossfade, silence.
- **`CLOSE`:** linear processing: the largest difference and the RMS of the difference.
- **`SIGNAL`:** processing where a last bit flips a decision (dynamics, quantisers, pitch, chaotic feedback): integrated
  loudness and a third-octave spectrum.

An ad-hoc epsilon MUST NOT appear. Every audio kind SHALL have a row of its class. The thresholds SHALL be set at ×2 the
largest difference measured across the shipped platforms and the processor's paths, and a failure "on the edge" is an
investigation, not a tweak.

Why: the owner relaxed "byte for byte" (2026-11-30, Q87). One threshold would be too loose for a mix or too tight for a
compressor. The video's tolerance methodology is the one that tells a broken path apart from a different rounding.

A durable store (the disk prerender, the kept mix, the cached render) SHALL be salted by the code that makes its result — the
files and Cargo.lock entries its path list names, and each kind's family source and WGSL, comments left out — and beside them
by the kind's stored references. The references MUST NOT stand in for the source: they cover the settings a test runs, not
every setting a person uses (the owner's caches rule, no key that can go stale silently).

#### Scenario: Every audio kind holds its reference within its class
- **WHEN** every audio kind renders its cases at its defaults and at its heavy settings
- **THEN** each result is within its row's class of its stored reference, and a kind without a row fails the test
- **TEST** t4180 (`src/libs/kt-engine/tests/plugin_sound.rs`)

#### Scenario: The warp's two sinc products agree
- **WHEN** the warp's portable product (every CPU without AVX2+FMA, and aarch64) and its AVX `fmadd` product run the same probe (sub-sincs 0, 17, 127 at offsets 0, 3, 500), twice each
- **THEN** each repeats its bits, and the two are within CLOSE's largest difference relative to the value
- **TEST** t1067 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: The math forwards are accurate
- **WHEN** every function of `kt_plugin_api::math` is swept over the ranges the kernels use
- **THEN** each result is within its class of the former frozen function — two ulps of the result; the periodic `sin`,
  `cos` and `sincos` in the lesser of the result's ulps and the ulps of 1.0; `pow` under wine's CRT at 700
  (found-defects 1191) — and a platform library farther off fails
- **TEST** t4181 (`src/libs/kt-plugin-api/tests/math.rs`)

#### Scenario: A kind's salt follows its source and its references
- **WHEN** a family crate's code changes, a comment in it changes, and a kind's stored reference is re-stored
- **THEN** the code edit moves the versions of that crate's kinds and of no other crate's, the comment moves nothing, and the re-store moves that kind's version and no other kind's
- **TEST** t4183 (`src/libs/kt-engine/tests/moment_key.rs`)

### Requirement: The kept final mix survives a restart, loaded off the render thread
The kept final mix SHALL have a durable tier, the `mix/` tenant of the project's cache folder (capability
`media-index`): kept bursts SHALL be written as they are kept, while playing too (change disk-cache-during-play), in grid-aligned blocks of 64 bursts of raw f32 per
context (linear play, a loop region's laps), a manifest per block written last, keyed by `(context, burst, mix(scene_hash, salt))` with the salt
naming the decoder's major, what makes the sound (the audio path's code and the external crates that make samples, the audio plugins of the chains, a sounding generator's plugin — not the whole build) and the identities of the SOUNDS heard in the burst's
widened range (a source whose picture plays from a copy keeps its original's). After a restart a lane of its own SHALL read the blocks matching the current scenes 8 s ahead of
the playhead and over the loop region and hand them to the render thread through a bounded lock-free channel, waiting for room when it is full; neither the prefetch thread nor the render thread SHALL call the disk for it;
the render thread SHALL take them into its store as first recordings at the start of a chunk and SHALL
never read a file (invariant 2). A restored burst SHALL behave as a kept one, its leaving settled as the
continuous play (kept-mix-settle). The export SHALL never read it.
Why: found-defects 771 — the kept mix was the render thread's memory, and every covered range was rendered
live again after a restart; durable-history-and-mix D5.

#### Scenario: A covered range plays from disk after a restart
- **WHEN** a range with Slowed and a reverb is played until kept, the mix is written, the player is dropped and a new one opens the same project and plays the range
- **THEN** the render thread hands the range out with no decode and no effect run once the runs are loaded, the samples equal the first run's kept samples, and the render thread opened no file
- **TEST** t3346 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: A stale run is not restored
- **WHEN** stored runs are asked after an event's effect value changes, after a source file is replaced with the same name, and after the store's salt changes (the decoder's major)
- **THEN** the changed bursts are misses and are rendered live, the others are restored
- **TEST** t3347 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: A copy of the picture does not lose the kept sound
- **WHEN** a source reads its picture from a copy, and the salt's list is compared with its code
- **THEN** its sound identity is its original's (the kept mix stays when the copy comes or goes), a plain source's is its identity, a sounding generator's key carries its plugin's version, and `AUDIO_PATH_VERSION` is the hash of the files and crate entries `audio-path.txt` names
- **TEST** t4145, t3347b (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: Laps and linear play stay apart on disk
- **WHEN** a loop is played for three laps and linear play passes the same range, both written and restored
- **THEN** the lap context replays only in laps after the first and the linear context only in linear play, each with the samples it was recorded with
- **TEST** t3348 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: Leaving a restored range settles the effects
- **WHEN** play leaves a restored range into an unkept one
- **THEN** the effects are brought back through the replayed frames or the settle, and the samples after the edge equal a continuous play's
- **TEST** t3349 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The handoff never blocks the render thread
- **WHEN** more restored bursts than the channel holds are read, and the render thread drains ten at a time
- **THEN** the loader waits for room and throws nothing away, every burst the disk holds comes through, and the drain never takes more than it asked
- **TEST** t3350 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The bars show restorable bursts
- **WHEN** after a restart the scan at rest finds runs for the current scenes
- **THEN** the kept-mix band shows those bursts, and they are handed out without work once loaded
- **TEST** t3351 (`src/libs/kt-engine/tests/mix_durable.rs`)

#### Scenario: The audio export does not read the tier
- **WHEN** a project is exported over a filled mix tier and with it off
- **THEN** the audio outputs are byte-equal and the tier's read counter does not move
- **TEST** t3352 (`src/libs/kt-engine/tests/mix_durable.rs`)
