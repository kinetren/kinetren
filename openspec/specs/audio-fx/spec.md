# Audio effects

## Purpose

The registry of audio effects of an event and the node chain that runs them: processing in slot order, state as a function of the clip position, honest tails, look-ahead without delaying the output, and automation in the event's time domain.

## Requirements

### Requirement: Registry of audio kinds and a parameterized contract skeleton
Every audio effect kind SHALL be listed in the closed built-in set — the core-owned warp
(`SlowedReverb`) plus the built-in audio plugins listed by the assembler (capability `plugins`) —
with a unique id equal to its file tag, and the audio effect contract SHALL be checked by one
parameterized harness over all audio kinds of that set: the default sounds and is deterministic,
every smoothable parameter is audible at least at one end of its range, the parameter curve
works, reverse with a curve is deterministic, a repeated seek is byte-for-byte identical, and the
tail and look-ahead declared in the manifest agree with the processor's device. A new kind MUST
NOT build or register without an id and MUST fall under the harness without its own copy-pasted
checks. An audio plugin's state SHALL be created, reset on seek and kept across model edits by
the host (by clip id), on the audio render thread only; the plugin SHALL receive it only for the
duration of a process call. The tail and look-ahead formulas SHALL each have one home — the
plugin's manifest — read both by the static chain formulas and by the built processor.
Why: with 16+ kinds, hand-written tests "per effect" drift away from the code, and the
completeness lock by tags catches an effect that "compiles and silently does nothing". Moving
the formulas into the manifest removes the second home that `chain_tail` / `chain_lookahead`
were (t322 items (e)/(zh) guarded their agreement by comparison; now there is nothing to
disagree).

#### Scenario: A new audio kind falls under the harness automatically
- **WHEN** an audio kind (manifest, id, kernel) is added to the built-in set
- **THEN** the harness runs it through all points of the contract without editing the test, and the set of covered ids equals the set of audio ids in the built-in set; a plugin from the test door is not covered and not required
- **TEST** t322 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

#### Scenario: The echo's tail follows its own mix curve
- **WHEN** a chain holds a Delay at mix 0 whose own mix curve rises above 0, and a chain holds a Slowed+Reverb with a mix curve next to a Delay at mix 0
- **THEN** the static tail of the first is the echo's t60 (its repeats ring past the clip's end), and the second's tail is the reverb's alone — the echo is gated by ITS mix and ITS curve, never by another slot's
- **TEST** t990 (`src/libs/kt-fx/tests/audio_nodes.rs`)

#### Scenario: Tail and look-ahead are one formula in two homes
- **WHEN** a kind has memory (tail) or an analysis window (look-ahead)
- **THEN** the static formula of the stateless chain matches the answer of the built processor: the tail within a 2 % tolerance for integer truncation of lines, look-ahead exactly in frames, with and without a curve; for a plugin both read the manifest's declaration
- **TEST** t322 items (e)/(zh) (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

#### Scenario: A moved audio kind sounds byte for byte as before
- **WHEN** an audio family (stage 2: dynamics, modulation, filters, delay, pitch) has moved into plugin crates, and the audio references and the harness run
- **THEN** `GOLDEN_AUDIO` and every harness hash are unchanged — a per-kind table printed on the tree before any audio kind moved holds the output of each audio kind at its default, with every row at 70 % of its range, with a curve on its first Smooth row and reversed (pitch also on the vocoder engine), and an audio kind without a row fails; a model edit keeps the reverb tail and the limiter ring (the host-owned state is not recreated); a seek zeroes them
- **TEST** t322 (`src/libs/kt-engine/tests/audio_fx_registry.rs`), t973 (`src/libs/kt-model/tests/plugin_format.rs`), t973c (`src/libs/kt-engine/tests/plugin_sound.rs`)

### Requirement: Processing follows the order of the chain slots
Chain nodes SHALL execute strictly in slot order, as the chain strip in the UI shows them; no hard-wired pipeline "volume always after reverb" may exist. Single-slot chains SHALL sound byte-for-byte the same as before the node chain. Why: the interface allows dragging slots with the mouse and thereby promises an order; with nonlinear effects (distortion, compressor) the order is audible even on constants.

#### Scenario: Volume before reverb — an input fade
- **WHEN** an automated Gain stands BEFORE reverb and goes to zero by the end of the event
- **THEN** the reverb tail rings on after the input has gone to zero (the last quarter is not choked)
- **TEST** t320 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Order is audible on a nonlinearity
- **WHEN** the same pair [quiet Gain, Distortion] stands in two orders
- **THEN** "quiet → overdrive" is clean, "overdrive → quiet" is dirty: the RMS values differ by more than a factor of two
- **TEST** t323 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: One slot — the same bytes as before
- **WHEN** the chain consists of a single Gain of −6 dB
- **THEN** the output equals the source multiplied by 10^(−6/20), element by element; the committed audio reference is not regenerated
- **TEST** t321 (`src/libs/kt-engine/tests/fx.rs`), `t11_streams_match_committed_golden` (`src/libs/kt-engine/tests/golden_export.rs`)

### Requirement: Node value — a function of the clip position, not a counter of processed items
Everything that depends on time inside a node (LFO phase, the hold grid of a crusher, the grids of grains and hops of pitch shifting) SHALL be computed from the clip position, not from the number of processed frames or calls. Rendering in one piece MUST match rendering in chunks of arbitrary length, and a seek MUST match a cold render without warm-up.
Why: otherwise export and playback would sound different, and a seek would require a warm-up that an LFO does not have.

#### Scenario: LFO phase does not depend on buffer slicing
- **WHEN** a tremolo is rendered in one piece and in chunks, and also after a seek
- **THEN** the results are byte-for-byte equal; a frequency curve from 2 to 8 Hz speeds up the modulation toward the second half of the clip
- **TEST** t325 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

#### Scenario: Pitch does not depend on slicing
- **WHEN** a pitch shift is rendered in one piece and in chunks on both engines
- **THEN** the results match byte for byte
- **TEST** t338 (`src/libs/kt-engine/tests/audio_pitch.rs`)

#### Scenario: A seek clears all state, including the reverb predelay
- **WHEN** a reverb with predelay > 0 is reset before a seek
- **THEN** on zero input after the reset the output is strictly zero — old material does not leak through
- **TEST** t319 (`src/libs/kt-fx/tests/audio_nodes.rs`)

### Requirement: Two position breaks — seek and splice — are told apart
The processor SHALL distinguish a real seek (after `reset()`, a warm-up `hard_seek` with a pre-roll of `max(tail, 100 ms)`) from a position jump during CONTINUOUS output (a loop-region wrap-around, a clip shifted with the mouse during playback). At such a jump, only the source is reassigned as a seam; the state of the nodes and the resampler lives on. Parameter edits MUST NOT reset the buffers: smoothed values glide via a one-pole filter of about 20 ms.
Why: a pre-roll on every lap of a loop warmed the processor and dropped the ring into underruns, while resetting state on any edit killed reverb tails.

#### Scenario: Loop wrap-around — a seam, not a seek
- **WHEN** an FX clip plays three laps over the loop region
- **THEN** no new warm-up occurs at all, and the reverb tail survives the wrap-around
- **TEST** t166 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: Graph rebuild in the middle of a tail
- **WHEN** the model is edited while a reverb tail is sounding
- **THEN** the chain with the same structural fingerprint reuses its state: the output is byte-identical to the continuous one
- **TEST** `t6_graph_rebuild_mid_tail_preserves_state` (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: A parameter step does not click
- **WHEN** the mix parameter changes in a jump
- **THEN** the output jump does not exceed 1.5× the natural slope of a sine
- **TEST** `t5_param_step_does_not_click` (`src/libs/kt-engine/tests/fx.rs`)

### Requirement: The tail is honest; "warming up" and "sounding" are kept apart
The chain tail SHALL be the maximum over the nodes and honest (t60 for the longest line); the extension of the event window relies on it. The tail rings past the clip boundary and decays to −60 dB within `tail()`. Look-ahead (the analysis window) MUST NOT enter the tail: it warms up a seek and widens the source window, but it does not extend the event.
Why: the tail and the warm-up used to be one number; a limiter with an analysis window does not ring after the clip, and an extra tail would be audible as the event sounding after its end.

#### Scenario: A reverb tail rings on and decays
- **WHEN** a clip with reverb ends
- **THEN** the output past the clip boundary is not zero and decays by −60 dB within `tail()`
- **TEST** `t6_reverb_tail_rings_past_clip_end_and_decays` (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: The limiter window does not grow the tail
- **WHEN** an event with a limiter ends
- **THEN** after the end of the event there is silence: the analysis window does not extend the sound
- **TEST** t335 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

### Requirement: Lookahead — input runs ahead of output, no delay for the host
An effect with an analysis window SHALL read the source ahead of the output position and deliver its output aligned: for the rest of the engine the delay is zero, the playhead and crossfades do not move. The source window SHALL be extended forward by the look-ahead in ONE function, which both the render and the prefetch ask. Changing the look-ahead window (and the pitch engine) is structural: the processor is rebuilt. The total look-ahead MUST be less than the minimum seek pre-roll (4800 frames).
Why: the output delay would drift against the master clock and neighboring tracks; a window extended only for the render would produce a silent cache miss — beyond the window the source would return silence without an underrun.

At a wrap of the loop region the look-ahead SHALL read the NEXT LAP: the chain's input crosses the
region end `La` frames before the output does and continues from the region start, so the frames a
look-ahead node holds at the moment the output wraps are the head of the region — the material that
will actually sound. A look-ahead node's rings and grids SHALL survive every seam (a loop wrap, a
clip shifted during playback, a re-anchored material): they are keyed by the continuous position of
the stream since the last real seek, while the node's curves are read at the clip position of the
grain. A loop wrap MUST NOT produce a silent run or material from beyond the region end, for any
region length, including a region shorter than the look-ahead window.
Why: the pitch node re-initialised its rings on every position jump and the source was re-seated only
when the output wrapped, so the first `La` = 4 608 frames (96 ms) after each wrap were synthesised from
an empty ring — "on a loop a piece of silence is always heard, and on a small loop total silence"
(ktprompts v26.10.18 item 7); the limiter's ring meanwhile emitted material from past the region end.

#### Scenario: Look-ahead does not shift the output
- **WHEN** a limiter with a 5 ms window sits in linear mode (threshold and ceiling at 0 dB)
- **THEN** the output equals the chain without the limiter, sample for sample
- **TEST** t334 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

#### Scenario: The ceiling is guaranteed and the reduction starts before the peak
- **WHEN** a limiter with a −6 dB ceiling processes clicks
- **THEN** the peak is exactly at the ceiling, and the gain drops within the window before the peak
- **TEST** t335 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

#### Scenario: Prefetch covers the look-ahead window
- **WHEN** a chain with a look-ahead node is rendered
- **THEN** everything read from the source enters the prefetch request (`wanted ⊇ read`)
- **TEST** t336 (`src/libs/kt-engine/tests/audio_lookahead.rs`)

#### Scenario: A loop with pitch has no silent run
- **WHEN** a clip of a 440 Hz sine carries a pitch shift of +7 semitones (WSOLA, then the vocoder), a loop region of 1 s that is aligned neither to a burst nor to the pitch hop plays four laps through the looped render in bursts of 1 024 frames
- **THEN** after the first output frame there is no run of 64 or more frames below −80 dBFS anywhere, in particular none after a wrap (both engines); with WSOLA the RMS of every lap is within 1 dB of the first lap (the vocoder's level depends on the phase its synthesis starts from — 0.56 or 0.25 RMS by cold-start position, with no loop at all — its own defect, left for its own change); the same render before this change showed a run of 4 136 (WSOLA) and 2 839 (vocoder) frames after each wrap (the red proof)
- **TEST** t906 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: A short loop with pitch still sounds
- **WHEN** the same pitched clip plays loop regions of 700 frames (shorter than a burst), 3 000 frames (shorter than the look-ahead) and 6 000 frames (just longer than it), twenty bursts each
- **THEN** every burst carries signal (RMS at least half the dry RMS of the same tone), no burst is all zeros; there are no repeated warm-ups and no underruns (as t167)
- **TEST** t907 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: The looped pitch is deterministic, sliced or not, and reads only what was ordered
- **WHEN** the four-lap looped render of t906 is run twice, once in bursts of 1 024 and once in pieces of 333 frames; and the source reads during it are compared with the prefetch request for the same looped window
- **THEN** both runs and both slicings are byte-for-byte equal; the first lap up to `region end − La` equals the plain (non-looped) render of the same range; everything read from the source is in the prefetch request (`wanted ⊇ read`)
- **TEST** t908 (`src/libs/kt-engine/tests/loop_fx.rs`)

#### Scenario: A real seek and a moved clip with pitch
- **WHEN** a pitched clip is sought cold to a position and rendered; the same position is reached by continuous playback; then the clip is shifted on the timeline during playback (a seam that is not a loop wrap); and a neutral pitch (zero semitones, no curve) plays a loop
- **THEN** the seek equals the cold render of that position; the shifted clip continues without a silent run of 64 frames or more; the neutral pitch leaves the looped buffer byte-for-byte equal to the dry loop and asks for no look-ahead
- **TEST** t910 (`src/libs/kt-engine/tests/audio_pitch.rs`)

### Requirement: A neutral effect — byte-for-byte identity
An effect with neutral parameters and no curves SHALL NOT touch the buffer and SHALL NOT require look-ahead: zero semitones for pitch, zero gains for EQ, width 1.0 for stereo width. The default of a new parameter SHALL be the previous behavior byte for byte; the committed audio reference MUST NOT be regenerated when a kind is added.
Why: an effect added "to try out" must not silently change the export.

#### Scenario: Neutral pitch — pass-through
- **WHEN** PitchShift with zero semitones and cents and no curves stands in a chain on any engine
- **THEN** the output equals the dry signal byte for byte, and the chain's look-ahead is zero
- **TEST** t337 (`src/libs/kt-engine/tests/audio_pitch.rs`)

#### Scenario: The reference holds
- **WHEN** a kind or a parameter is added to the registry
- **THEN** the golden export matches the committed hash
- **TEST** `t11_streams_match_committed_golden` (`src/libs/kt-engine/tests/golden_export.rs`)

### Requirement: Pitch — height without changing duration; the engine is a project setting
PitchShift SHALL work on the clip-local stream AFTER the warp, without consuming the source (the event duration does not change, the warp's monopoly stays intact). There are two engines: WSOLA and a phase vocoder. The choice SHALL be a project setting (not an effect parameter), change through an ordinary command with undo, and survive saving; the default is not written to the file.
Why: the engines cover different material, and the choice is part of the editor's work for the whole edit, not a hidden application setting.

#### Scenario: Both engines shift the pitch
- **WHEN** a 440 Hz sine is shifted by +7 and −5 semitones with each engine
- **THEN** the spectral peak is at 440·2^(st/12) (±0.5 %), the original frequency has lost more than 100× in energy, and the result is deterministic
- **TEST** t339 (`src/libs/kt-engine/tests/audio_pitch.rs`)

#### Scenario: Engine — a model edit
- **WHEN** the pitch engine is changed in the project settings
- **THEN** the sound changes, the choice survives a file round-trip, and the change is undone by undo
- **TEST** t340 (`src/libs/kt-engine/tests/audio_pitch.rs`)

### Requirement: Effects do what is written on their handles
The formulas of the kinds SHALL be verified by direct probes: a filter cuts, an EQ shelf does not touch another band, a crusher produces a harmonic comb, width 0 gives equal channels, a delay repeats exactly every time_ms in a decaying series, ping-pong crosses the channels, a compressor follows its ratio law, a gate silences quiet input and passes loud input. The frequency response graph of the equalizer SHALL be computed by the same code that produces the sound.
Why: the harness checks "audible" but not "correct"; a frequency response picture computed by a second copy of the formulas would diverge from the DSP at the first edit of the kernel.

#### Scenario: Spectral probes of the filter, EQ, crusher, and width
- **WHEN** sines pass through an LP filter, an EQ shelf at −12 dB, a 3-bit crusher, and width 0
- **THEN** the LP cutoff is ≥ 40 dB at 8 kHz, the shelf does not touch the high frequencies, the crusher's harmonic peak lies in its band, and the channels are equal at width 0
- **TEST** t324 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Echo and dynamics
- **WHEN** clicks pass through a Delay (including ping-pong), a Compressor at 4:1, and a Gate
- **THEN** the repeat occurs at time_ms, the series decays, the second repeat in ping-pong is in the opposite channel; −6 dB → −15 dB (±1.5 dB); a quiet sine is muted, a loud one passes
- **TEST** t326 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

#### Scenario: EQ frequency response from the kernel coefficients
- **WHEN** the EQ response graph is computed from the current biquad coefficients
- **THEN** the peak equals the gain of its band at f0 (±0.05 dB), zeros give 0 dB across the whole sweep, Q narrows the band, and the cascade is the sum in dB
- **TEST** t348 (`src/libs/kt-fx/tests/audio_nodes.rs`)

### Requirement: Audio automation lives in the event's time domain
The curve of any audio parameter SHALL be a function of the event's output progress (the "span cut out by the event, without accounting for slowdown"), while the keyframe is stored in the MATERIAL's tick. The source consumption under a speed curve SHALL be the integral `S(tau) = ∫rate` over output time; the warp profile SHALL start at zero even when the keyframe is hidden by trimming to the left of the input; for a mirrored clip the curve MUST NOT play backwards. A slot without a curve SHALL collapse into a single multiplier (the constant path stays byte-for-byte the same as before).
Why: a domain in material terms made the speed curve's axis depend on the curve itself, shifted the firing moments of other people's keyframes, and left the right side of the graph unreachable.

#### Scenario: An early speed bump does not shift the moments of later keyframes
- **WHEN** an early ×2 bump is added before the speed profile
- **THEN** later keyframes fire at the same output-time moments but on different material (the probe both on the plateau τ=0.55 and in the tail τ=0.90)
- **TEST** t31 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Volume by curve, and without a curve — untouched
- **WHEN** a triangular db curve is on a Gain, and the neighboring clip has no curve
- **THEN** the level rises toward the middle and falls toward the end, and at the peak it equals the original level; without a curve the signal is untouched; legacy slowed keyframes migrate into curves and continue to act
- **TEST** t213 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: Consumption — the integral over output time
- **WHEN** the speed goes linearly from 1.0 to 0.5 over the event
- **THEN** by the half of the event 0.625 of the length has been consumed (a parabola), not 0.75
- **TEST** t246 (`src/libs/kt-engine/tests/fx.rs`), `clip_processor_follows_integral_map` (`src/libs/kt-fx/tests/integral_map.rs`)

#### Scenario: The curve of another parameter on a slowed clip
- **WHEN** the clip is slowed by half, and the volume curve is a triangle with its peak in the middle of the event's material
- **THEN** the peak falls in the MIDDLE of the event, not at its end
- **TEST** t246b (`t246_gain_curve_peaks_at_event_middle_under_warp`, `src/libs/kt-engine/tests/fx.rs`)

#### Scenario: The profile starts at zero when the keyframe is hidden
- **WHEN** the speed keyframe lies to the left of `source_in` (after a TrimStart or on the right half of a Split)
- **THEN** `S(0)` is exactly zero, the forward and inverse maps remain mutually inverse, and beyond the edges the extrapolation holds the speed at zero
- **TEST** t269 (`src/libs/kt-model/src/warp.rs`)

#### Scenario: A mirrored clip does not play its curve backwards
- **WHEN** on a clip with `reversed` a keyframe is placed at the start of the event
- **THEN** it fires at the start, not at the end: the mirror lives in the keyframe normalization, and the DSP knows nothing about reversal
- **TEST** t271 (`src/libs/kt-model/src/warp.rs`), t322 item (g) (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

### Requirement: Warp is not a node; it consumes the source exclusively and cleanly
The warp (resampler) SHALL remain a separate field of the processor, not a node: it alone consumes the source strictly sequentially through an internal cursor, without skips, duplicates, or seam stitching; the speed module feeds into the resampler. The chain's input and output are only f32 48 kHz/2ch; no node MUST see the file's sample rate.
Why: two consumers of the source would diverge from the prefetch window, and computing at the file's frequency produced periodic clicks.

#### Scenario: Halving the speed is clean and consumes exactly rate·duration
- **WHEN** a 440 Hz sine is slowed by half
- **THEN** the tone is 220 Hz, artifacts are below −60 dB outside ±16 bins; exactly rate·duration is consumed, with no drift
- **TEST** `t4_slowed_halves_pitch_without_artifacts`, `t4_warp_consumes_source_at_rate` (`src/libs/kt-engine/tests/fx.rs`)

### Requirement: The cost of a dense chain is measured, not asserted
The cost of audio rendering for dense chains SHALL be measured by a printout in the release build (`#[ignore]`), not by an assertion: speed is judged only on release builds.
Why: in debug the numbers are off by a factor of nine, and a threshold in an assertion would break on any CI machine.

#### Scenario: Printing the price of seven full chains
- **WHEN** seven events with a chain of six nodes are rendered in release
- **THEN** the milliseconds per second of sound are printed; the reference point is units to tens of percent of real time
- **TEST** t327 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

### Requirement: Compressor with a KEY input — ducking with the same instrument
The compressor SHALL accept an optional KEY signal (sidechain): the detector computes the envelope from it, while the compression is applied to the node's own input. The compression law, units, and parameter limits MUST NOT change — the key changes only the SOURCE OF THE DETECTOR. Without a key the node SHALL compute exactly what it did before this work, byte for byte (`GOLDEN_AUDIO`, t2/t3 without regeneration), and MUST NOT pay for the key branch with an allocation or an extra pass.
The key signal SHALL arrive at the node as a processing argument in the same domain (f32 48 kHz/2ch) and over the same window as its input; the key branch MUST NOT have its own state, its own fetcher, or its own copy of the parameters — otherwise the device would have a second definition of what it does. A key BELOW the threshold SHALL leave the signal untouched (the ducking does not "breathe" in the pauses), and a key ABOVE the threshold SHALL produce the same reduction that the same signal would produce on its own input (one formula, verified by comparing two runs).
A second kind of effect for ducking SHALL NOT exist: "ducking" is a compressor with an assigned key, and it is shown by the same parameter widget.
Why: the owner of R.63 — "everywhere meaningless copy-pastes of the same code accumulate, when it is possible to… show that ducking works in the program, for example via two compressors"; the industry precedent is the Track FX ducker in Resolve, which is fed by the signals of the dialogue tracks. A key as STATE of the node (a setter that lives between calls) was rejected: it would create a hidden dependence on the order of calls, and invariant 2 requires that state be touched only by the render thread and only on its own window.

#### Scenario: The key controls, the input is compressed
- **WHEN** a steady tone is fed to the compressor's input and a speech sample with pauses is fed as the key; then the same run without the key
- **THEN** with the key the output level drops exactly during the speech intervals and returns during the pauses (attack/release by its own parameters); outside the speech the output equals the input up to makeup; without the key the result is byte-for-byte equal to the previous code
- **TEST** t767 (`src/libs/kt-fx/tests/sidechain.rs`)

#### Scenario: Neutrality and cost
- **WHEN** the golden chains are run without a single key; then a chain with a key during silence in the key
- **THEN** `GOLDEN_AUDIO`, t2, t3, and the t322 harness are green without regeneration; with silence in the key the output equals the input (up to makeup), and there are no allocations in the processing
- **TEST** t768 (`src/libs/kt-fx/tests/sidechain.rs`), t322 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

### Requirement: Audio catch-up — presets over existing nodes before new nodes
The audio part of the catch-up (wave W7 of F-FX-007, "voice presets": telephone, megaphone, radio,
robot, chipmunk/deep) SHALL be delivered first as chain presets and built-in variants over the
existing audio kinds; a new audio node SHALL be added only where no chain of existing nodes
expresses the sound (today: a ring modulator for "robot"), as an audio plugin with declared state,
tail and look-ahead (capability `plugins`) that falls under the parameterized harness without a
test of its own. The note SHALL list every built-in audio id.
Why: CapCut's voice changers are presets of filters, pitch and distortion; we have every one of
those nodes and the preset library that carries curves (F-AUT-004). A node per preset would grow
the harness and the catalogs for sounds the chain already makes.

#### Scenario: The audio list matches and the wave declares what is new
- **WHEN** the guard compares the audio list of F-FX-007 with the audio kinds of the registry and
  reads wave W7 of the change design
- **THEN** the list equals the registry (18 ids today); W7 names its presets by the existing ids
  they chain and names exactly the nodes it adds, each with the family crate it lives in
- **TEST** t978 (`src/apps/kt-cli/tests/fx_catalogue.rs`), t982 (`src/apps/kt-cli/tests/fx_catalogue.rs`)

### Requirement: A look-ahead window that reads across the event's edges
A kind whose output at a moment is built from the input around that moment (pitch: a grain, an FFT
frame) SHALL declare that its look-ahead window reads across the event's edges
(`Decl.reads_across_edges`); a kind that shapes what the event outputs (the limiter) SHALL NOT. When a
chain has such a node with a non-zero look-ahead and, if it warps time, its speed at the event's start
moves forward ("the context applies", one function `chain_context` for the processor and the window
functions), the chain's input around the event's edges SHALL be the event's own source: the seek
pre-roll reads before the in-point and the input continues past the out-point by the look-ahead. A
content gate right after the last such node SHALL cut the result back to the event (and the dry side
of a layer mix waiting for its marker with it), so nothing outside the event is heard and nodes after
it see the event as cut; nodes BEFORE it process the material too, and a tail of theirs ends with the
event. The render and the prefetch SHALL extend the source window in the same
function. A chain where the context does not apply SHALL be byte for byte as before.
Why: an event is a window into its material, and pitch is a time-scale operation — the pitched event
is "the material pitched, then cut", as clip pitch is applied to the source media in other editors.
Cut first and pitched after, its grains at the edges were half silence: fifteen short pitched events in
a row tore (kkt-26.11.01 item 15) — WSOLA +7 had 320 frames of total silence before every join, −7
250 frames after it, and the vocoder dropped to 0.42 of its level. A limiter that saw past the
out-point would duck before a peak that is never heard, so it does not read across. The owner's own
case (pitch-context-whole-chain) was a morpher's pitch AFTER the event's Slowed+Reverb on copies of
one piece of a reel: limited to chains with nothing before the pitch, the fix left it at 3 % of its
level at every join.

#### Scenario: Pitched events of other material have no dip at their edges
- **WHEN** fifteen 100 ms events, each from a different place of a 440 Hz sine (no event continues another), carry a pitch shift of ±7 semitones, with each engine
- **THEN** no 64-frame window within 1 024 frames of a join falls below half of the steady level of its event (before: total silence with WSOLA); the render is the same in one piece and in pieces of 1 024 and 333 frames
- **TEST** t1106 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: Nothing outside the event is heard; a reverb after pitch rings only on the event
- **WHEN** one pitched event (+7) stands in the middle of a timeline over a source that is loud before and after it; then the same event with an echo AFTER the pitch
- **THEN** the output before the event's start and (without a tail) after its end is exactly zero; with the echo after the pitch the tail equals the echo of the gated pitched event
- **TEST** t1107 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: The prefetch orders the context
- **WHEN** pitched events (forward and reversed) are rendered with a recording fetcher from a cold seek and through their edges
- **THEN** every source frame read is inside the prefetch request for the same range (`wanted ⊇ read`), including the pre-roll before the in-point and the look-ahead past the out-point
- **TEST** t1108 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: Who reads across edges
- **WHEN** the static `chain_context` and the processor's own decision are compared over chains: pitch alone, a limiter alone, neutral pitch, limiter + pitch, pitch + echo, echo + pitch, Slowed+Reverb + pitch
- **THEN** they agree; every chain with an active pitch reads across (an echo or Slowed+Reverb before it included), the limiter alone and neutral pitch do not; the limiter alone renders an event cut from a longer material byte for byte as the same event with silence around it
- **TEST** t1109 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: Copies of a reel piece with Slowed+Reverb and a morpher's pitch do not tear
- **WHEN** five abutting copies of the same 0.72 s piece (the same in-point) carry Slowed+Reverb (rate 1, mix 0.1, a rate curve that turns negative far past the events) and a pitch +5 — in the event's chain and appended by a morpher — over a 440 Hz sine and over a reel holding it, with each engine
- **THEN** no 64-frame window within 1 024 frames of a join falls below half of the steady level (before: 0.034); the render is the same in one piece and in pieces of 1 024 and 333 frames
- **TEST** t1113 (`src/libs/kt-engine/tests/pitch_edges.rs`)

#### Scenario: A node before the pitch processes the material, and its tail ends with the event
- **WHEN** one event (+7) over a loud source carries an echo BEFORE the pitch, then Slowed+Reverb (rate 0.8) before it, forward and reversed, rendered with a recording fetcher
- **THEN** the output outside the event is exactly zero (the echo's tail ends with the event), the edges sound, and every source frame read is inside the prefetch request (`wanted ⊇ read`), the pre-roll before the in-point included
- **TEST** t1114 (`src/libs/kt-engine/tests/pitch_edges.rs`)

### Requirement: The echo of the effects before the pitch — cut at the event's end or rings on
An edge-reading kind (pitch) SHALL carry a choice "echo of the effects before the pitch": **cut at
the event's end** (the default, written nowhere) or **rings on after the event**. "Cut" SHALL be the
sound of the context as it is (the nodes before the pitch process the material on both sides, the
content gate cuts the result to the event) byte for byte. "Rings on" SHALL leave everything up to the
out-point byte for byte as "cut", and from the out-point on the output SHALL be the chain up to the
pitch run on the event's own sound followed by silence — split off from the running state exactly
where the input reaches the out-point — so the echo past the end contains no frame of the material
after the out-point and starts at the out-point without a hole. When nothing before the pitch rings,
"rings on" SHALL be "cut" byte for byte. A chain whose state cannot be split off SHALL stay cut at the
end.
Why: the owner's events carry their own Slowed+Reverb under a morpher's pitch; since the pitch reads
across the edges, the reverb's echo was cut with the event, and asked about it the owner wanted both
("make an option so it can be done this way and that way", 2026-11-01). One pitch stream cannot both
read the next material for its last grains and keep it out of the echo (the earlier rejected
alternative: ≈ 40 ms of foreign sound after every event or a 96 ms hole); a second stream split off at
the out-point does both. The start stays the cut's start: restarting the effects before the pitch at
the in-point (no echo of the material before it) put a step into the pitch's input, and the vocoder
fell to 0.29 of its level at every event's start.

#### Scenario: The echo rings on and carries nothing of the next material
- **WHEN** an event (±7, each engine) with an echo before the pitch stands over a source that is loud past its out-point, and over the same source silent past its out-point, with "rings on" and with "cut"
- **THEN** with "cut" the output past the out-point is zero; with "rings on" it is not, and it is byte for byte the same over both sources (no frame of the next material); the body before the out-point equals the "cut" body; no 64-frame window in the first 1 024 frames past the out-point is a hole (below a tenth of the echo's level there); one piece == pieces
- **TEST** t1331 (`src/libs/kt-engine/tests/pitch_tail.rs`)

#### Scenario: The joins of "rings on" keep the "cut" bodies
- **WHEN** fifteen events of other material with an echo before the pitch (±7) and the owner's five copies with Slowed+Reverb and a morpher's pitch +5 are rendered with "rings on", with each engine, and each event alone
- **THEN** every event's body equals its "cut" body and no 64-frame window within 1 024 frames of its own edges falls below half of its steady level; the reverb of each copy rings on past it; nothing changes before the first out-point; one piece == pieces of 1 024 and 333 frames
- **TEST** t1333 (`src/libs/kt-engine/tests/pitch_tail.rs`)

#### Scenario: "Cut" is the former sound; "rings on" without an echo before the pitch changes nothing
- **WHEN** a pitch's echo row is set to "cut" explicitly; pitch alone, a limiter before the pitch, an echo AFTER the pitch and a neutral pitch after an echo are rendered with "rings on" and with "cut"
- **THEN** the explicit "cut" is the default slot; each "rings on" render is byte for byte its "cut" render; with an echo before an active pitch the two differ
- **TEST** t1334 (`src/libs/kt-engine/tests/pitch_tail.rs`)

### Requirement: An audio state can be split off
An audio state SHALL be able to give a copy that continues exactly as it would on the same input
(`fork`); a state that cannot SHALL say so, and the host SHALL then not ring the echo of its chain
past the event's end. Every built-in audio kind SHALL fork.
Why: "rings on" splits the chain up to the pitch at the out-point; a copy is the only exact form that
costs nothing between event ends.

#### Scenario: Every built-in audio kind forks and continues as itself
- **WHEN** every built-in audio kind (defaults, then every row at 70 %, each pitch engine) has processed a second of a tone, is forked, and both copies process the same next second; then one copy gets different input
- **THEN** both outputs of the same input are byte for byte equal, and feeding one copy leaves the other untouched
- **TEST** t1330 (`src/libs/kt-engine/tests/pitch_tail.rs`)

### Requirement: A simulated device is one across an A/V link group
When a paired kind's slot is added to, edited on or removed from an event, the model SHALL, in the
same undo step, give every linked event of the other kind (video ↔ audio) the counterpart slot: the
n-th slot of a paired kind matches the n-th slot of its counterpart; values and curves copied, a
missing one appended at the chain's end, an extra one removed. The slot's bypass and masks SHALL stay
each side's own. A morpher patch SHALL hold both halves as its own slots by the same rule (capability
`morpher`, "A patch holds both halves of a paired device, each switchable"); no half SHALL be derived
at render time.
Why: kkt-26.11.03b D1 — adding VHS Tape to an event with audio must put its sound on that audio,
visible and switchable off; presets, paste, automation and morpher batches go through the same doors.
kkt-26.11.18b item 3 — the derived half of a morpher could not be switched off.

#### Scenario: VHS Tape on a linked pair
- **WHEN** VHS Tape with head A clogged is set on a video event linked to an audio event with a gain;
  undone and redone; the sound slot's tracking edited; a tracking curve put on the picture's slot; the
  sound switched off; a second tape added; every tape removed
- **THEN** the audio chain is `gain, vhs_tape_sound` with the clogged head; undo removes both halves;
  the picture follows the sound's tracking; the curve reaches the sound slot only; the picture stays
  on; two sounds follow two tapes; the gain alone remains
- **TEST** t1461 (`src/libs/kt-model/tests/sim_pairs.rs`)

#### Scenario: A preset or a pasted chain carries the pair
- **WHEN** a chain block holding VHS Tape with a curve is appended to the picture's chain; a block holding the sound to the audio's
- **THEN** the audio holds the sound with the curve; the picture holds the tape
- **TEST** t1461c (`src/libs/kt-model/tests/sim_pairs.rs`)

#### Scenario: A morpher layer's tape reaches the sound
- **WHEN** a patch carries VHS Tape with a tracking curve; then the picture slot bypassed; then the sound half bypassed instead; a patch given only the sound
- **THEN** its audio chain is `vhs_tape_sound` with the curve in the same position; picture bypassed — the sound stays; sound bypassed — none on the audio, the tape on the video; the sound-only patch holds `vhs_tape` on its picture chain too
- **TEST** t1461b (`src/libs/kt-model/tests/sim_pairs.rs`, rewritten: the derivation is gone and "bypassed — none" now reads per half)

#### Scenario: The deck's sound on the linked audio in the effects window
- **PATH** a video event linked to its audio → VHS Tape added to the picture → the effects window
  shows one VHS Tape node with a picture lane and a sound lane; its deck face beside the graph has the
  Sound section (Hi-Fi / Normal / Mix, mono/stereo linear tracks, Dolby B, the audio head) → click the
  sound lane → click "Normal (linear)" on the face → both halves switch to the linear track
- **WHEN** the person adds VHS Tape to the picture and presses "Normal (linear)" on the audio's face
- **THEN** the audio chain holds `vhs_tape_sound`, the Sound section is drawn for the selected half, and both halves'
  `audio_out` is Normal in the MODEL
- **TEST** t1468 (`src/apps/kt-app/src/vhs_tape_tests.rs`), live `vhs_sound` (`src/scripts/live/vhs_sound.py`)

### Requirement: The VHS deck's sound is the same deck's linear track and Hi-Fi FM
`vhs_tape_sound` SHALL simulate the two VHS audio systems of the deck `vhs_tape` simulates, from the
same rows and the same timeline time, never by a look-alike filter:
- the linear track — a stationary head at the tape's speed (PAL SP 23.39 mm/s, NTSC SP 33.35 mm/s,
  LP ½, EP ⅓): the record level and the bias on the tape's transfer curve, the gap, Wallace spacing and
  coating thickness losses at λ = v / f against a playback EQ designed for the nominal head at SP,
  hiss from the track width (mono 1.0 mm, stereo 0.35 mm) and the tape's C/N, oxide defects at the
  picture's rate passing the head for `dropout_us · v_write / v_tape`, the capstan's displacement in
  the phase of the picture's 5.3 Hz flutter term and as wide as the jitter row, Dolby B;
- Hi-Fi — FM carriers (PAL 1.4/1.8 MHz, NTSC 1.3/1.7 MHz, ±150 kHz) behind emphasis and a 2:1
  compander, read at each picture line by the head the picture's geometry names, with the spacing and
  gap losses at the carrier's wavelength, the heads' outputs and the tracking coverage; the picture's
  own dropout field cuts the carrier; FM noise from the C/N; the switching pulse holds the sample of
  the head switch; with the DOC on the carrier detector mutes a lost carrier;
- a still tape plays nothing.
Why: kkt-26.11.03b D1; F-FX-012 — the defect must be heard where it is seen.

#### Scenario: A clogged head is seen and heard in the same field
- **WHEN** head A's spacing is 3 µm: the picture of one frame, and a 1 kHz tone through Hi-Fi
- **THEN** the picture loses field A and keeps field B; the sound is lost while head A reads (from
  the switch point before field A) and plays while head B reads; a clean deck gives the tone back
- **TEST** t1462 (`src/plugins/fx-video-tape/tests/sound.rs`)

#### Scenario: A dropout is a click at its line
- **WHEN** 40 dropouts/s of 40 µs with the DOC off, a 700 Hz tone through Hi-Fi
- **THEN** most samples on the lines the picture's line table drops are broken, and more than 95 % of the rest are clean
- **TEST** t1463 (`src/plugins/fx-video-tape/tests/sound.rs`)

#### Scenario: LP dulls the linear track
- **WHEN** 6 kHz and 500 Hz tones through the linear track at SP and at LP
- **THEN** at LP 6 kHz falls at least 6 dB more than 500 Hz; SP is flat within 1.5 dB
- **TEST** t1464 (`src/plugins/fx-video-tape/tests/sound.rs`)

#### Scenario: The capstan wobbles the linear track
- **WHEN** a 1 kHz tone through the linear track with 0.3 µs of jitter
- **THEN** the tone's delay follows sin(2π(5.3 t + 0.37)) with a correlation above 0.9 and a width of 0.3 · 43.2 samples within 25 %
- **TEST** t1465 (`src/plugins/fx-video-tape/tests/sound.rs`)

#### Scenario: The sound is a function of the rows and the timeline
- **WHEN** the same rows and input are played twice at one timeline seat, and once 4801 frames later
- **THEN** the two runs are byte-equal and the shifted one differs
- **TEST** t1466 (`src/plugins/fx-video-tape/tests/sound.rs`)

### Requirement: The stream's sound is a real audio codec broken by the picture's schedule
`datamosh_sound` SHALL code the event's sound with a real lossy codec (`kt_plugin_api::audio_codec`:
an MDCT of 2048/1024, per-line backward-adaptive prediction with resets, Rice-coded lines, a bit
reservoir, a decoder that checks what it parses and conceals what it cannot decode), and SHALL break
that stream by the datamosh's own rows on the picture's own schedule (`mosh::Sched` over the audio
event's layout, on the project frame grid): the encoder resets at every I-frame of the picture's GOP;
an I-frame the `mosh` gate deletes is deleted with its audio packet, so the decoder conceals that frame
and every frame that borrowed bits from it, misses the reset, and the residual lands on the wrong
prediction until an intact I-frame; `bloom` repeats the run's first P-frame's packet; `freeze` holds the
predictor's history; `residual` scales the residual applied; `loss` flips bits in hit packet slots;
`qp` is the finest quantiser step. Motion vectors have no audio meaning (foreign rows). The predictor
SHALL stay inside its stability triangle and the decoder inside its range: a broken stream smears and
saturates at full scale, it never runs away.
Why: kkt-26.11.03b D1; F-FX-013 — a cut mosh in the picture is a broken audio frame at the same moment.

#### Scenario: The codec's transform and its code are exact
- **WHEN** a block goes through the fast DCT-IV, a signal through MDCT and overlap-add, lines through the Rice code
- **THEN** the DCT equals the direct sum, the signal comes back exactly, the lines come back and their size is predicted
- **TEST** t1470, t1470b, t1470c (`src/libs/kt-plugin-api/src/audio_codec.rs`)

#### Scenario: The intact stream plays the sound back
- **WHEN** a moving tone through the stream with no breakage: with prediction, without it, and at `qp` 51
- **THEN** no frame is concealed, the SNR is above 25 dB, the coarser quantiser costs fidelity
- **TEST** t1471 (`src/plugins/fx-video-codec/tests/sound.rs`)

#### Scenario: A deleted I-frame breaks the sound until the Reset
- **WHEN** `mosh` is drawn on from 0.6 s to 1.8 s of an event starting at 3.0 s (GOP 24, 25 fps: the I-frame at 3.96 s is deleted) and a Reset key rises at its end
- **THEN** up to the audio frame of 3.96 s the output equals the intact stream byte for byte; frames are concealed there; the sound stays broken (error > 0.05) until the Reset; after it the error is below 0.01
- **TEST** t1472 (`src/plugins/fx-video-codec/tests/sound.rs`)

#### Scenario: Bloom, loss and the residual act as in the picture
- **WHEN** `bloom` is on; `loss` is 0.4 (and 0); `residual` is 0.25
- **THEN** the bloom's repeated packet moves the sound away from the intact stream; the loss breaks frames and at 0 changes no byte; the cut residual lets the prediction run (five times the error)
- **TEST** t1473, t1474, t1475 (`src/plugins/fx-video-codec/tests/sound.rs`)

#### Scenario: The stream is a function of the rows and the timeline
- **WHEN** the same rows and input are played twice
- **THEN** the two runs are byte-equal, concealment included
- **TEST** t1476 (`src/plugins/fx-video-codec/tests/sound.rs`)

### Requirement: The camera's microphone is the device's sound chain, set by the same looks
`camera_isp_sound` SHALL film the event's sound again through the microphone chain of the device the
camera simulates, step by step and in physical quantities: the scene's pressure from the source's
full-scale SPL (94 dB = 1 Pa); wind at the port growing with the cube of its speed, low in frequency,
in gusts; the acoustic port as a Helmholtz resonator from its diameter, length and front cavity; the
capsule's vent high-pass, self-noise (dBA) and acoustic overload point (the converter's full scale);
an AGC; a noise suppressor on a minimum-statistics noise floor; and the device's coding — AAC at its
bitrate (`audio_codec`, no prediction), 16-bit PCM at 16 kHz, or G.711 µ-law at 8 kHz, the rate change
through real anti-alias and anti-image filters. The AGC and the suppressor are switchable like the
ISP's blocks. The looks are devices and set the chain with the sensor: Phone at night (stereo MEMS, a
hard AGC and suppressor, AAC), Cheap webcam (one capsule behind a long channel, USB 16 kHz, no
suppressor), Security cam (one capsule outdoors, wind, G.711). Looks that name no device (Cinema raw,
Wrong CFA phase, No IR-cut filter) keep the plain camera microphone. The pair shares the device, not a
defect schedule: nothing in the camera's picture moves in time; the sensor seed seeds the capsule.
Why: kkt-26.11.03b D1; F-FX-014 — what makes "phone sound" is the device's processing, which an
impulse response cannot hold.

#### Scenario: The port is a Helmholtz resonator
- **WHEN** a 0.6 × 3 mm port into 20 mm³: tones at 800 Hz, at the port's frequency and 2.5 times it
- **THEN** the frequency is 3–4 kHz, the peak is at least twice the level at 800 Hz, the top rolls off
- **TEST** t1477 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The AGC lifts a quiet scene to its target, up to its maximum gain
- **WHEN** a quiet tone and a far quieter one through a 40 dB AGC
- **THEN** the first's peak settles at the target within 30 %, the second's gain stops at 40 dB
- **TEST** t1478 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The noise suppressor takes the floor down
- **WHEN** a steady floor with tone bursts for 4 s, suppressor on at 0.7 and off
- **THEN** the gaps' level falls at least 6 dB, the bursts stay within 6 dB
- **TEST** t1479 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The device's rate limits the band
- **WHEN** tones through AAC, 16 kHz PCM and G.711
- **THEN** AAC keeps 6 kHz; PCM drops 10 kHz and G.711 drops 6 kHz by at least 34 dB; µ-law keeps small samples
- **TEST** t1480 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: Wind is low turbulence growing with its speed
- **WHEN** silence at 0, 2 and 8 m/s
- **THEN** 2 m/s is heard over the calm capsule and 8 m/s stands at least 26 dB above it
- **TEST** t1481 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The chain is deterministic and the looks are devices
- **WHEN** the chain plays twice; each look's rows are read
- **THEN** the bytes are equal; the phone is stereo with AGC, suppressor and AAC, the webcam mono at 16 kHz with a port below 5 kHz, the security camera G.711 with wind, a look naming no device keeps the plain microphone
- **TEST** t1482, t1483 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The stream's and the camera's sound on the linked audio
- **PATH** a video event linked to its audio → Datamosh (or Camera ISP) added to the picture → the
  effects window shows both halves' chains, each panel with its sound controls (the audio bitrate and
  prediction; the Microphone block) → the effect removed from the picture → the audio's chain is empty
- **WHEN** the person adds either effect to a linked pair and later removes it
- **THEN** the audio chain holds its sound kind, both panels show the sound controls, and removal takes the sound off
- **TEST** t1486 (`src/apps/kt-app/src/vhs_tape_tests.rs`), live `stream_sound`, `camera_mic` (`src/scripts/live/stream_sound.py`, `camera_mic.py`)

### Requirement: An audio effect's cost is measured against a reference and bounded
Every audio kind of the registry SHALL be measured one instance at a time, at its defaults and at the
heavy settings `kt_fx::audio::cost::heavy` names, as its node chain's share of real time on a stereo
48 kHz stimulus in the engine's blocks, and as a RATIO to a fixed reference kernel (eight cascaded
biquads per channel) measured in the same run: the two timed block by block alternately, each
block's time the minimum over several rounds, the first block not counted. Each kind SHALL
stay within its bound in units of that reference (about twice what it measured when the bound was set).
A cost is never judged by a wall-clock limit: a busy machine slows the kind and the reference alike.
`kt-cli fx-cost` prints the same numbers on a release build, and with `--project P --clip ID` the chain
of a person's own event.
Why: the owner, kkt-26.11.07b item 5: "I switch on vhs tape on video - tolerable, add it on audio - that is it,
shit, neither does our cache work as far as I understand nor is the code optimized." VHS Tape's sound cost 52
reference kernels at its defaults (2.5 % of a core, release) and 78 at heavy settings; ten kernels
called the C library for every `floor`/`round` per sample.

#### Scenario: Every kind costs within its bound
- **WHEN** every audio kind runs one second of the stimulus at its defaults and at its heavy settings, nine rounds, each 1024-frame block timed alternately with the reference kernel, under any load (`nextest`, a parallel build); not under wine, whose libm calls are the stand's and not a platform's — there every kind is printed and none is judged
- **THEN** its best time over the reference's best time is within its bound; a kind without a bound fails
- **TEST** t1980 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)

### Requirement: Making an audio effect cheaper keeps its bytes
An optimisation of an audio kernel's cost SHALL keep its output within its kind's `AudioTol` class of its stored reference
(capability `audio-render`). These are allowed:

- a new order of sums;
- FMA;
- a lane split;
- a table;
- a cheaper form of a function;
- a cache keyed by everything its answer depends on.

The optimised path SHALL be repeatable on its machine. A change that leaves the class is a change of the sound, recorded
with the reason and the re-stored reference. The kind's digests are held at its defaults and at its heavy settings, and so
is VHS Tape's output switched mid-stream, on the CPU's path and on the baseline path.

Why: the owner, 2026-11-07: "right now we do not touch vhs and the various filters in substance, we are working right now on the maximum
performance of everything". The sound must not change, but its last bits need not stay: "byte for byte" was relaxed on
2026-11-30 (Q87).

#### Scenario: The optimised kernels give the bytes they gave
- **WHEN** every audio kind renders half a second of the stimulus at its defaults and at its heavy settings, and VHS Tape's sound switches Hi-Fi → linear, mix → Hi-Fi and Hi-Fi → stereo mix halfway, on the AVX2 path and inside `cpu::with_baseline`
- **THEN** each path gives the same bytes on two runs, and both paths are within the kind's class of its stored reference
- **TEST** t1981 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)

### Requirement: An LFO's phase is read from a prefix integral
A modulation node's LFO phase (the integral of its frequency curve over the clip position) SHALL be
read from a prefix integral compiled when the node is bound (`ParamIntegral`): the sum of every whole
segment before each one, added in the former walk's order, and the segment of the position found by
halving. The phase SHALL be `param_integral`'s bits at every position (invariant 11), and its cost
O(log points) a sample.
Why: `param_integral` walked the curve from its first point per sample (found-defects row 152); a
formula layer on the frequency resolves to a point per frame — 10 800 points on a 6-minute event.

#### Scenario: The prefix integral is the walk bit for bit
- **WHEN** empty, single-point, duplicate-position, unsorted and random curves of 2 to 3000 points are read before, on, beside and after every point and at random positions, with base 0 and 3.5
- **THEN** every reading equals `param_integral` to the bit
- **TEST** t2107 (`src/libs/kt-plugin-api/src/curves.rs`)

#### Scenario: The phase costs O(log points) a sample
- **WHEN** tremolo and auto-pan render 2 s under a 3000-point frequency curve
- **THEN** the integral steps stay within 16 a sample
- **TEST** t2108 (`src/libs/kt-engine/tests/audio_fx_registry.rs`)

### Requirement: An audio kernel standing still takes its constant path, with the same bytes
An audio kernel SHALL NOT redo per-sample or per-block work whose inputs have not changed, where skipping
it is exact: the filter and the EQ re-tune their biquads only when the bits of the tune's inputs change;
distortion, bitcrusher, stereo width and the automated gain take one set of values for a block whose
smoothers stand still; the compressor below `below_threshold(thr)` (the threshold's level 0.0087 dB lower)
takes the make-up gain without its `log10` and `pow`; the camera microphone's resampler reads doubled
rings instead of shifting its histories. Every audio kind, at rest and moving, repeats its bytes on each of
the specialized, the general (`cpu::with_general`, the form before these variants) and the baseline path, the three are
within the kind's `AudioTol` class of each other and the specialized path of its stored reference (determinism-relaxed), and a variant that is taken costs measurably less
than the general path in the same run. Phaser's per-sample
filter stays (row 128, the owner's decision).
Why: the owner, 2026-11-09 (kkt-26.11.09 I9); engine-audit §3.2 "Audio DSP per sample"; found-defects
row 129 (the compressor's `log10` per sample).

#### Scenario: Every kind keeps its bytes at rest and moving
- **WHEN** every audio kind runs quiet material, material with silent gaps, its knobs moved to the middle and back halfway, a switch to its heavy settings, and the camera's two decimating codecs, specialized, general and baseline
- **THEN** each path gives the same bytes on two runs, the general and the baseline outputs are within the kind's class of the specialized one, and the specialized one (half a second a case) within the class of its stored reference `t2171_<kind>`
- **TEST** t2171 (`src/libs/kt-engine/tests/kernel_specialization.rs`)

#### Scenario: Below the safe level the compressor's gain is the make-up gain to the bit
- **WHEN** for 3 200 thresholds from −100 to +20 dB the 4 096 envelopes just under `below_threshold` and 4 096 spread below it go through the general formula
- **THEN** the overshoot is +0 and the gain equals the make-up gain's bits; `10^(−0)` is exactly 1
- **TEST** t2172 (`src/plugins/fx-audio-dynamics/tests/below_threshold.rs`)

#### Scenario: The variants pay
- **WHEN** the compressor on quiet material, the filter and the heavy EQ at rest are timed against the reference kernel on the specialized and the general path alternately
- **THEN** each specialized path costs at most 70 %, 80 % and 75 % of its general path (measured 40 %, 54 %, 44 %)
- **TEST** t2176 (`src/libs/kt-engine/tests/kernel_specialization.rs`)

### Requirement: The stream's sound reads the picture's schedule compiled once
`datamosh_sound` SHALL compile the picture's schedule over its event's layout once for its rows, curves
and placement, and read it for every codec frame, with the bytes the schedule built per codec frame
gave; a change of the rows, the curves or the placement SHALL compile it again.

Why: the audio half built a layout and a schedule per 1024-sample frame and walked a gate's run back,
reading the curves at every position, for each (engine audit, row 8).

#### Scenario: The sound keeps its bytes
- **WHEN** 6 s of a tone go through the stream at 25 fps under mosh, reset, bloom, freeze, loss, residual and quantiser curves, with a seek back into the middle, twice
- **THEN** both runs are byte-equal and equal the hash pinned from the per-frame schedule
- **TEST** t2272 (`src/plugins/fx-video-codec/tests/schedule.rs`)

### Requirement: An audio kernel computes a per-block constant once
An audio kernel SHALL NOT recompute per sample, per grain or per chunk a value that is constant over a
larger unit, nor allocate per unit, where computing it once is exact and measurably cheaper: the camera
microphone's µ-law denominator once and its 128 expansion
levels as a table, its noise suppressor's window as a table and its spectrum in kept buffers, its rows by
a map built once, its anti-alias filter only on the samples it keeps; the warp's sinc table once per
(length, oversampling, cutoff), not per seek; Pitch's WSOLA window as a table and its candidate offsets without a list per grain; VHS Tape's sound
designs its linear-track filter from a table of the design's cosines and keeps its dropout starts while
their law stands, stepping them a cell at a time. The limiter's per-sample `ceil/thr` stays: a memo of
it measured 3 % slower (the division is off the loop's critical path). Every audio kind repeats its bytes, at its defaults, at heavy settings, with curves on its rows, on the CPU's and
the baseline path, the two within its class of each other and of its stored reference (determinism-relaxed).
Why: found-defects rows 210, 211, 311, 312, 313 (kernel-specialization's and stream-layout-per-build's
class walks).

#### Scenario: The curved and switched forms keep their bytes
- **WHEN** the limiter with a moving threshold and ceiling, Pitch (WSOLA) with a curved shift, VHS Tape's sound with curves on gap, spacing, bias, dropouts and tracking, the camera microphone with each codec (AAC, 16 kHz linear, µ-law) and curves on its rows, and Datamosh's sound run 4 s, on the CPU's and the baseline path
- **THEN** each path repeats its bytes, the baseline path is within SIGNAL of the CPU's, and the CPU's middle half second within SIGNAL of its stored reference `t2315_<case>`
- **TEST** t2315 (`src/libs/kt-engine/tests/local_cost.rs`)

#### Scenario: The µ-law table is the formula
- **WHEN** every f64 sample on a 2²⁰-step grid of [−1.1, 1.1], the 128 level boundaries and ±0 go through the tabled µ-law and the formula
- **THEN** the results are equal to the bit
- **TEST** t2316 (`src/plugins/fx-video-camera/tests/mic.rs`)

#### Scenario: The fixes pay
- **WHEN** every audio kind is timed against the reference kernel at its defaults and heavy settings
- **THEN** each costs within its bound in t1980's units (the before/after figures of VHS Tape's curved head, the camera microphone and Pitch are in the change's design)
- **TEST** t1980 (`src/libs/kt-engine/tests/audio_fx_cost.rs`)

### Requirement: An audio kernel's inner loop does no work it can take once
An audio kernel SHALL NOT recompute per sample, per sub-sample or per channel a value that is the same
over a larger unit, nor wrap a ring by a division, nor copy its chunk per call, where the cheaper form
is exact: `10^x` through `math::exp10f` (Phaser's sweep, the compressor's gain, the distortion's drive);
one biquad tune per channel pair (EQ, filter); delay lines, combs, allpasses and pre-delays wrapping by
compare-and-reset; the warp's and a strength's chunk buffers kept; the camera microphone's anti-image
filter summing only its kept taps, its gusts once per cell, its rows renewed in place; VHS Tape's sound
asking its dropout once a frame and renewing its deck in place; the vocoder's window pre-scaled and its
overwritten frame not zeroed. Phaser's per-sample sweep stays per sample (the owner's sound decision).
Every audio kind repeats its bytes on the CPU's, the baseline and the general path, the three within its class of each
other and of its stored reference (determinism-relaxed).
Why: found-defects rows 128, 350, 351, 353–359 (per-sample-costs).

#### Scenario: The inner loops keep their bytes
- **WHEN** the warp under a moving speed (both resampler modes), a layer strength, the tail twin and loop laps of a pitched event (WSOLA and vocoder), Pitch's vocoder curved, a track stage keyed by another track, a nested reel, Phaser/Chorus/Flanger/Tremolo with curved rates, the filter, EQ, delay, compressor and Freeverb with curved rows render through the real renderer in odd slices
- **THEN** each path repeats its bytes, the baseline and the general path are within the case's class of the CPU's, and the CPU's middle half second within it of its stored reference `t2680_<case>`
- **TEST** t2680 (`src/libs/kt-engine/tests/per_sample_costs.rs`)

#### Scenario: exp10f is powf(10, ·) on every float
- **WHEN** a sweep of `y` in ±37 goes through `math::exp10f` and the former `powf(10, ·)` (determinism-relaxed: the bit-proof over 2³² floats and the fallback branches went)
- **THEN** the results are within two ulps of the result — this pair's class in t4181 (the periodic `sin`, `cos` and
  `sincos` take the lesser of the result's ulps and the ulps of 1.0, and `pow` 700 under wine's CRT; found-defects 1191)
- **TEST** t4181 (`src/libs/kt-plugin-api/tests/math.rs`)

### Requirement: A simulated device is one across a video track and its sound track
A video track SHALL name at most one audio track of its own track list as its sound track, and an
audio track SHALL be the sound of at most one video track. When a video track's chain gets its first
paired slot and the track has no sound track, the model SHALL link the audio track of the same
number if it exists and is free; a link the person cleared SHALL NOT be re-made while the device
stays. A paired slot added to, edited on or removed from a linked video track's chain, or its
counterpart on the sound track's chain, SHALL be mirrored onto the other chain by the event rule (the
n-th slot of a paired kind matches the n-th counterpart, values copied, a missing one appended, an
extra one removed), in the same undo step; each half's bypass SHALL stay its own. Changing the link
SHALL move the halves; clearing it or removing the sound track SHALL take them off. The sound half
SHALL run in the audio track's stage, seated at timeline frame 0 with the project's frame grid, so it
derives the device at the timeline moment the picture half reads. A stream device (Datamosh) SHALL
NOT pair on a track: the engine skips a stream slot on a track stage, so its picture does nothing
there and a sound half would be the sound of a device absent from the picture.
Why: kkt-26.11.18b line 29, "Give the sound separately"; CLAUDE.md — a simulated device that records
picture and sound simulates both, driven by the same device state.

#### Scenario: VHS Tape on a video track sounds on its sound track
- **WHEN** VHS Tape is put on Video 1's chain with Audio 1 present; its tracking is edited; the sound half's audio output is set from the audio track; the sound half is switched off; the tape is removed
- **THEN** Video 1's sound track is Audio 1 and Audio 1's chain holds `vhs_tape_sound`; the tracking reaches it; the audio output reaches the picture half; switched off it stays in the chain bypassed and the picture half stays on; removal takes both; each step is one undo step; Camera ISP put with Datamosh gives Audio 1 `camera_isp_sound` alone
- **TEST** t3230 (`src/libs/kt-model/tests/sim_pairs.rs`)

#### Scenario: The link moves, clears and stays one-to-one
- **WHEN** Video 1 with a tape is linked to Audio 2; then cleared; a value of the tape is edited; Video 2 tries to name Audio 1 while Video 1 does; Audio 1 is removed while linked
- **THEN** the half moves from Audio 1 to Audio 2; clearing takes it off and the edit does not re-link; the second link is refused; removing the sound track clears Video 1's link
- **TEST** t3231 (`src/libs/kt-model/tests/sim_pairs.rs`)

#### Scenario: The track's deck is heard where the picture drops
- **WHEN** an audio track's chain carries the tape's sound half with a head clogged over a tone event that starts off the tape's field grid, at a 30 fps project; then the half is switched off
- **THEN** past the first quarter the track's sound equals the same half carried by the event itself to float rounding (the stage sums and chunks its own way), so the deck is read at the same timeline moment; switched off the track sounds the dry tone byte for byte
- **TEST** t3232 (`src/libs/kt-engine/tests/sim_pairs.rs`)

### Requirement: The sound chain executes a graph, its branches aligned by look-ahead
A sound chain whose slots name their inputs SHALL be executed by the event's processor in slot order
on buffers from the render thread's pool: a held output goes to every slot that names it, a Merge
sums Background and mix × Foreground (Sum) or crossfades them (Crossfade) in that fixed order, and
before a Merge the input with less look-ahead SHALL be delayed by the difference so both sides are
aligned; the chain's look-ahead and its tail SHALL be those of the path to the Output. A Merge's mode SHALL be its
lane's: a picture's blend mode on a sound chain, or a sum on a picture chain, is refused with the slot. A
compressor's key socket MAY take an arm of its own chain. A warp, the stream's sound or an
edge reading inside an arm SHALL read its own source window (a sound read, as the picture's read),
consuming it as the chain's input consumes the source today; a branch on the sound lane is accepted
only from v2c on. A line SHALL compute exactly the samples it
computed before; a warm render SHALL allocate nothing. A rewire SHALL be a structural change of the
chain as a reorder is, and a value edit SHALL reach `set_params`.
Why: invariants 1–3 and 11; the layer strength's dry ring is the same alignment for one branch.

#### Scenario: A line is the chain, sample for sample
- **WHEN** every audio golden and the showcase render through the graph path with empty input fields
- **THEN** the samples equal the line's; GOLDEN_AUDIO holds; four warm seconds allocate nothing
- **TEST** t3212 (`src/libs/kt-engine/tests/audio_graph.rs`), t3292 (`src/libs/kt-engine/tests/mixdown_alloc.rs`), GOLDEN_AUDIO (`src/libs/kt-engine/tests/golden_export.rs`)

#### Scenario: Parallel compression and a look-ahead arm
- **WHEN** an event sums its source with a compressed arm, then with an arm through a look-ahead limiter
- **THEN** the sum equals the source plus the arm computed alone, sample for sample, in both orders of building; the limiter arm's delay is matched on the dry side so a click lands on the same frame in both; two runs give the same bytes
- **TEST** t3213, t3214 (`src/libs/kt-fx/tests/audio_graph.rs`)

#### Scenario: A compressor keyed by its own filtered copy
- **WHEN** a compressor's key socket takes a high-pass arm of its own input, on a signal with a loud bass and a quiet hi-hat
- **THEN** the gain reduction follows the hi-hat, not the bass; the key from another track still works as before
- **TEST** t3215 (`src/libs/kt-fx/tests/audio_graph.rs`)

#### Scenario: Slowed in a sound arm reads its own window
- **WHEN** an event sums its dry source with an arm holding Slowed at 0.5×
- **THEN** the arm equals the event whose chain is that arm's path, sample for sample; the dry side is today's line; two runs give the same bytes
- **TEST** t3229, t3293 (beside a look-ahead side), t3294 (after a seek), t3295 (looped) (`src/libs/kt-engine/tests/audio_graph.rs`)

#### Scenario: Tails and state follow the graph
- **WHEN** a reverb stands in one arm and a dangling node in another; the arm is rewired; a value is edited
- **THEN** the tail is the reverb's; the dangling node does not ring; the rewire rebuilds as a reorder does, the value edit keeps the state
- **TEST** t3216, t3217 (`src/libs/kt-engine/tests/audio_graph.rs`)

#### Scenario: A Merge's mode is its lane's
- **WHEN** a Merge with a picture's blend mode stands on an audio event's chain, or one with Sum on a video event's
- **THEN** the edit is refused with the slot, wired or not; each mode on its own lane is accepted and a Merge's class follows it
- **TEST** t3298 (`src/libs/kt-model/tests/fx_graph.rs`)

### Requirement: Slowed is the event's speed without a reverb
The built-in effect Slowed (id `slowed`, category Time stretch) SHALL be the time warp alone: a signed `rate` (−32…32,
zero a freeze frame) and the video `frames` mode, consumed by the same host warp as Slowed+Reverb, so at equal rate the
two SHALL consume the same material and give the same sound when Slowed+Reverb's mix is 0. Its kernel SHALL be a
pass-through with no state and no tail. An event SHALL have at most one own speed slot: adding Slowed where Slowed+Reverb
already sets the speed (or the reverse) SHALL be refused, naming the slot that sets it. The pitch SHALL follow the speed.
Why: the owner, kkt-26.12.07 line 6 (J4): "one can just dumbly throw slowedreverb in with a different rate and a switched-off
reverb, but it is better to simply make a separate slowed effect".

#### Scenario: Slowed sounds as Slowed+Reverb with the reverb off
- **WHEN** a 440 Hz sine event is rendered once with Slowed at rate 0.5 and once with Slowed+Reverb at rate 0.5, mix 0
- **THEN** both are 220 Hz and equal within `AudioTol`; both consumed exactly rate·duration; the Slowed slot reports no tail
- **TEST** t4464 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: One speed per event
- **WHEN** Slowed is added to an event whose own chain holds Slowed+Reverb
- **THEN** the command is refused with no change, and the error names the Slowed+Reverb slot
- **PATH** double-click an event with Slowed+Reverb → the effects window → add Slowed from the picker → the status line in red: the speed is already set by Slowed+Reverb
- **TEST** t4465 (`src/libs/kt-model/tests/stretch.rs`)
