## MODIFIED Requirements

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
(2026-11-14): "NOWHERE IS IT ALLOWED for effects to be applied past the chain" — a still with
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
